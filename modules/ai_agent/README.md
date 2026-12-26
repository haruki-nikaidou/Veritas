# `ai_agent`

Shared LLM access for AI applications: operator-held provider keys, a
monthly USD budget per member, hourly usage records, metered runs and
embeddings. The chapter [`docs/ai-agent.md`](../../docs/ai-agent.md) says
how to run it; this is the crate's reference.

It also holds the scaffolding applications build on: the system-prompt slots
(`utils/preamble.rs`), Hindsight memory, and the `run_script` tool, which
runs [`automation_script`](../../lib/automation_script) over the modules'
[`ai_toolset`](../../lib/ai_toolset) toolsets and the application's own
script objects. An application calls `StartRun` and drives the run it gets
back; [`home_agent`](../home_agent) is the one that ships.

It has one toolset of its own, `bugs` (`src/ai/`): the bug reports agents
file about Veritas's tools. `app-server` hands it back with every other
module's.

Depends on `base`, `membership`, `rebac`, `type_safe_data`, `ai_toolset` and
`automation_script`, and on no other module that has a toolset: `app-server`
hands it the `Toolsets`. Applications depend on it; it names none of them. Models
are called through [Rig](https://rig.rs) 0.47, connected by catalog
reference `vendor/model`.

## Permissions

| Permission | Gates |
|---|---|
| `ai_agent.use` | `StartRun`, `UsableModels`, filing, editing and reading bug reports |
| `ai_agent.spend_control` | budgets, and reading other members' usage |
| `ai_agent.manage` | providers, models, settings, memory backend, deleting bug reports |

No built-in role holds them (`DEFAULT_ROLES = &[]`). `manage-tool ai-agent
seed-role` (`RoleSeedService`) creates the organization custom role "Spend
control" holding `ai_agent.spend_control`, through membership's role entity
queries (`entities/db/spend_role.rs`); rerunning converges.

## Configuration

| Key | Fields (default) |
|---|---|
| `@ai_agent/agent` | `system_prompt` (`""`), `default_model` (none), `max_turns` (8), `max_output_tokens` (4096), `embedding` (none: `provider`, `model`, `dimensions`, `input_price` in micro-USD per million tokens) |
| `@ai_agent/budget` | `default_monthly_micro_usd` (0) |

## What is stored

| Where | What |
|---|---|
| `ai_agent.provider` | one row per Rig vendor: base URL, API key encrypted under `MAILER_SECRET_KEY` bound to the row's ID |
| `ai_agent.model` | a provider's models, enabled flag, prices in micro-USD per million tokens (input, output, cached input, cache write) |
| `ai_agent.member_budget` | a member's own monthly budget; none: the default |
| `ai_agent.usage_hourly` | requests, tokens (cached input, cache write, other input, output; none counted twice) and cost (nano-USD) per member × hour × provider × model; never a zero row |
| `ai_agent.usage_receipt` | call IDs already counted, kept 7 days |
| `ai_agent.memory_backend` | the Hindsight server, at most one row; none: memory off |
| `ai_agent.bug_report` | a bug report: title, Markdown body, time, and the key its agent edits it with |

The module keeps no runs: the application that starts one keeps what it
said.

Usage rows keep the vendor and model names as text, so they outlive a
deleted provider. Money is integers throughout: budgets in micro-USD, costs
in nano-USD.

## Services and rules

| Service | Operations | Rule |
|---|---|---|
| `ProviderService` | `ListVendors`, providers and models CRUD | `ai_agent.manage` |
| `SettingsService` | agent settings (an embedding model must be on a provider speaking OpenAI's or Gemini's API), memory backend | `ai_agent.manage` |
| `SpendService` | `GetUsageSummary`, `ListHourlyUsage` (≤ 31 days) | the member itself, or `ai_agent.spend_control` |
| | default budget, `ListMemberSpend` (500 rows), `SetMemberBudget`, `ClearMemberBudget` | `ai_agent.spend_control` |
| | `Allowance` | unguarded, for `AgentService` |
| `ModelGateway` | `ResolveModel` → a connected Rig model | unguarded |
| `MemoryService` | `Recall`, `Retain` | unguarded |
| `AgentService` | `StartRun`, `UsableModels` | `ai_agent.use` |
| | `Complete` | unguarded, for applications' services |
| `EmbeddingService` | `Embed` | unguarded, for applications' services |
| `BugReportService` | `FileBugReport`, `EditBugReport` (toolset `bugs` only), `ListBugReports`, `GetBugReport` | `ai_agent.use` |
| | `DeleteBugReport` (gRPC only) | `ai_agent.manage` |
| `RoleSeedService` | `SeedSpendControlRole` | unguarded, `manage-tool` only |

gRPC (`proto/ai_agent/api/`, api listener only): `ProviderService`,
`SettingsService`, `SpendService` and `BugReportService`. No RPC starts a
run, and none files or edits a bug report.

Errors are the module's own (`error.rs`): budget used up
(`RESOURCE_EXHAUSTED`), no usable model (`FAILED_PRECONDITION`), provider
connection refused (`UNAVAILABLE`), a taken name (`ALREADY_EXISTS`), and
`base::Error` for the rest.

## Bug reports

The toolset `bugs`: `complain`, `edit`, `list` and `get`. A caller is a
member, whichever agent acts for it, so the agent that filed a report is
known by the report's edit key: 122 random bits, only in `complain`'s result.
`edit` takes it for an hour after the report was filed (`EDIT_WINDOW`);
afterwards, and for any other key, it answers "not found". A title is at most
200 characters, a body 16 000. A report does not record who filed it, because
every holder of `ai_agent.use` reads it.

## A run

`StartRun` resolves the model (the input's, else `default_model`), checks
the allowance and builds the preamble — slots `Site` (the system prompt),
`Application` (the application's instructions), `Scripting` (the index of
the script globals) and `Context` (what the application adds: its skills,
pinned records, a summary), in that order, blank ones skipped. A thinking
level (`reasoning`, by rig's name) is sent when the model takes it, as rig's
catalog says; any other, or none, leaves the model's own. `UsableModels`
lists each model's levels (`utils/reasoning.rs`) for an application's picker.
`StartRun` answers a `MeteredRun`, which makes progress only while its
`next()` is awaited and is cancelled by dropping it. Each `RunEvent` is
text, reasoning, a tool call, a
tool result, `TurnRetried` (drop the text since the last tool result),
`Usage` or `Committed`, then exactly one `Finished` or `Failed`
(`BudgetExhausted`, `Provider`, `MaxTurns`, `Internal`). The run hands out
what it added after the prompt as it goes, so the application can store it
while the run is still going: each tool batch as `Committed` once every call
in it is answered (the assistant message calling the tools, then their
results), and what follows the last batch in `Finished`. A batch still
running when the run is dropped or fails is never handed out; a run out of
turns commits its last batch before failing. `utils/batch.rs` folds the
stream into these batches.

After each model call with non-zero usage the run prices the call
(`utils/cost.rs`: cached and cache-write tokens at their own rates, the rest
of the input at the input rate), publishes `UsageRecorded`, and fails with
`BudgetExhausted` once spent-at-start plus the run's total reaches the
budget. The allowance is read from PostgreSQL, so a concurrent run's cost is
seen only once recorded. `Complete` is one metered model call without
tools, for work such as summaries; `Embed` embeds up to 16 texts with the
configured model on the member's budget, or answers `None` without one.

Tools: `run_script` only (one `ScriptSession` per run, started on first
use, so each call is the next input of one REPL; a script past its 60 s is
stopped and the session kept, and one that goes on computing regardless
drops it, so the next call starts clean). An input is the body of an async
function, so `await` works at its top. Every call that reaches the system
returns a Promise: `await torrents.list()`, or `await Promise.all([...])` for several
at once, at most 16 in flight. The tool answers `{ result, outputs, logs }`:
the last expression's value, what the script passed to `print(name, value)`,
and its console lines. A script that throws, or leaves a rejected Promise
unhandled, answers an error result `{ error, outputs, logs }`, so what it
printed before the failure is kept.
An answer past 32 000 characters is cut to its first ones with a note
saying so: the answer stays in the application's history, and one larger
than the model's context would fail every later call of the conversation.

`await show(name, file)` in a script puts a picture beside the answer, which
lists each under `pictures`; an error answer carries none. It exists unless rig's
catalog says the run's model reads no images
(`ResolvedModel::reads_pictures`). `Committed` and `Finished` hand the
pictures out as base64 in the tool result: an application that keeps its
history should leave them out, as the home agent does, or every later call
sends them again.

A script's globals are the toolsets named in `StartRun.toolsets`
(`services/tools.rs`, `globals`), then the application's own `hosts`, and its
`namespaces`: classes and functions computed in the script's own thread, for
quick work that needs no permission.
When the run starts, each toolset's permission gate is asked what the
caller may use; a global has only those operations as methods, and a
toolset with none is no global, so the `Scripting` slot never describes what
the caller would be refused. A method takes the script's first argument and
runs the operation as the run's caller: the toolset proves the operation's
rule, the same as the matching MCP tool or gRPC handler, then asks the
run's `Approver` (`StartRun.approver`, which every application must give;
the home agent's asks the member before a `Destroy`). A refusal rejects the
call's Promise with its message. The permission gate is asked once per run:
a permission granted meanwhile shows in the next run, and one revoked
meanwhile is refused by the operation.

The `Scripting` slot is an index in TypeScript: each global with its
description and the signatures of its methods
(`add(input: AddArgs): Promise<Added>`). What an operation does and what its
types are is not in the prompt; the agent evaluates `describe("torrents")` or
`describe("torrents.add")` in a script when it needs them, which declares one
level of types, or `describe("torrents.add", 2)` for one more. The prompt
therefore grows by a line per operation, and a type costs tokens only in the
runs that read it. A `describe` is a `run_script` call, so it takes one of
the run's `max_turns`.

## Events and jobs

| Event | Topic | Key | Handler |
|---|---|---|---|
| `UsageRecorded` | `ai_agent_usage` (3 partitions) | member, hour, provider, model | `RecordUsageHandler` |

`UsageRecorded` is `Associative`: a batch of one key folds into one event
by concatenating its calls, written in a single statement
(`sql/record_usage.sql`) that inserts the call IDs into `usage_receipt` and
adds only the fresh ones to the hour's row, so a redelivered event counts
once. A member deleted meanwhile drops the event. The cron job
`DeleteOldUsageReceipts` (hourly) deletes receipts older than 7 days.

## Memory

Hindsight's HTTP API: retain to `banks/<prefix>-<member>/memories`
(asynchronous), recall from `…/memories/recall` (a never-written bank's 404
is an empty recall); 10 s per request, `Authorization: Bearer` only when a
key is stored. `Recall` and `Retain` are unguarded; the application decides
what to recall and retain, and logs a recall that fails.

## Tests

| File | Needs | Checks |
|---|---|---|
| unit tests | nothing | costs, periods, preamble order, event folding, call de-duplication, event and usage mapping, bank IDs, script globals following the permission gate and the op gate |
| `tests/usage.rs` | PostgreSQL | a call counted once, hour rows summed, providers kept apart, no zero rows, month sums, member spend listing |
| `tests/run.rs` | PostgreSQL, Redis, Iggy | streaming to `Finished`, refusal and stop on budget, a script reaching a host object, a toolset left out not reached, a run out of turns keeping its messages, `Complete`, with Rig's mock model |
| `tests/bug_report.rs` | PostgreSQL, Redis | the toolset: an edit only with the report's key and within the hour, nothing without `ai_agent.use` |
| `tests/settings.rs` | PostgreSQL, Redis | an embedding model refused on a provider that does not embed and accepted on one that does |
| `tests/seed.rs` | PostgreSQL | seeding twice creates one role |
