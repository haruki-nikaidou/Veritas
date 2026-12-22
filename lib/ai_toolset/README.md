# `ai_toolset`

The contract between what a module offers AI and the transports that carry
it to a model. It depends on `rebac` only, and on no module.

```text
membership/ai, connection/ai, torrent/ai   implement Toolset
mcp, ai_agent                              consume Toolsets
app-server                                 collects the first for the second
```

A module never names a transport, and a transport never names a module: a
new operation is written once, in its module, and both transports have it.

## Types

- `Toolset`: one named group of operations (`torrents`). `ops` describes
  them, `permitted` is the permission gate, `call` runs one as a caller.
- `OpSpec`: an operation's name, its description for the model, its
  `Effect` (`Read`, `Create`, `Update`, `Destroy`), and the `TypeSpec`s of
  its single argument and of its result: a Rust type's name and JSON Schema.
  `mcp` sends the schema; a script is shown it as TypeScript.
- `Toolsets`: every toolset, cheap to clone.
- `ToolError`: a failure in words for the model. `decode` and `encode`
  convert an operation's argument and result.

## Design

**One name per operation.** `mcp` serves operation `add` of toolset
`torrents` as the tool `torrents_add`; `ai_agent` gives scripts the global
`torrents` with the method `add`. A namespace is one lowercase word, so the
two parts of a tool name cannot be read two ways.

**The gate hides, the proof protects.** `permitted` answers which operations
a caller may use now, and the transports show a model only those: its
context holds nothing it would be refused, and grows with what the member
may do, not with what Veritas can do. `call` does not ask the gate. An
operation proves the caller's permission itself, as a gRPC handler does, so
a wrong gate shows too much or too little and never grants anything.

**Schemas are made once.** A toolset builds its `OpSpec`s when it is
constructed; a `Schema` is shared (`Arc`), so listing tools per request
copies no schema. The root of a schema carries no `$schema`, `title` or
`description`: the operation's own description says what it is.

**An argument is one object.** MCP requires it, and a script passes it as
the method's first argument. No argument reads as `{}`.

## Tests

`cargo test -p ai_toolset`: what a schema keeps and drops, the input and
output contracts of one type, and an absent argument.
