# AI agent

Shared access to large language models for the members you choose: the
operator holds the providers' API keys, each member spends from a monthly
budget in US dollars, and every model call is counted per member, hour,
provider and model. It also provides what AI applications build on: a system
prompt, skills, a memory per member and a JavaScript tool over Veritas's own
API.

No AI application ships yet. An application starts a run on the server and
its member follows the answer as it streams; until one exists, this chapter
covers the setup, the budgets and the dashboard pages.

## How it works

```mermaid
flowchart LR
    App[AI application] -- starts a run --> A[app-server]
    A -- API key --> L[LLM provider]
    A -- answer, chunk by chunk --> R[(Redis)]
    R -- gRPC SubscribeRun --> C[Member's client]
    A -- usage events --> I[(Iggy)] --> P[(PostgreSQL)]
    A -. optional .-> H[Hindsight]
```

- A run uses one model. Before it starts, Veritas checks that the member has
  budget left this month; after each model call it prices the call and stops
  the run once the budget is used up. One call can therefore go over the
  budget by its own cost.
- The answer is written to Redis as it arrives, and a client reads it with
  `app.ai_agent.api.RunService/SubscribeRun` on the gRPC `api` listener,
  from the start or from any index it already has (to resume after a
  dropped connection). Only the member who started the run can read it, for
  an hour; after that the run answers `NOT_FOUND`.
- A run executes in the `app-server` process that started it and is not
  resumed after a restart: its readers stop receiving anything, and the
  stream expires ten minutes after its last chunk.
- Usage goes through the Iggy topic `ai_agent_usage` to PostgreSQL. A run
  started moments after another may not see the first one's cost yet.

## Permissions

No built-in role holds these; the first administrator (root) holds
everything.

| Permission | Lets a member |
|---|---|
| `ai_agent.use` | Use AI applications, within their monthly budget, and see their own usage on Home. |
| `ai_agent.spend_control` | Set the default budget and each member's own budget, and read every member's usage. |
| `ai_agent.manage` | Manage providers, models and their prices, the system prompt, skills and the memory backend. |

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
`ai_agent.spend_control`), and **Providers**, **Skills** and **System**
(need `ai_agent.manage`); it shows those the member may open.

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

They are stored as `@ai_agent/agent`, and the default budget as
`@ai_agent/budget`, so `manage-tool config get` and `config set` reach them
too.

## Skills

A skill is a named set of instructions (a lowercase name with hyphens, such
as `weekly-report`, a description and a body) that the agent can load when a
task calls for it. An application that uses skills shows the agent each
enabled skill's name and description; the agent loads the body itself.
Skills are listed on the **Skills** page; each is written on a page of its
own, its body in a Markdown editor with a preview.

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

The agent is told only about the operations its member may use when the run
starts: a member without `torrents.base` gets no `torrents` object, and one
who may not manage torrents gets `torrents` without starting, stopping and
removing. It starts with the name of each object and of its operations, and
looks up what an operation does and takes when it needs it, so what it
carries on every model call stays short however much Veritas offers. A
lookup is a script of its own and counts as one of the run's turns: raise
*Max turns* if runs that touch several areas end before they finish.

Scripts have no file, network or process access. Each script is bounded in
loop iterations, recursion depth, calls (64, each up to 15 s), running time
(60 s) and the size of its code and result; variables a script sets stay for
the rest of the run.

## Home

The dashboard opens on **Home** after sign-in. It lists the applications the
member can launch and, for a member holding `ai_agent.use`, what they have
spent this month against their budget, their tokens and requests, and the
models that cost the most.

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
