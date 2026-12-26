# AI agent

Shared access to large language models for the members you choose: the
operator holds the providers' API keys, each member spends from a monthly
budget in US dollars, and every model call is counted per member, hour,
provider and model. It also provides what AI applications build on: a system
prompt, a JavaScript tool over Veritas's own API, embeddings, and a memory
per member.

The [home agent](home-agent.md) is the AI application that ships with
Veritas. This chapter covers the setup, the budgets and the dashboard pages
every AI application shares.

## How it works

```mermaid
flowchart LR
    App[AI application] -- starts and drives a run --> A[app-server]
    A -- API key --> L[LLM provider]
    A -- usage events --> I[(Iggy)] --> P[(PostgreSQL)]
    A -. optional .-> H[Hindsight]
```

- A run uses one model. Before it starts, Veritas checks that the member has
  budget left this month; after each model call it prices the call and stops
  the run once the budget is used up. One call can therefore go over the
  budget by its own cost.
- The application that starts a run drives it and keeps what it said: the
  home agent streams it to the member and stores the conversation.
- Usage goes through the Iggy topic `ai_agent_usage` to PostgreSQL. A run
  started moments after another may not see the first one's cost yet.

## Permissions

No built-in role holds these; the first administrator (root) holds
everything.

| Permission | Lets a member |
|---|---|
| `ai_agent.use` | Use AI applications, within their monthly budget, see their own usage on Home, and read the agents' [bug reports](#bug-reports). |
| `ai_agent.spend_control` | Set the default budget and each member's own budget, and read every member's usage. |
| `ai_agent.manage` | Manage providers, models and their prices, the system prompt, the embedding model and the memory backend, and the home agent's web search backend. With `ai_agent.use`, delete bug reports. |

To hand budgets to someone without root, create the role "Spend control"
(holding `ai_agent.spend_control`) once, after `permissions sync`:

```sh
manage-tool ai-agent seed-role
```

It prints `role "Spend control": created`, `permission attached` or
`already present`, and is safe to run again. Grant the role in the admin
console like any other.

## Setting up

