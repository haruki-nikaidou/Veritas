# torrent-manager

The torrent manager's SvelteKit web app: the list of torrents of one
qBittorrent, with live progress, adding, managing, metadata and search. A
sibling of [`dashboard`](../dashboard), served from a host of its own; its
server code calls `app-server` over gRPC through
[`grpc-client`](../grpc-client). [`docs/torrent-manager.md`](../../docs/torrent-manager.md)
says how to run the whole feature.

## Environment

Defined in [`src/env.ts`](src/env.ts) and read from the process environment
when the server starts:

| Variable | Default | |
|---|---|---|
| `EDGE_SECRET` | (required) | the same value as `app-server`'s `EDGE_SECRET`; used only to read the site's name and web origin |
| `GRPC_API_URL` | `http://127.0.0.1:50051` | `app-server`'s `api` listener |
| `GRPC_EDGE_URL` | `http://127.0.0.1:50052` | `app-server`'s `edge` listener |
| `SESSION_COOKIE_DOMAIN` | (unset) | the same value as the dashboard's: the parent domain both hosts are under |

adapter-bun reads the rest ([its documentation](https://svelte.dev/docs/kit/adapter-bun)):

- `ORIGIN`, the app's own origin, e.g. `https://torrents.example.com`;
  SvelteKit's CSRF check compares form posts against it.
- `ADDRESS_HEADER` (and `XFF_DEPTH`) behind a proxy, so the client address
  `app-server` receives is the browser's.
- `BODY_SIZE_LIMIT=16777216`: without it a `.torrent` file over 512 KiB is
  refused before the app sees it. The app itself takes files up to 8 MiB.

## Login

The app has no sign-in pages. It reads the session cookie the dashboard sets
(`src/lib/server/session.ts`, a deliberate small copy of the dashboard's) and
sends a signed-out visitor to the dashboard's `/sign-in?return_to=<this
page>`; sign-out ends the session, so the dashboard is signed out too. Two
settings make that work across hosts: `SESSION_COOKIE_DOMAIN` on both apps,
and this app's origin in `app_origins` of `@base/site_metadata`. On
`localhost` neither the cookie nor the browser tells ports apart, so
development needs only `app_origins`.

A member without `torrents.base` gets a 403. The other permissions
(`torrents.add`, `torrents.add_arbitrary`, `torrents.manage`) only decide
which controls show (`src/lib/server/access.ts`); every `api` call is still
the check.

## Pages

Pages are thin adapters: decode, one RPC, encode. Their data comes from
remote queries and their changes go through remote forms (commands for a
button or switch without a form), in `src/lib/*.remote.ts`.

| Route | What |
|---|---|
| `/` | the list, with its filters, toolbar, detail sheet and dialogs; `addTorrent`, `manageTorrents` and `manage`, `saveMetadata` in `src/lib/torrents.remote.ts`. Its columns (which show, in which order, how wide) are the member's own, kept by `LayoutService` (`saveLayout()` in `src/lib/layout.remote.ts`) |
| `/settings` | goes to `/settings/downloads`, or `/settings/metadata` without `torrents.manage` |
| `/settings/{downloads,connection,speed,bittorrent}` | qBittorrent's preferences, asked of qBittorrent through the agent (`src/lib/settings.remote.ts`); this and the next three need `torrents.manage` |
| `/settings/sources` | the known sources |
| `/settings/pt` | the accounts at private sites (`src/lib/sites.remote.ts`) |
| `/settings/subtitle-sites` | sites with subtitles alone; there are none yet |
| `/settings/metadata` | the categories (`src/lib/categories.remote.ts`); changing them needs `torrents.manage` |
| `/pt`, `/pt/[site]` | the private trackers, and the search of one; needs `torrents.add` or `torrents.add_arbitrary`, as the next two do |
| `/subtitles`, `/subtitles/[site]` | the same for subtitles |
| `GET /subtitles/[site]/[id]/download` | a subtitle's file |
| `POST /sign-out` | ends the session |

The list is polled, not pushed: `overview()` in `src/lib/torrents.remote.ts`
every 1.5 s while the tab is visible, `detail()` every 5 s and `peers()`
every 2 s while their views are open. The search box asks `app-server`
(`search()`), and shows the hits in the order returned.

A private site is asked at most once in 10 seconds, so `sites.remote.ts` is
slow by design: a search is asked by the browser only, never while the server
renders, a download refreshes none of the page's queries, and the server
keeps a silent connection open for 120 seconds (`vite.config.ts`).

## Developing

```sh
EDGE_SECRET=... bun --bun run dev      # http://localhost:5174
```

with the dashboard's dev server beside it, and
`"app_origins":["http://localhost:5174"]` in `@base/site_metadata`.

## Building

```sh
bun --bun run build
EDGE_SECRET=... ORIGIN=http://localhost:5174 PORT=5174 BODY_SIZE_LIMIT=16777216 bun build/index.js
```
