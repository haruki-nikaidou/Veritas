# AGENTS.md

Veritas, an all-in-one homelab for families, built from the
[Airi](https://github.com/suitsu31-club/Airi) template: a Rust backend on
[wakuwaku](https://www.wakuwaku.rs/en), plus a Bun workspace for the
frontend. Every module looks the same, so code can be navigated
mechanically.

## Core idea

**Everything is a `Processor`**: state plus an async function.

```text
Processor = State + async fn(Input) -> Result<Output, Error>
```

Each business operation, query, event handler, and cron job is an input type
plus a `Processor` impl on a struct that owns its dependencies. Use wakuwaku's
layers built on this idea; do not invent parallel abstractions. The wakuwaku
docs at <https://www.wakuwaku.rs/en> cover the details.

## Workspace layout

```
bin/              # Rust binaries: wiring only, no business logic
  app-server/     # runs modules behind pluggable workers (gRPC, HTTP, consumer, cron)
  manage-tool/    # CLI: migrations, config seeding, admin tasks
  torrent-agent/  # runs beside qBittorrent; the `agent` feature of modules/torrent
  stream-agent/   # packages submitted videos with ffmpeg; the `agent` feature of modules/stream
conformance/      # the OpenID conformance suite against Airi, run by hand
docs/             # the book (mdBook): running, building on, and developing Veritas
lib/
  telemetry/      # span names, the trace carried between processes, the OpenTelemetry exporter
  ai_toolset/     # the contract for what modules offer AI: toolsets, operations, the permission gate
  app_protobuf/   # generated gRPC/protobuf types + shared conversions (Rust)
  automation_script/ # sandboxed JavaScript (boa) over host objects; the AI agent's script tool
  subtitle/       # ASS and WebVTT files as plain data; what scripts edit through `utils`
  archive/        # the files in a ZIP or 7z archive, within limits; what scripts unpack through `utils`
modules/          # business logic, one crate per feature; `base` is the template
  torrent/        # the torrent manager; cargo features `server` and `agent`
  stream/         # the streaming platform; cargo features `server` and `agent`
  ai_agent/       # shared LLM access: providers, per-member budgets and usage, streamed runs
  bookkeeping/    # the family's books: accounts, transactions, recurring payments, statistics
  mcp/            # the MCP endpoint: OAuth admission, and every module's toolsets as tools
proto/            # protobuf definitions, the single source of truth for the API
migrations/       # SQLx migrations for every module
scripts/          # checks CI runs (migrations)
typescript/       # Bun workspace: all TypeScript packages
  app-protobuf/   # generated gRPC/protobuf TypeScript code (shared)
  dashboard/      # the SvelteKit web app
  torrent-manager/ # the torrent manager's SvelteKit web app, on its own host
  stream/         # the streaming platform's SvelteKit web app, on its own host
  bookkeeping/    # Veritas Bookkeeping's SvelteKit web app, on its own host
  grpc-client/    # the web server's gRPC connection to app-server
  ui-shadcn/      # the shadcn-svelte components of home-agent and stream
  ui-carbon/      # the Carbon theme of dashboard, bookkeeping and torrent-manager
  e2e/            # browser tests (Playwright) against a real stack
```

- Binary crates live under `bin/`, never at the repository root.
- Inside a module: `rpc`, `ai` → `services` → `entities`/`events`/`config`.
- Across modules, a layer uses only the **same layer** of another module
  (`services` ↔ `services`, `entities/db` ↔ `entities/db`, cross-module
  foreign keys allowed). Calls between two modules go one way only: if module
  A calls a `Processor` of module B, nothing in B calls back into A, including
  through a trait or generic parameter that `app-server` injects. `hooks` may
  consume any module's `events`; events are the only asynchronous channel
  between modules. `base` is usable from every layer and depends on no
  feature module.
- Keep the crate-level `clippy::unwrap_used`, `expect_used`, and `panic`
  denies. No panics on the request path.
- Permission checks (`lib/rebac`): a guarded service operation takes
  `Proven<Action<O>, Can<P, O, R>>`; the `rpc` handler reads the `Caller`
  (`base::rpc::caller`), proves the rule, then calls the service. Only the
  authentication path mints a `Caller`: `clippy.toml` disallows
  `rebac::Caller::new` elsewhere (tests mark it `#[allow]`).
- gRPC services have two classes, each on its own listener: `api`
  (`proto/<module>/api/`, `rpc::api`) for any authenticated caller, guarded
  by the permission proof, and `edge` (`proto/<module>/edge/`, `rpc::edge`)
  for the web server only, which presents `EDGE_SECRET`
  (`base::rpc::edge`). Never mount an `edge` service on the api listener.
- AI is a transport like gRPC. What a module offers AI lives in its `ai`
  directory as `ai_toolset::Toolbox`es: one `Operation` per tool, an
  adapter like an `rpc` handler that declares its rule and runs with the
  `Proven` of it, calling the service. `Toolset` is sealed: its one
  implementation proves an operation's rule, then asks the transport's
  `Approver`, then runs it, and derives the permission gate
  (`Toolset::permitted`) from the same rules. `app-server` turns every
  toolbox into a toolset (`ai_toolset::toolset`) and collects them into one
  `Toolsets`; `mcp` serves each operation as the tool
  `<toolset>_<operation>` and `ai_agent` gives agents' scripts each toolset
  as a global, both showing a caller only what its gate lets through. Never
  write a tool in `mcp` or `ai_agent`, and never make either depend on a
  feature module; `ai_agent`'s own `ai` directory holds only `bugs`, over the
  bug reports it keeps itself. `ai_agent` calls the toolsets, so a module
  with a toolset never calls `ai_agent`: an AI application is a module of
  its own.
- Never hand-edit generated code. After changing `proto/`, register new files
  in `app_protobuf`'s `build.rs` and run `bun run generate:proto`.

Check the `write-wakuwaku-module` skill when you write or change code in a
module, the `write-and-test-sql` skill when you need to do something with
SQL (queries, migrations, or their tests), and the `add-postgre-entity` skill
when you add or change a table and its entity.

## Modules

- The core modules are changed upstream only: `base` and `mailer` (common),
  `notification`, `membership`, `auth` and `connection` (Airi). Code of your
  own goes in new modules beside them, as `modules/torrent` does;
  [`docs/add-a-module.md`](docs/add-a-module.md) has the steps, and
  [`docs/template.md`](docs/template.md) the upstream merge.
- Dependencies, each arrow reading "depends on":

  ```text
  connection   → auth → membership → base
  connection   → membership
  notification → connection, auth, membership, mailer
  mailer       → base
  ```

  A module of your own may use any core module's `services` and `events`,
  and sends its notices through `notification`'s `Deliver<K>`. Nothing a
  module depends on depends back on it.
- Extension seams, which a module of your own uses instead of editing a core
  module:
  - lifecycle events (`membership::events`, also `auth::events` and
    `connection::events`), consumed in `hooks`;
  - the permission proof: permissions of your own in `permissions.rs`,
    proven in the handler with `base::rpc::guard`;
  - notification kinds of your own, on the existing channels;
  - tables of your own keyed by member ID, with a foreign key to
    `membership.member`;
  - dashboard pages in the route groups `(account)`, `(admin)` and
    `(sign-in)`;
  - an AI toolset of your own in the module's `ai` directory, added to
    `app-server`'s `Toolsets`.
- Migrations: one `migrations/` directory, four-digit versions. Upstream
  uses `0001`–`4999`, your own modules `5001`–`8999`, the example `9001`
  onwards. Up is lossless, down may be lossy; a merged migration is never
  edited.

## Checks

The build and test flow is in the book: the checks to run before pushing
and their environment in [`docs/build-and-test.md`](docs/build-and-test.md),
what CI runs in [`docs/ci.md`](docs/ci.md), and what goes in the book in
[`docs/documentation.md`](docs/documentation.md).

## Test guideline

- Prefer unit tests over integration tests.
- Test small units. Prove large parts correct by construction with traits
  and/or `wakuwaku::proof` (`Proven<T, P>`), then test the unit that grants the
  proof, not every caller that relies on it.
- Don't test code whose correctness is evident from its semantics: plain
  delegation, wiring, field mapping, derived impls.
- Don't test simple SQL (defined in the `write-and-test-sql` skill).

## Frontend / TypeScript

- All TypeScript lives under `typescript/` as one Bun workspace. Use Bun for
  everything (install, scripts, running), never npm or pnpm, and never create
  standalone projects.
- `typescript/app-protobuf` holds only the code generated from `proto/` into
  `src/generated/` (rewritten on every run). Packages depend on it with
  `"app-protobuf": "workspace:*"` and import by subpath mirroring the proto
  tree (`import { GreeterDefinition } from "app-protobuf/sample/hello";`);
  they never run protoc themselves.
- Shared TypeScript (clients, helpers) goes in its own workspace package, so
  each concern has one home.
- Each web app builds its UI on one of two component libraries, chosen by
  how the app should feel:
  - [Carbon Design System](https://svelte.carbondesignsystem.com/) for apps
    that feel like work: `dashboard` (accounts and sign-in), `bookkeeping`
    and `torrent-manager`. Such an app imports components from
    `carbon-components-svelte` and icons from `carbon-icons-svelte`. When
    Carbon has no fitting icon, it uses `@lucide/svelte`, and failing that
    `@iconify/svelte` with offline icon data. Its theme comes from the
    workspace package `ui-carbon`: Indigo, with Gray 10 for light mode and
    Gray 100 for dark mode. Pages are laid out with Carbon's layout
    components and Carbon tokens, without Tailwind;
  - a component library based on
    [shadcn-svelte](https://shadcn-svelte.com/), the workspace package
    `ui-shadcn`, for apps that feel relaxed and playful: `home-agent` and
    `stream`. Such an app imports its components from `ui-shadcn` and
    keeps no `components.json` or `components/ui` of its own.

  A new app picks one by the same measure.