1. Run the [deploy commands](deployment.md#on-every-deploy): `iggy
   provision` creates the `ai_agent_usage` topic, without which `app-server`
   does not start.
2. Set `MAILER_SECRET_KEY` on `app-server`, the key every stored credential
   is encrypted with. Without it, provider and memory API keys can't be
   saved.
3. In the dashboard, open **Service → AI Agent**, then the **Providers**
   tab, and add a provider: a vendor from the list (one account per
   vendor), its API key, and a base URL only when it differs from the
   vendor's own.
4. Add the provider's models: the vendor's model ID, a display name, and
   four prices in USD per million tokens (input, output, cached input and
   cache writes). Costs are computed from these prices, never from what the
   provider reports; a model with every price at 0 is free.

   **Import models** saves the typing: it asks the provider for the models
   it offers that can call tools, and adds the checked ones with their
   prices from rig's model catalog. Each name gets a prefix, the vendor's
   by default, so the same model from two providers can be told apart. A
   model the catalog has no price for is added disabled at $0: set its
   prices before enabling it. A catalog price for cached input or cache
   writes that is unknown is the input price.
5. On **System**, pick the default model.
6. On **Spend**, set the default monthly budget, and grant `ai_agent.use`
   to the members who should use AI.

API keys are never shown again once saved; leave the field empty when
editing to keep the stored one.

The AI Agent page has a tab for each of its pages: **Spend** (needs
`ai_agent.spend_control`), **Providers** and **System** (need
`ai_agent.manage`), and **Bug Report** (needs `ai_agent.use`); it shows
those the member may open.

## Budgets

A budget is an amount in US dollars per calendar month, in UTC. Every member
holding `ai_agent.use` has the default budget unless they have one of their
own, set on the **Spend** page, by username or from the member list. The
default starts at $0, so granting `ai_agent.use` alone spends nothing.
Clearing a member's own budget returns them to the default.

The Spend page lists the members with an own budget or with usage this
month, the most spent first, with what each has spent.

## Agent settings

Set on the **System** page:

| Setting | Default | |
|---|---|---|
| System prompt | empty | Put before every application's own instructions; up to 16 000 characters. |
| Default model | none | The model a run uses when the application names none. Without one, runs fail with "no AI model is configured". |
| Max turns | 8 | Model calls a run may make, tool calls included; 1 to 32. |
| Max output tokens | 4096 | Per model call; 256 to 32 768. |
| Embedding model | none | See [Embeddings](#embeddings). |

They are stored as `@ai_agent/agent`, and the default budget as
`@ai_agent/budget`, so `manage-tool config get` and `config set` reach them
too.

## Embeddings

An application that keeps records can find them by meaning with an
embedding model. Under *Embedding model* on the **System** page, pick a
provider that speaks OpenAI's or Gemini's API (OpenAI, Gemini, or an
OpenAI-compatible server such as Ollama; Anthropic offers no embedding
models), the vendor's model ID (`text-embedding-3-small`), optionally the
dimensions to ask for, and the price in USD per million input tokens.
Embedding calls are counted against the member's budget like model calls.
Without an embedding model, records are found by keyword only.

Changing the model or its dimensions leaves earlier embeddings in place;
they are no longer compared with the new ones, so a record is found by
meaning again once it is saved again.

## Memory

With a [Hindsight](https://hindsight.vectorize.io) server, the agent
remembers what it learns about each member between runs. Set its base URL,
its API key (none for a server without authentication) and a bank prefix
under *Memory* on the **Providers** page; each member gets the bank
`<prefix>-<member ID>`. Without a memory backend, memory is off. A
Hindsight that does not answer does not stop a run: it goes on without
memory.

## Scripting

An application can let the agent run JavaScript against Veritas's own API.
The script sees one object per area, the same operations the
[MCP server](mcp.md#tools) offers as tools, and each call runs with the
permissions of the member who started the run, never more:

| Object | Offers |
|---|---|
| `directory` | the member, their groups, a group's members |
| `permissions` | the member's own permissions |
| `applications` | the applications signing in through Veritas: where they find the provider, list, read, create, update, delete, rotate a client secret |
| `torrents` | the [torrent manager](torrent-manager.md)'s list, adding from a link, starting, stopping, removing |
| `stream` | the [streaming platform](stream.md)'s titles and episodes; with `stream.manage`, creating them, looking them up at AniDB and TMDB, editing their details, submitting a file and following a submission |
| `bugs` | [bug reports](#bug-reports) about these objects: filing one, editing the one just filed, reading them |

The agent is told only about the operations its member may use when the run
starts: a member without `torrents.base` gets no `torrents` object, and one
who may not manage torrents gets `torrents` without starting, stopping and
removing. It starts with the name of each object and of its operations, and
looks up what an operation does and takes when it needs it, so what it
carries on every model call stays short however much Veritas offers. A
lookup is a script of its own and counts as one of the run's turns: raise
*Max turns* if runs that touch several areas end before they finish.

Each call returns a Promise, which the script awaits:
`await torrents.list()`. `await Promise.all([...])` runs several at once, at
most 16 at a time.

Scripts reach nothing but the objects they are given: no file, network or
process access of their own. An application may give them more objects of
its own (the home agent adds files, skills, memory and the web). Each
script is bounded in loop iterations, recursion depth, calls (65 536, each up
to 15 s), running time (60 s) and the size of its code and result; variables a
script sets stay for the rest of the run.

## Bug reports

An agent that meets a tool that fails, answers wrongly or does not do what
its description says can report it: a title and a text in Markdown, kept
with the time. The home agent does so through the `bugs` object, an MCP
client through the [`bugs_…` tools](mcp.md#tools).

- **Reading**: the **Bug Report** tab lists every report, newest first, for
  each member holding `ai_agent.use`. Agents of those members read them too,
  so that they do not report a known bug again. The agent is told to leave
  out secrets and what is private to the member; a report does not say whose
  agent filed it. **Copy Markdown** on a report's page copies its text as the
  agent wrote it.
- **Editing**: only the agent that filed a report can edit it, within an hour,
  with a key it alone was given. No member can, in the dashboard or over the
  API.
- **Deleting**: a member who also holds `ai_agent.manage`, on the report's
  page. Agents cannot.

A home agent conversation has `bugs` when it is on among its tools, as it is
in a new conversation. Turn it on in the conversation's settings for one
started before Veritas had it.

## Home

The dashboard opens on **Home** after sign-in. It lists the applications the
member can launch and, for a member holding `ai_agent.use`, what they have
spent this month against their budget, their tokens and requests, and the
models that cost the most. The tokens are in four kinds that add up to the
total: *cached input* was read from the provider's cache, *cached write* was
written to it, *input* is the rest of what the models read, and *output* is
what they wrote, reasoning included.

## When it does not work

| Symptom | Cause |
|---|---|
| `app-server` stops at startup naming `ai_agent_usage` | The topic is missing: `manage-tool iggy provision`. |
| Saving a provider fails with an internal error | `MAILER_SECRET_KEY` is unset on `app-server`. |
| Runs fail with "AI budget exhausted" | The member's budget for this month is used up, or is $0 (the default budget's starting value). |
| Runs fail with "no AI model is configured" | No default model is set, or the chosen model is disabled or deleted. |
| Runs fail with "AI provider unavailable" | The provider refused the connection: check the vendor, the base URL and the key. |
| Home shows no AI usage section | The member does not hold `ai_agent.use`. |
| `seed-role` fails | `permissions sync` has not run yet, or a role named "Spend control" exists that is not an organization custom role. |
