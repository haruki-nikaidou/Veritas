# Home agent

The home agent is an assistant for each member of the family, in a web app
of its own behind Veritas's login. It works in the homelab as the member,
with the member's permissions, on the models and the monthly budget of the
[AI agent](ai-agent.md) setup. Its one tool is a JavaScript sandbox over
what Veritas offers AI: it has no shell, and no files but its own, kept in
the storage bucket. It asks the member before it removes anything.

## How it works

```mermaid
flowchart LR
    B[Browser] --> W[Home agent<br/>web app, its own host]
    W -- gRPC api --> A[app-server]
    A -- models, budget --> L[LLM provider]
    A --> P[(PostgreSQL + pgvector)]
    A -- files, skills --> S[(S3 bucket)]
    A -- live turn --> R[(Redis)]
    A -. optional .-> H[Hindsight]
    A -. optional .-> Q[SearXNG or Brave]
```

The web app is one more program beside the [dashboard](deployment.md), on a
host of its own, sharing the dashboard's login. Everything else runs in
`app-server`'s `grpc` worker. A conversation and its messages are kept in
PostgreSQL, step by step as the agent works: each script call once it has
run, then the reply. The reply being written streams through Redis, so the
page picks it up again after a reload. A reply is written by the process
that started it: when that process stops, the reply ends there and is not
resumed. The chat then shows it was interrupted, with the steps finished
before kept.

## Permissions

The home agent has no permission of its own:

| Permission | Lets a member |
|---|---|
| `ai_agent.use` | Use the home agent, within their monthly AI budget. Without it every page answers 403. |
| `ai_agent.manage` | Set the web search backend on the Settings page. |

