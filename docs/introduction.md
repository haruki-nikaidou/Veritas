# Introduction

Veritas is an all-in-one homelab for families: one identity for everyone in
the house, single sign-on to the services you already run, and more built-in
features. [Running Veritas](quick-start.md) covers setting it up.

Veritas is built on [Airi](https://github.com/suitsu31-club/Airi), an
identity provider and a template for building services on top of it. Airi's
core modules provide the identity: the member directory, sign-in,
permissions and single sign-on. Veritas's own features are modules beside
them, and Airi's updates come in by merging upstream;
[Building on Veritas](template.md) covers both. The chapters on the core
call it Airi.

## Roadmap

{{#include ../README.md:roadmap}}

## Features today

{{#include ../README.md:features}}

## Modules

Veritas's behaviour lives in modules, one crate each under `modules/`. A
module's README is its reference: what it owns, its events, permissions and
settings. All but `mcp`, `torrent` and `stream` are Airi's core modules.

| Module | Owns |
|---|---|
| [`base`](https://github.com/haruki-nikaidou/Veritas/blob/main/modules/base/README.md) | Errors, configuration, the caller and permission-proof contract |
| [`mailer`](https://github.com/haruki-nikaidou/Veritas/blob/main/modules/mailer/README.md) | Sending rendered email through a relay |
| [`notification`](https://github.com/haruki-nikaidou/Veritas/blob/main/modules/notification/README.md) | Messages to a person: channels, templates, preferences, inbox |
| [`membership`](https://github.com/haruki-nikaidou/Veritas/blob/main/modules/membership/README.md) | Directory, groups, roles and grants, access rules, invitations |
| [`auth`](https://github.com/haruki-nikaidou/Veritas/blob/main/modules/auth/README.md) | Credentials, sessions, the login flow, upstream login, service accounts |
| [`connection`](https://github.com/haruki-nikaidou/Veritas/blob/main/modules/connection/README.md) | Application registry, OIDC, SAML, forward-auth, webhooks |
| [`mcp`](https://github.com/haruki-nikaidou/Veritas/blob/main/modules/mcp/README.md) | The Model Context Protocol server: tools for AI assistants, behind OAuth |
| [`torrent`](https://github.com/haruki-nikaidou/Veritas/blob/main/modules/torrent/README.md) | The torrent manager: one qBittorrent through its agent, metadata and search |
| `stream` | The streaming platform: titles with metadata from AniDB and TMDB, episodes, submitted videos packaged by its agent, playback and watch history |

## Stack

Rust on [wakuwaku](https://www.wakuwaku.rs/en), with PostgreSQL, Redis,
Apache Iggy and Meilisearch, and SvelteKit web front ends that call the
backend over gRPC. Three programs make a deployment
([Deployment](deployment.md)): `app-server`, which runs the modules,
`manage-tool`, which prepares what `app-server` needs, and the dashboard,
the web app members and administrators use. The
[torrent manager](torrent-manager.md) adds a web app of its own and an agent
beside qBittorrent, and the [streaming platform](stream.md) one and an agent
beside ffmpeg.
