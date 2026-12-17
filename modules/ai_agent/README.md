# `ai_agent`

Shared LLM access for AI applications: operator-held provider keys, a
monthly USD budget per member, hourly usage records, and runs streamed
through Redis. The chapter [`docs/ai-agent.md`](../../docs/ai-agent.md) says
how to run it; this is the crate's reference.

It also holds the scaffolding applications build on: the system-prompt slots
(`utils/preamble.rs`), skills, Hindsight memory, and the `run_script` tool,
which runs [`automation_script`](../../lib/automation_script) over the
modules' [`ai_toolset`](../../lib/ai_toolset) toolsets. No application
ships: `AgentService`'s `RunAgent` is the entry point one calls, with its own
`AgentProfile`.

Depends on `base`, `membership`, `rebac`, `type_safe_data`, `ai_toolset` and
`automation_script`, and on no module that has a toolset: `app-server` hands
it the `Toolsets`. Nothing depends on it but the binaries. Models are called
through [Rig](https://rig.rs) 0.47, connected by catalog reference
`vendor/model`.

## Permissions

| Permission | Gates |
|---|---|
| `ai_agent.use` | `RunAgent` |
| `ai_agent.spend_control` | budgets, and reading other members' usage |
| `ai_agent.manage` | providers, models, settings, skills, memory backend |

No built-in role holds them (`DEFAULT_ROLES = &[]`). `manage-tool ai-agent
seed-role` (`RoleSeedService`) creates the organization custom role "Spend
control" holding `ai_agent.spend_control`, through membership's role entity
queries (`entities/db/spend_role.rs`); rerunning converges.

## Configuration

| Key | Fields (default) |
|---|---|
| `@ai_agent/agent` | `system_prompt` (`""`), `default_model` (none), `max_turns` (8), `max_output_tokens` (4096) |
| `@ai_agent/budget` | `default_monthly_micro_usd` (0) |

## What is stored

| Where | What |
|---|---|
| `ai_agent.provider` | one row per Rig vendor: base URL, API key encrypted under `MAILER_SECRET_KEY` bound to the row's ID |
| `ai_agent.model` | a provider's models, enabled flag, prices in micro-USD per million tokens (input, output, cached input, cache write) |
| `ai_agent.member_budget` | a member's own monthly budget; none: the default |
| `ai_agent.usage_hourly` | requests, tokens and cost (nano-USD) per member × hour × provider × model; never a zero row |
| `ai_agent.usage_receipt` | call IDs already counted, kept 7 days |
| `ai_agent.skill` | named instructions |
| `ai_agent.memory_backend` | the Hindsight server, at most one row; none: memory off |
| Redis `ai_agent_run` | a run's chunks (`StreamBuffer`, 10 min TTL after the last append) |
| Redis `ai_agent_run_owner` | a run's member (1 h) |

Usage rows keep the vendor and model names as text, so they outlive a
deleted provider. Money is integers throughout: budgets in micro-USD, costs
in nano-USD.

## Services and rules

| Service | Operations | Rule |
|---|---|---|
| `ProviderService` | `ListVendors`, providers and models CRUD | `ai_agent.manage` |
| `SettingsService` | agent settings, memory backend | `ai_agent.manage` |
| `SkillService` | skills CRUD | `ai_agent.manage` |
| | `SkillIndex`, `LoadSkill` | unguarded, for `AgentService` |
| `SpendService` | `GetUsageSummary`, `ListHourlyUsage` (≤ 31 days) | the member itself, or `ai_agent.spend_control` |
| | default budget, `ListMemberSpend` (500 rows), `SetMemberBudget`, `ClearMemberBudget` | `ai_agent.spend_control` |
| | `Allowance` | unguarded, for `AgentService` |
| `ModelGateway` | `ResolveModel` → a connected Rig model | unguarded |
| `MemoryService` | `Recall`, `Retain` | unguarded |
| `AgentService` | `RunAgent` | `ai_agent.use` |
| | `SubscribeRun` | the run's own member |
| `RoleSeedService` | `SeedSpendControlRole` | unguarded, `manage-tool` only |

gRPC (`proto/ai_agent/api/`, api listener only): `ProviderService`,
`SettingsService`, `SkillService`, `SpendService`, and `RunService`, whose
one server-streaming `SubscribeRun` relays a run's chunks from an index. No
RPC starts a run.

Errors are the module's own (`error.rs`): budget used up
(`RESOURCE_EXHAUSTED`), no usable model (`FAILED_PRECONDITION`), provider
connection refused (`UNAVAILABLE`), a taken name (`ALREADY_EXISTS`), and
`base::Error` for the rest.

## A run

`RunAgent` resolves the model (the input's, else `default_model`), checks
the allowance, builds the preamble — slots `Site` (the system prompt),
`Application` (the profile's instructions), `Scripting` (the index of the
script globals), `Skills` (the index) and `Memory` (a recall on the prompt),
in that order, blank ones skipped — records the owner, and spawns the run on
the current process. The task maps Rig's multi-turn stream to `RunChunk`s:
text, reasoning, tool call, tool result, `TurnRetried` (drop the text since
the last tool result), then `Completed` or `Failed` (`BudgetExhausted`,
`Provider`, `MaxTurns`, `Internal`).

After each model call with non-zero usage it prices the call
(`utils/cost.rs`: cached and cache-write tokens at their own rates, the rest
of the input at the input rate), publishes `UsageRecorded`, and fails the
run with `BudgetExhausted` once spent-at-start plus the run's total reaches
the budget. The allowance is read from PostgreSQL, so a concurrent run's
cost is seen only once recorded. A completed run with memory retains the
exchange as the document named by the run ID.

Tools: `run_script` (one `ScriptSession` per run, started on first use;
a timeout drops it, so the next call starts clean) and `load_skill`.

A script's globals are the toolsets `AgentService` was given
(`services/tools.rs`, `globals`): `app-server` passes `directory`,
`permissions`, `applications` and `torrents`. When the run starts, each
toolset's permission gate is asked what the caller may use; a global has
only those operations as methods, and a toolset with none is no global, so
the `Scripting` slot never describes what the caller would be refused. A
method takes the script's first argument and runs the operation as the run's
caller, which proves the same rule as the matching MCP tool or gRPC handler.
The gate is asked once per run: a permission granted meanwhile shows in the
next run, and one revoked meanwhile is refused by the operation.

The `Scripting` slot is an index, like the `Skills` slot: one line per
global with its description and its calls (`add(args)`, `list()`). What an
operation does and the schema of its argument are not in the prompt; the
agent evaluates `describe("torrents")` or `describe("torrents.add")` in a
script when it needs them. The prompt therefore grows by a line per toolset
and a few characters per operation, and a schema costs tokens only in the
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
key is stored. Recall failures are logged and the run goes on.

## Tests

| File | Needs | Checks |
|---|---|---|
| unit tests | nothing | costs, periods, preamble order, event folding, call de-duplication, chunk and usage mapping, bank IDs, script globals following the permission gate |
| `tests/usage.rs` | PostgreSQL | a call counted once, hour rows summed, providers kept apart, no zero rows, month sums, member spend listing |
| `tests/run.rs` | PostgreSQL, Redis, Iggy | streaming to completion, refusal and stop on budget, a script reaching a toolset, another member refused, with Rig's mock model |
| `tests/seed.rs` | PostgreSQL | seeding twice creates one role |
