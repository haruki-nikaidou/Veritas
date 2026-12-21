<p align="center">
  <img src="typescript/dashboard/static/logo.svg" alt="Veritas logo" width="128" height="128">
</p>

# Veritas

An all-in-one homelab for families: one identity for everyone in the house,
single sign-on to the services you already run, and more built-in features.

Veritas is built on [Airi](https://github.com/suitsu31-club/Airi), an
identity provider and a template for building services on top of it. Airi's
core modules give each member of the household one account, with groups,
roles and relationship-based permissions; the homelab features are modules
of Veritas's own beside them.

> **Status:** early. The identity core from Airi 0.1 works, and so does the
> first homelab module, the torrent manager; the rest of the
> [roadmap](#roadmap) is not written yet.

## Roadmap

<!-- ANCHOR: roadmap -->
- **Identities:** one account per family member, groups and roles, and
  permissions checked by relationship (ReBAC) and role (RBAC). From Airi's
  core modules.
- **Files:** encrypted file storage on an S3-compatible bucket, such as
  RustFS.
- **Torrents:** downloads through a qBittorrent connection. Built: the
  torrent manager.
- **Media center:** a library with metadata, and age restrictions per member.
  Built: the streaming platform.
- **Accounting:** household income and expenses, including recurring
  payments such as the electricity bill and the rent.
- **External services:** single sign-on over OIDC or SAML to the self-hosted
  services that support it, such as Vaultwarden and Immich.
<!-- ANCHOR_END: roadmap -->

## Features today (from Airi)

<!-- ANCHOR: features -->
- **Directory:** members with lifecycle states, nested groups, roles and
  grants with end dates, invitations, and join requests with approval.
- **Sign-in:** passkeys, password with TOTP and recovery codes, email code and
  magic link, and upstream Google, GitHub, Discord or any OIDC provider.
- **Single sign-on:** OIDC provider, SAML 2.0, and forward-auth for Caddy,
  Traefik and nginx. Per-application access rules.
- **Operations:** service accounts, outbound webhooks, an audit log, and
  notifications by email or in-app inbox. Email is optional: with no mail
  relay configured, an operator passes links on by hand.

Settings that change at run time (applications, users, groups, policies,
mail) live in the database and the admin console. Anything that changes
behaviour, such as profile fields, claims or login steps, is code: you
write a module.
<!-- ANCHOR_END: features -->

## Quick start

<!-- ANCHOR: quick-start -->
Everything on one machine, on the throwaway services of `compose.test.yaml`
(nothing persists). Needs Docker, Rust, `protoc` and Bun. The torrent manager
is not started here: its chapter of the book has the steps.

```sh
docker compose -f compose.test.yaml up -d --wait

export SQLX_OFFLINE=true \
  DATABASE_URL=postgres://airi:airi@127.0.0.1:15432/airi \
  REDIS_URL=redis://127.0.0.1:16379 \
  IGGY_URL=iggy://iggy:iggy@127.0.0.1:18090 \
  MEILISEARCH_URL=http://127.0.0.1:17700 MEILISEARCH_API_KEY=airi-test-master-key \
  EDGE_SECRET="$(openssl rand -base64 32)"
cargo build -p app-server -p manage-tool
./target/debug/manage-tool migrate up
./target/debug/manage-tool config seed
./target/debug/manage-tool iggy provision
./target/debug/manage-tool search provision
./target/debug/manage-tool permissions sync
./target/debug/app-server &

bun install
(cd typescript/dashboard && bun --bun run dev) &

./target/debug/manage-tool admin create --username admin --display-name Admin
```

The last command creates the first administrator and prints a one-time link,
`http://localhost:5173/enrol/link/enl_…` (the default web origin is the
dashboard's dev server). Open it, enrol a passkey or a password, and you are
signed in as the administrator; the admin console is at `/admin`.
<!-- ANCHOR_END: quick-start -->

## Documentation

[`docs/`](docs/SUMMARY.md) is a book; read it here, or rendered with
[mdBook](https://rust-lang.github.io/mdBook/): `mdbook serve --open` from the
repository root.

- **Running Veritas:** [deployment](docs/deployment.md),
  [forward-auth](docs/forward-auth.md), [SAML 2.0](docs/saml.md),
  [MCP server](docs/mcp.md), [torrent manager](docs/torrent-manager.md),
  [streaming platform](docs/stream.md), [home agent](docs/home-agent.md).
- **Building on Veritas:** [working from the template](docs/template.md)
  (taking Airi's updates), [adding a module](docs/add-a-module.md).
- **Developing Veritas:** [build and test](docs/build-and-test.md),
  [continuous integration](docs/ci.md),
  [documentation](docs/documentation.md).

## License

[MIT](LICENSE)
