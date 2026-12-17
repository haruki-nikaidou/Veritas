# `automation_script`

A JavaScript runtime for tools: scripts run on
[boa](https://boajs.dev) and reach the outside only through host objects the
embedder registers. Used by `modules/ai_agent`'s `run_script` tool; it
depends on no module.

## Use

```rust
let session = ScriptSession::spawn(hosts, Limits::default(), tokio::runtime::Handle::current())?;
let out = session.eval("torrents.list().torrents.length".into()).await?; // out.value, out.logs
```

- A `HostObject` is one global (`name`) with methods described by
  `MethodSpec` (name, description, optional JSON Schema of the single
  argument). `call` gets the arguments as JSON and returns JSON or a
  `HostError`.
- `api_index(&hosts)` renders one line per object for a system prompt: its
  description and its calls, `add(args)` or `list()`, without what a method
  does or the schema of its argument.
- A script reads those when it needs them: `describe("torrents")` returns
  the object with every method, `describe("torrents.add")` one method, each
  as `{ method, description, args }` with `args` the argument's JSON Schema
  or `null`. A name nothing has is a catchable JS `Error`. It is no host
  call, so it does not count against `host_calls_per_eval`.
- A script calls methods synchronously; a `HostError` or a host-call timeout
  is a catchable JS `Error` with its message.
- `console.log`/`info`/`warn`/`error` lines are returned in `logs`.
- The value of the last expression is the result, as JSON (`undefined` is
  `null`).

## Design

boa's `Context` is `!Send`, so each session owns one OS thread
(`automation-script`) holding the context for its life; `eval` sends jobs to
it. Globals therefore persist between evaluations, and dropping the session
ends the thread. Native functions capture only indices and read the
session's state from a thread-local: no traced captures, no `unsafe`. Host
calls block that thread on the given Tokio runtime.

Nothing but the host objects, `console` and `describe` is registered: no
`boa_runtime`, `fetch`, module loader, file or process access. `console` and
`describe` are registered last, so a host object of either name is replaced.

A prompt that carried every method's description and schema would grow with
the embedder's whole API and be paid on every model call. The index is one
line per object, and `describe` moves the rest to the turn that needs it:
the prompt grows with the number of objects, the conversation with the
methods actually used.

## Limits

| `Limits` field | Default | When hit |
|---|---|---|
| `loop_iterations` | 1 000 000 | `ScriptError::Limit("loop iterations")`, uncatchable |
| `recursion` | 128 | `Limit("recursion")`, uncatchable |
| `host_calls_per_eval` | 64 | a catchable `Error("too many host calls")` |
| `host_call_timeout` | 15 s | a catchable `Error("the call timed out")` |
| `eval_timeout` | 60 s | `ScriptError::Timeout`; drop the session |
| `max_code_bytes` | 32 KiB | `Limit("code size")` |
| `max_result_bytes` | 64 KiB | `Limit("result size")` |
| `max_log_bytes` | 16 KiB | further lines dropped |

boa has no time budget, so a script stuck in a host-free loop is stopped by
the iteration limit, not the timeout; after `Timeout` the thread may still
be busy, which is why the caller discards the session.

## Tests

Unit tests in `src/session.rs` (`cargo test -p automation_script`):
globals persisting, JSON round trips, catchable host errors, an endless loop
hitting the limit with the session still usable, no ambient capabilities,
captured console lines, `describe` for an object, a method and an unknown
name, and the index.
