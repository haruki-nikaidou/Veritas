# Deployment

A deployment runs three programs against PostgreSQL (with the
[pgvector](https://github.com/pgvector/pgvector) extension installed),
Redis, Apache Iggy and Meilisearch:

| Program | Does | Reference |
|---|---|---|
| `app-server` | Runs the modules: the gRPC listeners, the public HTTP listener, the MCP listener, the event consumers and the cron jobs. One binary; `APP_MODE` picks which of them a process runs, so each scales on its own. | [settings](https://github.com/suitsu31-club/Airi/blob/main/bin/app-server/README.md#settings) |
| `manage-tool` | Prepares the database, the settings, the event topics, the search indexes and the permissions, and creates the first administrator. | [commands](https://github.com/suitsu31-club/Airi/blob/main/bin/manage-tool/README.md#commands) |
| The dashboard | The web app: sign-in, account and admin pages. | [environment](https://github.com/suitsu31-club/Airi/blob/main/typescript/dashboard/README.md#environment) |

The [torrent manager](torrent-manager.md) adds two more, a second web app
and the agent beside qBittorrent; its chapter has their setup.
[Bookkeeping](bookkeeping.md) adds a third web app, the
[home agent](home-agent.md) a fourth, and the
[streaming platform](stream.md) a fifth and an agent beside ffmpeg.

## On every deploy

Before `app-server` starts:

```sh
manage-tool migrate up
manage-tool config seed
manage-tool iggy provision
manage-tool search provision
manage-tool permissions sync
```

All five change only what is missing or outdated, so they are safe to run
on every deploy. `app-server` does none of this itself, and stops at startup
when an event topic it consumes is missing.

On the first deploy, set the web origin (`manage-tool config set
@base/site_metadata …`), then run `manage-tool admin create`: nobody can sign
in to a fresh deployment until it has made the first administrator
([the first administrator](https://github.com/suitsu31-club/Airi/blob/main/bin/manage-tool/README.md#the-first-administrator)).

Optionally, also run `manage-tool ai-agent seed-role` and `manage-tool
bookkeeping seed-role` after `permissions sync`: they create the role "Spend
control" for handing out [AI budgets](ai-agent.md#permissions) and control
over everyone's books.

## Network

| Listener | Default | Exposure |
|---|---|---|
| gRPC `api` | `0.0.0.0:50051` | Any authenticated caller: members' sessions and service accounts. Private by default; safe to publish through a reverse proxy when scripts outside need the API. |
| gRPC `edge` | `127.0.0.1:50052` | The dashboard only, which presents `EDGE_SECRET`. Never public. |
| HTTP | `0.0.0.0:8000` | Public: OIDC, SAML, forward-auth and the upstream providers' callback. Publish it on the web origin's host through a reverse proxy, so browsers send it the session cookie. |
| MCP | `0.0.0.0:8001` | Public, for MCP clients: the [MCP endpoint](mcp.md) and its OAuth metadata. Publish it through a reverse proxy at the URL `@mcp/server` names. Leave it unpublished when nobody uses MCP: without an application listed there it admits nobody. |
| Health | `0.0.0.0:8080` | Probes: `/livez`, `/readyz`. |

The dashboard is served from the web origin, the one origin `app-server`
sends browsers to and passkeys are bound to. The session cookie is that
host's too, unless `SESSION_COOKIE_DOMAIN` widens it to the sibling hosts of
other first-party apps. The dashboard shares `EDGE_SECRET` with
`app-server`.

## Nix

The flake at the repository root builds the programs from source:

| Package | Holds |
|---|---|
| `app-server` | `bin/app-server` and `bin/manage-tool` |
| `dashboard` | `bin/veritas-dashboard`, which runs the built dashboard on Bun |
| `torrent-manager` | `bin/veritas-torrent-manager`, which runs the built torrent manager on Bun |
| `bookkeeping` | `bin/veritas-bookkeeping`, which runs the built Bookkeeping on Bun |
| `home-agent` | `bin/veritas-home-agent`, which runs the built home agent on Bun |
| `stream` | `bin/veritas-stream`, which runs the built streaming platform on Bun, with `BODY_SIZE_LIMIT` 512 MiB |
| `torrent-agent` | `bin/torrent-agent`, for the machine qBittorrent runs on |
| `stream-agent` | `bin/stream-agent` with ffmpeg, for the machine that packages videos |
| `default` | every package but `torrent-agent` and `stream-agent` |

```sh
nix build github:haruki-nikaidou/Veritas#app-server
nix build github:haruki-nikaidou/Veritas#dashboard
```

All are configured through the environment their programs read (the
references above); the web apps also read `HOST` and `PORT` for their
listener ([adapter-bun](https://svelte.dev/docs/kit/adapter-bun)). The flake
holds packages only: PostgreSQL, Redis, Iggy, Meilisearch and the services'
units are the host's to set up, with `manage-tool`'s five commands run
before `app-server` starts on every deploy.

Rust comes from [rust-overlay](https://github.com/oxalica/rust-overlay) at
the version `rust-toolchain.toml` pins. After a change to `bun.lock`, update
`outputHash` in `nix/dashboard.nix`: the build prints the new one. Both web
apps install from that one set of packages.

## Container images

[`docker/`](https://github.com/suitsu31-club/Airi/tree/main/docker) builds
two images, both distroless on Debian 13's glibc and running as a non-root
user. There is none yet for the torrent manager and its agent. Build them
from the repository root:

```sh
docker build -f docker/app-server.Dockerfile -t airi-app-server .
docker build -f docker/dashboard.Dockerfile -t airi-dashboard .
```

| Image | Runs | Ports |
|---|---|---|
| `airi-app-server` | `app-server`; `manage-tool` is beside it | 50051 gRPC `api`, 50052 gRPC `edge`, 8000 HTTP, 8001 MCP, 8080 health |
| `airi-dashboard` | the SvelteKit web app on Bun | 3000 (`PORT`) |

Both are configured through the environment their programs read (the
references above). Run `manage-tool` by naming it after the image:

```sh
docker run --rm -e DATABASE_URL=... airi-app-server manage-tool migrate up
```

The `edge` listener binds to loopback by default. When the dashboard runs in
another container, set `GRPC_EDGE_LISTEN=0.0.0.0:50052` on `app-server`, keep
that port off the public network, and point the dashboard's `GRPC_EDGE_URL`
and `GRPC_API_URL` at it.
