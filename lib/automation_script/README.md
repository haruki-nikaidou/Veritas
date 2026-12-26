# `automation_script`

A JavaScript runtime for tools: scripts run on
[boa](https://boajs.dev) and reach the outside only through host objects the
embedder registers. Used by `modules/ai_agent`'s `run_script` tool; it
depends on no module.

## Use

```rust
#[global_allocator]
static ALLOCATOR: automation_script::Allocator = automation_script::Allocator;

let globals = Globals { hosts, files: Some(file_system), namespaces, pictures: true };
let session = ScriptSession::spawn(globals, Limits::default(), tokio::runtime::Handle::current())?;
let out = session.eval("print('count', torrents.list().torrents.length)".into()).await?;
// out.result, out.outputs, out.pictures, out.logs
```

- A `HostObject` is one global (`name`) with methods described by
  `MethodSpec` (name, description, and the `ai_toolset::TypeSpec`s of the
  single argument and of the result). `call` gets the arguments as JSON and
  returns JSON or a `HostError`.
- A `FileSystem`, when given, backs the classes `VirtualFileDescriptor`,
  `FileVFD` and `DirectoryVFD` (below).
- A `Namespace` is one global that holds classes and functions computed on
  the session's thread (below).
- `api_index(&globals)` declares each object, class and namespace in
  TypeScript for a system prompt: its description and its calls,
  `add(input: AddArgs): Added`, without what a method does or what the types
  are.
- A script reads those when it needs them: `describe(name, depth = 1)`
  answers TypeScript declarations as text (below), for an object
  (`"torrents"`), a class (`"FileVFD"`), one method of either
  (`"torrents.add"`), or a namespace, what is in it and one member of a
  class in it (`"utils"`, `"utils.AssSubtitle"`,
  `"utils.AssSubtitle.events"`). A name nothing has is a catchable JS
  `Error`. It is no host call, so it does not count against
  `host_calls_per_eval`.
- A script calls methods synchronously; a `HostError` or a host-call timeout
  is a catchable JS `Error` with its message.
- `print(name, value)` keeps `value` as an output and returns `undefined`,
  so an input that ends with a `print` does not echo the value again.
  Outputs are an ordered list: a loop or a repeated name keeps every value.
- `console.log`/`info`/`warn`/`error` lines are returned in `logs`.
- `show(name, file)` keeps a picture (below).
- The value of the last expression is echoed as `result`, as JSON
  (`undefined` is `null`). When an input throws or hits a limit, `result` is
  the error, and the outputs and console lines from before it are kept.

## Declarations

`describe("tasks.cancel")` answers what a `.d.ts` file would say
(`src/declare.rs`):

```ts
declare const tasks: {
  /** Cancel task `id`: a queued one at once, a running one within seconds. */
  cancel(input: IdArgs): Cancelled;
};

interface IdArgs {
  /** The task's ID. */
  id: string;
}

interface Cancelled {
  /** Whether it was queued or running. */
  cancelled: boolean;
}
```

`depth` is how many levels of types are declared: 0 is the signature alone,
1 also the types it names, 2 also the types those name. Types left out are
named in a last comment with the call that declares them. A type is declared
once, however often it is named; two different types of one name are
numbered (`Track`, `Track2`), as a type is when its argument may leave out a
field its result always has.

The types are made from the JSON Schemas of the Rust types, which `mcp`
sends as they are, so one doc comment serves both. What TypeScript cannot
say goes in the comment: a number's range and the default of an optional
field. `integer` is a number without a fraction. A schema's `x-vfd` lists the
VFD classes a field takes. The declarations of the VFD classes are written
by hand (`src/files.rs`); those of a namespace's classes come from schemas
as well.

## Values as JSON

Host-call arguments, printed values and the result are converted as
`JSON.stringify` would (`toJSON`, enumerable own string keys, `undefined`
left out, `2` for a computed `2.0`), not with boa's `to_json`, which ignores
the first two. The runtime's own objects differ:

| Value | Host-call argument | Printed, logged, echoed |
|---|---|---|
| A VFD | `{"$vfd": …}`, what `FileSystem::send` makes of it; refused unless `canSend` | `{path, kind, canSend}` |
| `Uint8Array` | its bytes, as numbers | `"<N bytes>"` |
| A function | refused | left out |
| An object of the script's own with the key `$vfd` | refused | as any object |

So `{"$vfd": …}` reaches a host only from a real VFD, which is what lets
an operation trust it (`ai_toolset::ReadVfd`/`WriteVfd`).

## VFDs

`new FileVFD(path, {create})` and `new DirectoryVFD(path, {create})` name a
file or a directory of the `FileSystem`; both extend
`VirtualFileDescriptor`, whose readonly `path` and `canSend` they share.
`create` defaults to true: a `FileVFD` then skips the check that the file
exists (its first `write` creates it), a `DirectoryVFD` makes the directory
when it is missing. With `create: false` both throw unless the path exists
as that kind. The path is kept in native data that only the constructors
and the file system's answers (`list`, `write`, `copyTo`, `file`, `dir`)
set, so an object given the prototype by hand is refused. Bytes cross as
`Uint8Array`; `readText()` decodes UTF-8 on the host. Every method is a host
call.

## Namespaces

```rust
let utils = Namespace::new("utils", "Quick work on data the script has.").class(
    Class::new("AssSubtitle", "An ASS file.", AssSubtitle::parse, AssSubtitle::write)
        .function(Function::new("parseText", "…", "text", |text: String| Ok(tokens(&text)))),
);
```

A `Class` is over a file format: a struct `T` that is `Default`, serde and
`JsonSchema`, a `fn(&[u8]) -> Result<T, E>` and a `fn(&T) -> Result<String,
E>`. `new utils.AssSubtitle(source)` parses a `FileVFD` or a string
(`T::default()` without one) and gives the instance the fields of `T` as
ordinary own properties. The script edits them as it likes; `toString()`
converts them back to a `T`, so a field of the wrong type or an unknown name
is refused with its path (`events[12].start_ms: …`), and writes it. An
instance keeps nothing on the Rust side, so nothing can disagree with its
fields. A `Function` takes one argument, and is a static method of a class
or sits in the namespace itself.

`Function::unpack` is the one kind of function whose argument and result are
not JSON. It takes a `Uint8Array`, which the Rust function reads where it is,
and answers `Unpacked[]`: files with their `path`, a path a `FileVFD` takes
(`save_as`) and their content, a `Uint8Array` each. The Rust function is told
how many bytes the contents may take together, half of what the session's
memory has left, and must keep to it.

All of it runs on the session's thread while the script waits, outside
`host_calls_per_eval` and `host_call_timeout`; only reading a `FileVFD` is a
host call. So a namespace is for pure work, bounded by the data the script
already has: what needs a permission is a toolset's operation, and what
takes long is a task.

## Pictures

`show(name, file, { title_card })` keeps the picture in a `FileVFD` for who
reads the result, in `out.pictures`. It exists when `Globals.pictures` says
the reader sees pictures and there is a `FileSystem`. `src/picture.rs`
decodes every file (JPEG, PNG, GIF, WebP, by content), so a broken one is a
catchable `Error` here and not a refusal by the model's provider. One of at
most 1568 pixels a side and 512 KiB is passed on as it is; any other is
scaled down, turned as its EXIF says and written as a JPEG. Over 50
megapixels it is refused before it is decoded.

`title_card` writes the file's path in the top left corner, white on a black
rectangle, in Noto Sans Mono at 16 to 32 pixels by the picture's width. A
path too long for the picture is cut to its last characters, after `...`.
The font has ASCII only, as the paths do.

## A REPL

A session is a REPL, like the DevTools console: what an input declares
(`var`, `let`, `const`, `class`, functions) stays reachable from the later
inputs, and a later input may declare the same name again, which shadows
the earlier binding. Earlier closures keep the binding they captured; an
assignment without a declaration (`n = 10`) updates the binding they share.

boa has no REPL mode, and the global lexical bindings of a script cannot be
removed, so an input is not run as a script. It runs as a direct `eval`
called from the scope of the previous input, which gives it a lexical scope
of its own nested in the earlier ones. A function declaration appended to
the input after a line break is hoisted before the input runs, closes over
the input's scope, and is handed back, even when the input throws, as the
scope of the next input. A declaration leaves the completion value alone,
and the line break keeps positions in errors those of the input; the
error's frame and position in that function are cut from the message. An
input that fails to parse declares nothing and leaves the scope as it was;
one that starts with `"use strict"` keeps its declarations to itself.

## Design

boa's `Context` is `!Send`, so each session owns one OS thread
(`automation-script`) holding the context for its life; `eval` sends jobs to
it. Globals therefore persist between evaluations, and dropping the session
ends the thread. Native functions capture only indices and read the
session's state from a thread-local: no traced captures. The only `unsafe`
is `Allocator`, which passes every call on to the system allocator. Host
calls block that thread on the given Tokio runtime.

Nothing but the host objects, the VFD classes, the namespaces, `console`,
`describe`, `print` and `show` is registered: no `boa_runtime` (so no
`TextDecoder`), `fetch`, module loader, file or process access. The functions
and `console` are registered last, so a host object of any of these names is
replaced.

A prompt that carried every method's description and types would grow with
the embedder's whole API and be paid on every model call. The index is one
line per method, and `describe` moves the rest to the turn that needs it:
the prompt grows with the number of objects, the conversation with the
methods actually used.

## Limits

| `Limits` field | Default | When hit |
|---|---|---|
| `loop_iterations` | 1 000 000 | `ScriptError::Limit("loop iterations")`, uncatchable |
| `recursion` | 128 | `Limit("recursion")`, uncatchable |
| `host_calls_per_eval` | 65 536 | a catchable `Error("too many host calls")`; VFD methods count |
| `host_call_timeout` | 15 s | a catchable `Error("the call timed out")` |
| `eval_timeout` | 60 s | `SessionError::Timeout`; drop the session |
| `max_code_bytes` | 32 KiB | `Limit("code size")` |
| `max_result_bytes` | 64 KiB | outputs and result together; a `print` past it is a catchable `Error`, a result past it `Limit("result size")` |
| `max_log_bytes` | 16 KiB | further lines dropped |
| `max_memory_bytes` | 512 MiB | see below |
| `max_pictures` | 32 | a catchable `Error`; counted over the session, as a reader is sent every picture again with each later answer |

boa has no time budget, so a script stuck in a host-free loop is stopped by
the iteration limit, not the timeout; after `Timeout` the thread may still
be busy, which is why the caller discards the session.

### Memory

boa has no heap limit, and bindings persist across inputs, so the limit is
the session's and ours to keep. `Allocator`, which the binary installs as
its global allocator, counts what each session thread allocates and frees;
`ScriptSession::spawn` refuses to start without it. A failed allocation
aborts the process, so the allocator never refuses one; the count is
checked where the runtime can still throw, each time after a garbage
collection:

- an `ArrayBuffer` (and so a `Uint8Array` or a file read) may take only
  what is left, else a catchable `RangeError`; a read checks the file's
  size before reading it;
- a native call (a host call, a VFD method, one of a namespace, `print`,
  `show`, `console`, `describe`) past the limit stops the input with an
  uncatchable `Limit("memory")`;
- after an input, a session still past the limit starts over with a fresh
  context: `ScriptError::OutOfMemory`, and what earlier inputs declared is
  gone.

What crosses to another thread (a job's code, a host call's arguments and
answer, the output) is moved uncounted, so the count is what the session
thread itself holds. A single allocation between two checks (a huge
`'x'.repeat(n)`) is not stopped before it happens.

## Tests

Unit tests in `src/session.rs`, `src/memory.rs`, `src/namespace.rs`
(building, editing and writing an instance, bytes in and files out, what is
refused, `describe` at
each level) and `src/picture.rs` (what is refused, scaling, the title card)
(`cargo test -p automation_script`): globals persisting, declaring a name again in a later
input, a failed input keeping the session's declarations, prints kept in
order through a throw, the output limit, pictures shown, refused and
limited, JSON round trips, catchable host errors, an endless loop hitting
the limit with the session still usable, no ambient capabilities, captured
console lines, `describe` for an object, a class, a method, `show` and an
unknown name, the index, the VFD classes over an
in-memory file system, VFDs that cannot be forged, VFD arguments and the
`$vfd` refusal, how VFDs and bytes are shown, the memory limit (a buffer, a
read, a stopped input, a reset session), and the thread count.