What the agent may do in the homelab is what the member may do: a toolset
offers it only the operations the member's permissions allow (the
[scripting](ai-agent.md#scripting)).

## Setting up

1. Run the [deploy commands](deployment.md#on-every-deploy). `migrate up`
   creates the tables and the `vector` extension, so PostgreSQL needs
   [pgvector](https://github.com/pgvector/pgvector) installed. If the
   migration's role may not create extensions, run `CREATE EXTENSION
   vector;` once as a superuser first.
2. Set up the [AI agent](ai-agent.md#setting-up): a provider with an
   enabled model, a default model, and a monthly budget above $0.
3. Set up storage in the admin console (**Service → Storage**): the bucket
   on the **Connection** tab and a default limit on **Limits**. The agent's
   files count towards each member's limit. Without a bucket the agent
   still answers, but every file, upload and skill fails.
4. Serve the web app from its own host, a sibling of the dashboard's
   (`agent.example.com` beside `id.example.com`), as
   [Bookkeeping](bookkeeping.md#setting-up) is: `SESSION_COOKIE_DOMAIN` in
   the environment of both web apps, and its origin in `app_origins` of
   `@base/site_metadata`. Its environment is the dashboard's: `EDGE_SECRET`,
   `GRPC_API_URL`, `GRPC_EDGE_URL`, `SESSION_COOKIE_DOMAIN`, and
   adapter-bun's `ORIGIN`, `HOST`, `PORT` and `ADDRESS_HEADER`, with
   `BODY_SIZE_LIMIT` above 8 MiB for uploads. The Nix flake builds it as the
   package `home-agent`, which sets `BODY_SIZE_LIMIT` to 16 MiB.
5. Optionally, an embedding model on the AI agent's **System** page, so
   memory is searched by meaning ([Embeddings](ai-agent.md#embeddings)), a
   [Hindsight](ai-agent.md#memory) server, and a web search backend on the
   home agent's Settings page.

## Conversations

A new conversation starts from the home page and is named after the first
line of its first message. Once the agent has answered that message, the
conversation's model writes it a short title, unless the member renamed it
meanwhile. Rename it from its header; the sparkles button in the rename
field has the model write the title anew from the whole conversation (the
summary of its earlier part, then its messages). Each title is a small
model call on the member's budget. The header also holds:

- **Conversation settings**: the model (the default unless the member picks
  another enabled model), its thinking level, the toolsets its scripts may
  use, and **Internet**. Every toolset the member may use is on, except
  `applications`; internet is off. Changes apply from the next message.
- **Files**: the conversation's files and the member's lasting ones, in
  their folders. A folder shows what it holds when it is opened; each file
  is a download, whatever its size. A file or a folder can be deleted, a
  folder with everything in it.
- The tokens all the conversation's model calls read and wrote so far,
  summaries and titles included. Each call reads the conversation again, so
  the total grows faster than the conversation. For a conversation from
  before this total was kept, it starts from its last model call.
- Delete, which also deletes the conversation's files. A conversation
  can't be deleted while it is answering.

**Thinking** is how much the model reasons before answering, from *Off*
to *Max*, chosen on a slider. The slider offers the levels the model takes,
as rig's model catalog lists them; a model the catalog lists no levels for
shows none and always thinks as it would by itself. Until the member moves
the slider, the model uses its own level, where the slider sits when the
catalog says which it is.

A new conversation starts with the model and thinking level the member last
used: the ones of the conversation they last started, changed, or wrote to.
The **Preferences** card on the Settings page shows them and sets them too.

While the agent writes, the send button stops it. A stopped reply keeps
what it did up to the stop: every script call that had finished, with its
result, and the text written so far, marked as cut off. A script still
running at the stop is left out, but what it already did stays done; the
notice names the operations it had started. The agent sees all of this in
its next turn. A conversation answers one message at a time.

The member's message may carry up to 10 files, uploaded with the paperclip
from the second message on (the first creates the conversation). The agent
reads text files and looks at [pictures](#pictures).

## What the agent reaches

The agent answers by running JavaScript. Each script sees, as objects and
classes:

| Object | What |
|---|---|
| The toolsets | `directory`, `permissions`, `applications`, `torrents`, `bookkeeping` and every other module's, as the conversation settings choose, each with only the operations the member may use. The same operations as the [MCP server's tools](mcp.md#tools), and those that take a file. |
| `FileVFD`, `DirectoryVFD` | Files and directories by absolute path, under three directories, and nothing else: `/session` (this conversation's files; uploads land in `/session/uploads`), `/home` (the member's lasting files) and `/skills`. A script reads and writes files of at most 8 MiB; larger ones, such as an encoded video, it lists, copies, removes and hands to operations. Removing a directory removes everything under it. |
| `skills` | The member's skills: list, load, save, remove. |
| `memory` | The member's records: save, get, search, list, remove, and `recall` from Hindsight when it is set up. |
| `web` | `search` when a search backend is set, `fetch` when the conversation has internet. Without either, there is no `web`. |
| `turn` | `set({notifyUser: true})`, which has the member notified when a reply they did not start ends ([Long work](#long-work)). |
| `utils` | `AssSubtitle` and `WebVttSubtitle`, which parse a subtitle file for the script to edit or convert, and write it ([Subtitles](#subtitles)), and `unpack`, which opens a ZIP or 7z archive ([Archives](#archives)). |

A call to an object, or to a file or directory, returns a Promise, which the
agent awaits: `await skills.list()`. It runs several at once with
`await Promise.all([...])`, at most 16 at a time.

Variables last until the reply ends, within 512 MiB: a reply whose
variables hold more starts its scripts over. The agent keeps what it needs
later in a file or in memory.

### Approvals

An operation that can't be undone (removing a torrent or an application)
never runs straight away. The script is refused, and the chat shows the
operation and its exact arguments with **Approve** and **Deny**. Approve,
and the agent is told to call it again with those arguments: that one call
runs. Deny, and it is told to go on without. An approval is used once and
only for its arguments; a pending one survives a reload.

### Long work

A copy, a task or a submission goes on after the reply that started it.
When it ends, the agent is told and continues the conversation by itself,
even when nobody has it open. The member is notified of such a reply only
when the agent asks for it, by setting `notifyUser: true`. It is told to do
so when the work is done, when it failed and can't go on, or when it needs
an answer or an approval, and not for the steps in between. A reply that
fails before the agent asked, such as when the budget is used up, notifies
nobody; the conversation shows it. The notification goes to the inbox
unless the member chose otherwise under **Notifications** on the dashboard.

## Pictures

The agent looks at a picture (JPEG, PNG, GIF or WebP) by showing it to its
model, at most 32 in one reply: one the member uploaded, or a frame of a
video, which the task runner takes. It compares frames with the title before
it encodes a clip. It can have a picture's path written in its top left
corner, white on black, to tell several apart. Larger pictures are scaled
down to 1568 pixels first.

The model sees a picture until the reply ends; the conversation keeps its
path, and the agent shows it again when it needs to. Pictures cost input
tokens on the member's budget. With a model that rig's model catalog lists
as reading no images, the agent has no way to look and asks the member
instead.

## Files

`/home` and `/skills` belong to the member and are shared by all their
conversations; `/session` belongs to one conversation and goes with it.
Files are kept in the storage bucket, under each member's limit. The member
reaches the same files from the **Files** sheet.

A script names a file with `new FileVFD("/session/notes.md")` and a
directory with `new DirectoryVFD("/session/out")`, which makes it when it
is missing, and reads, writes, lists, copies and removes through their
methods. Where an operation takes a file, such as `torrents.copy`,
`stream.submit`, `stream.add_subtitle` or `tasks.queue`, the agent passes
the VFD itself, and the operation is given access to it for that call only:
there is no token to copy, and a file it reads cannot become one it writes.
Only `/session` and `/home` can be passed; `/skills` stays with the agent.

### Archives

The agent unpacks ZIP and 7z archives in its script, without a background
task: it reads the files inside and saves those it needs. The archive may be
at most 8 MiB, as any file a script reads, hold at most 1000 entries and
unpack to at most 64 MiB; a file inside over 8 MiB can be read but not
saved. Characters a path cannot have, such as spaces and Japanese, become
`_` in the names it saves. Other formats (RAR, tar), encrypted archives and
an archive with a path that leads out of it are refused, and so are the rarer
compression methods (such as BZip2, Zstandard and PPMd). The agent cannot
make an archive.

## Subtitles

The agent edits and converts ASS and WebVTT files (at most 8 MiB, UTF-8 or
UTF-16 with a byte order mark) in its script, without a background task:
dropping lines, shifting times, changing styles, or making WebVTT of an ASS
file. It is told what a file held that could not be read, and a change that
would break the file is refused. Comments in a file (`;` in ASS, `NOTE` in
WebVTT) are not kept. SSA v4 (`.ssa`) files and other encodings, such as
Shift_JIS, are not read. The result is a file of the conversation, which the
agent can add to an episode of the [streaming
platform](stream.md#from-the-home-agent) for a member holding
`stream.manage`.

## Skills

A skill is a set of instructions for a kind of task: a name (lowercase
words joined by hyphens, at most 64 characters), a description and a body
in Markdown, kept as `/skills/<name>/SKILL.md` with any files beside it. A
member's skills are their own. The agent sees each enabled skill's name and
description in every conversation, up to 100 skills, and loads the body
when a task calls for it. The member writes skills on the **Skills** page;
the agent can write them too.

## Memory

The **Memory** page lists the records the agent keeps about the member and
the household: short texts of a kind (*Profile*, *Preference*, *Fact*,
*Note*) under a key unique within the kind, at most 2 000 per member. Both
the member and the agent add, edit and delete them. A **pinned** record is
shown to the agent in every conversation, within about 4 000 characters
in all; keep pinned records few. The agent searches the rest.

With an embedding model, a search finds records by meaning ("beverage"
finds a record about espresso) and by keyword besides. Without one, it is
by keyword only, as for a record saved before the model was set or changed
until it is saved again. Each embedding is a small call on the member's
budget.

With Hindsight set up, the agent also recalls from it before answering the
member, and each finished reply to the member is kept there for later
recall.

## Web

The agent reaches the web two ways, each off until set:

- **Search**, for every member's agent, once a backend is set on the
  Settings page: [SearXNG](https://docs.searxng.org) (its address; turn on
  the JSON format, `formats: [html, json]` under `search` in its
  `settings.yml`) or [Brave Search](https://brave.com/search/api/) (an API
  key). Searching needs no internet access on the conversation, and the
  SearXNG address may be on the local network.
- **Fetch**, per conversation with **Internet** on: public pages, HTML
  answered as Markdown, at most 100 000 characters, or saved as a file.
  Addresses on the local network (loopback, private, link-local, CGNAT)
  are refused, by name or by redirect, so the agent can't reach the
  homelab's own services this way.

## Long conversations

When a conversation's last model call read and wrote at least
`compact_at_tokens` tokens, the next message first summarizes the earlier
part with the conversation's model, keeping about `keep_recent_tokens` of
the newest messages word for word. The chat marks the place as *Earlier
messages were summarized*; the transcript stays whole. The summary costs a
model call on the member's budget.

| Key | Fields (default) |
|---|---|
| `@home_agent/agent` | `compact_at_tokens` (60 000; 8 000 to 1 000 000), `keep_recent_tokens` (8 000) |

Lower `compact_at_tokens` for a model with a small context window:

```sh
manage-tool config set @home_agent/agent '{"compact_at_tokens":24000,"keep_recent_tokens":4000}'
```

## When it does not work

| Symptom | Cause |
|---|---|
| The home agent redirects to sign-in again and again | `SESSION_COOKIE_DOMAIN` is unset on one of the web apps, or is not a parent domain of both hosts. |
| Sign-in ends with an error instead of returning to the agent | Its origin is not in `app_origins`. |
| 403 on every page | The member does not hold `ai_agent.use`. |
| "No AI model is configured" | No default model on the AI agent's System page, and the conversation picks none. |
| The reply ends with "budget used up" | The member's monthly AI budget is spent ([Budgets](ai-agent.md#budgets)). |
| The reply ends with "too many steps" | The task needed more model calls than *Max turns* on the AI agent's System page. What it did is kept; raise the setting or ask again. |
| Files, uploads and skills fail | No storage bucket is set, or the member's storage limit is reached. |
| An upload fails with 413 | The file is over 8 MiB, or `BODY_SIZE_LIMIT` on the web app is lower. |
| The agent says it has no web access | No search backend is set, and the conversation's **Internet** is off. |
| Web search fails with SearXNG | Its JSON format is not enabled, or `app-server` can't reach its address. |
| Memory search finds only exact words | No embedding model is set, or the record was saved before it was. Saving the record again embeds it. |
| `migrate up` fails on `CREATE EXTENSION vector` | pgvector is not installed on the PostgreSQL server, or the migration role may not create extensions. |
| A reply stops in the middle after a deploy | The `app-server` writing it restarted. Send the message again. |
