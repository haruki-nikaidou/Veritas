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
let out = session.eval("print('count', (await torrents.list()).torrents.length)".into()).await?;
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
  `add(input: AddArgs): Promise<Added>`, without what a method does or what
  the types are.
- A script reads those when it needs them: `describe(name, depth = 1)`
  answers TypeScript declarations as text (below), for an object
  (`"torrents"`), a class (`"FileVFD"`), one method of either
  (`"torrents.add"`), or a namespace, what is in it and one member of a
  class in it (`"utils"`, `"utils.AssSubtitle"`,
  `"utils.AssSubtitle.events"`). A name nothing has is a catchable JS
  `Error`. It is no host call, so it does not count against
  `host_calls_per_eval`.
- A method of a host object answers a Promise, and an input is the body of
  an async function: `await torrents.list()` for one call after the other,
  `await Promise.all([...])` for several at once (below). A `HostError` or
  a host-call timeout rejects the Promise with a JS `Error` of its message,
  which says where the call was made.
- `print(name, value)` keeps `value` as an output and returns `undefined`,
  so an input that ends with a `print` does not echo the value again.
  Outputs are an ordered list: a loop or a repeated name keeps every value.
- `console.log`/`info`/`warn`/`error` lines are returned in `logs`.
- `await show(name, file)` keeps a picture (below).
- The value of the last expression is echoed as `result`, as JSON
  (`undefined` is `null`), awaited when it is a Promise; `return value`
  ends the input with that value. When an input throws or hits a limit,
  `result` is the error, and the outputs and console lines from before it
  are kept.

## Declarations

`describe("tasks.cancel")` answers what a `.d.ts` file would say
(`src/declare.rs`):

```ts
declare const tasks: {
  /** Cancel task `id`: a queued one at once, a running one within seconds. */
  cancel(input: IdArgs): Promise<Cancelled>;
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
| A Promise | refused: "await it first" | refused: "await it first" |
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
`Uint8Array`; `readText()` decodes UTF-8 on the host. A method that reaches
the file system is a host call and answers a Promise: `read`, `readText`,
`write`, `stat`, `copyTo`, `remove`, `list`, `dir` and the grants. A
directory's `remove` deletes everything under it. `path`, `canSend` and
`file(name)` look nothing up and answer at once. A constructor cannot
answer a Promise, so its check (`create`) is a host call made while the
script waits.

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

`await show(name, file, { title_card })` keeps the picture in a `FileVFD`
for who reads the result, in `out.pictures`, in the order the pictures were
read. It exists when `Globals.pictures` says the reader sees pictures and
there is a `FileSystem`. `src/picture.rs` decodes every file (JPEG, PNG,
GIF, WebP, by content), so a broken one is a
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
removed, so an input is not run as a script. It is the body of an async
function (`src/input.rs`), called by a direct `eval` in the scope of the
previous input, which gives it a scope of its own nested in the earlier
ones. A function declaration put after the input, after a line break, is
hoisted before the input runs and closes over the input's scope; the body's
first statement hands it over as the scope of the next input, so it is
handed over even when the input throws. An input that fails to parse
declares nothing and leaves the scope as it was.

A function body has no value, where `eval` has that of its last statement.
So the input is parsed first, and `return` is put before its last
expression, also where that ends a last `try`, `if` or block. Syntax errors
come from that parse, with the input's positions. The two things put into
an input move what follows them on their line; the positions in a thrown
error are moved back, and the frames that run an input are cut from it.

## Calls and the event loop

The session's thread is the script's event loop (`src/calls.rs`,
`src/jobs.rs`). A call that answers a Promise starts on the Tokio runtime
at once and the script goes on. Where the script has nothing left to run,
the thread waits for a call to end, settles its Promise, runs what waited
for it, and so on. An input has ended when its body has settled and none of
its calls is in flight: a call the script did not await still ends before
the next input runs.

- At most `parallel_host_calls` are in flight. One more waits in the call
  itself, settling the others as they end, until one has.
- A failure rejects the call's Promise. A rejected Promise that nothing
  handles when the input ends fails the input, so a call that was not
  awaited cannot fail unseen.
- A Promise where a value is needed (printed, in the result, in a host
  call's argument) is refused with "await it first".
- An input whose body never settles, with no call in flight, is
  `ScriptError::Stalled`. boa drops an error a script cannot catch when it
  is raised after an `await`, so the loop and recursion limits end the same
  way there; the memory and time limits are told apart by what stopped the
  input.
- Past `eval_timeout` the session stops the input itself: no call is
  started, none is waited for, those in flight are aborted, and queued
  Promise reactions are dropped. It answers `Limit("time")` and keeps what
  earlier inputs declared.

## Design

boa's `Context` is `!Send`, so each session owns one OS thread
(`automation-script`) holding the context for its life; `eval` sends jobs to
it. Globals therefore persist between evaluations, and dropping the session
ends the thread. Native functions capture only indices and read the
session's state from a thread-local: no traced captures. The only `unsafe`
is `Allocator`, which passes every call on to the system allocator. A
constructor's host call blocks that thread on the given Tokio runtime; every
other one runs there as a task.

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
| `parallel_host_calls` | 16 | one more call waits until one in flight has ended |
| `host_call_timeout` | 15 s | a catchable `Error("the call timed out")` |
| `eval_timeout` | 60 s | `Limit("time")` where the input calls the host or waits; else `SessionError::Timeout` 5 s later: drop the session |
| `max_code_bytes` | 32 KiB | `Limit("code size")` |
| `max_result_bytes` | 64 KiB | outputs and result together; a `print` past it is a catchable `Error`, a result past it `Limit("result size")` |
| `max_log_bytes` | 16 KiB | further lines dropped |
| `max_memory_bytes` | 512 MiB | see below |
| `max_pictures` | 32 | a catchable `Error`; counted over the session, as a reader is sent every picture again with each later answer |

boa has no time budget, so a script stuck in a host-free loop is stopped by
the iteration limit, not by its time; one that computes past its time
without calling the host is answered `Timeout`, and its thread may still be
busy, which is why the caller discards the session.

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
thread itself holds: a call is given copies made without counting, and its
answer is freed without counting once the script's value is made of it. A
single allocation between two checks (a huge `'x'.repeat(n)`) is not
stopped before it happens, and reads made together are each allowed what
is left when they start: what does not fit when they end is refused then.

## Tests

Unit tests in `src/session/tests.rs`, `src/input.rs` (where `return` is put
for each kind of expression, positions), `src/memory.rs`,
`src/namespace.rs` (building, editing and writing an instance, bytes in and
files out, what is refused, `describe` at each level) and `src/picture.rs`
(what is refused, scaling, the title card)
(`cargo test -p automation_script`): globals persisting, declaring a name
again in a later input, a failed input keeping the session's declarations,
an input's value, prints kept in order through a throw, the output limit,
pictures shown, refused and limited, JSON round trips, catchable host
errors, calls in flight together and no more than the limit, a call that
was not awaited, a Promise where a value is needed, where an error says it
is, an input that never ends, one stopped for its time, an endless loop
hitting the limit with the session still usable, no ambient capabilities,
captured console lines, `describe` for an object, a class, a method, `show`
and an unknown name, the index, the VFD classes over an in-memory file
system, VFDs that cannot be forged, VFD arguments and the `$vfd` refusal,
how VFDs and bytes are shown, the memory limit (a buffer, a read, a stopped
input, a reset session, what calls carry), and the thread count.
