# `torrent`

The torrent manager: a web UI's backend for one qBittorrent. The chapter
[`docs/torrent-manager.md`](../../docs/torrent-manager.md) says how to run
it; this is the crate's reference.

One crate, two halves, chosen by cargo feature:

| Feature | Used by | Holds |
|---|---|---|
| `server` | `app-server`, `manage-tool` | tables, search index, services, gRPC handlers, the AI toolset |
| `agent` | `bin/torrent-agent` | the qBittorrent client and the uplink |
| (none) | both | `model`: the domain types of the link, and their protobuf conversions |

The agent build pulls in neither the database nor another module
(`cargo tree -p torrent-agent -i base` finds nothing). `server` depends on
`base`, `membership` and `ai_toolset`; nothing depends on this crate but the
binaries.

## The link

`torrent-agent` dials `app.torrent.api.AgentService/Link` on the api
listener as a service account holding `torrents.agent`, and holds that one
bidirectional stream (`proto/torrent/api/agent.proto`):

- up: `hello`, then a `state` every poll, changed or not, and a `result`
  for every command;
- down: `command`s, each with an ID its result repeats: add a torrent,
  change torrents or qBittorrent, or ask for a torrent's detail or peers or
  for qBittorrent's preferences (`get_preferences`, answered with
  `preferences`; `set_preferences` changes those that are set).

The first update of a link is `full` (every torrent); later ones carry the
complete record of each torrent that changed. The server ends a link that
sends nothing for 30 s, a newer link replaces an older one, and a command
unanswered for 30 s fails as `DEADLINE_EXCEEDED`.

`AgentHub` (`services/hub.rs`) is the server end: the link, the pending
commands and the live state, in the memory of the process holding the
stream. That is why the `grpc` worker runs as one process: another one would
see no agent. Nothing is lost by a restart but the list until the agent
reconnects.

## What is stored

| Where | What |
|---|---|
| `torrent.torrent` | one row per torrent ever reported: its name, and the metadata members gave it (title, category, attributes) |
| `torrent.category` | the categories members file torrents under; not qBittorrent's |
| `torrent.table_layout` | each member's layout of the torrent list: the columns shown, in order, and their widths; none until the member saves one |
| `torrent.site_account` | what signs in at each private site, encrypted with `MAILER_SECRET_KEY` and bound to the site; at most one per site |
| Meilisearch `torrent_torrents` | a projection of the first two, for `SearchTorrents` |
| `@torrent/sources` | the known-source hosts |

PostgreSQL is the source of truth. Each write reindexes the rows it changed
without waiting for Meilisearch, and a failure there is logged, never
returned: `manage-tool search rebuild` repairs the index. A row is deleted
only when qBittorrent reports the torrent removed; one merely absent from a
full update keeps its metadata.

## Services and rules

Every member-facing rule includes `torrents.base`.

| Service | Operations | Rule |
|---|---|---|
| `TorrentService` | `ListTorrents`, `FindTorrents`, `GetDetail`, `GetPeers` | `torrents.base` |
| | `AddKnown` (a URL on a known source) | + `torrents.add` or `torrents.add_arbitrary` |
| | `AddArbitrary` (any URL, magnet or file) | + `torrents.add_arbitrary` |
| | `Manage` | + `torrents.manage` |
| `CatalogService` | `UpdateMetadata`, `SearchTorrents` | `torrents.base` |
| `CategoryService` | `ListCategories` | `torrents.base` |
| | `CreateCategory`, `RenameCategory`, `DeleteCategory` | + `torrents.manage` |
| `SourceService` | `GetSources` | `torrents.base` |
| | `SetSources` | + `torrents.manage` |
| `SiteAccountService` | `ListSites` | `torrents.base` |
| | `SetSiteAccount`, `RemoveSiteAccount` | + `torrents.manage` |
| `SiteTrackerService` | `SearchSiteTorrents`, `PreviewSiteDownload`, `DownloadSiteTorrent` | + `torrents.add` or `torrents.add_arbitrary` |
| `SiteSubtitleService` | `SearchSiteSubtitles`, `DownloadSiteSubtitle` | + `torrents.add` or `torrents.add_arbitrary` |
| `QbittorrentService` | `GetPreferences`, `SetPreferences` (qBittorrent's own) | + `torrents.manage` |
| `LayoutService` | `GetLayout`, `SetLayout` (the caller's own; a service account has none) | `torrents.base` |
| `AgentLinkService` | `Attach` | `torrents.agent` |

No built-in role holds any of the five permissions. `SourceService`'s
`Classify` turns a URL into a `KnownUrl` or leaves it arbitrary; the handler
proves the rule that fits, and `AddKnown` only takes a `KnownUrl`. Veritas
never fetches the URL: qBittorrent does. A change of preferences is a
`CheckedPreferences` and a layout a `TableLayout`: only their `parse`, which
refuses values out of the bounds the proto documents, makes one.

Errors are the module's own (`error.rs`): agent offline (`UNAVAILABLE`),
agent timeout (`DEADLINE_EXCEEDED`), qBittorrent's refusal with its own
words (`FAILED_PRECONDITION`), a taken category name (`ALREADY_EXISTS`), and
`base::Error` for the rest. A private site that cannot be used is
`FAILED_PRECONDITION` with a message for the member.

## Private sites

`services/site/` is the family's access to private sites. A site implements
`PrivateBittorrentSite`, `SubtitleDownloadSite` or both, and is one variant
of `SiteKind`, `Site` and the enums of what a site returns; U2 is the client
[`u2_client`](../../lib/u2_client). To add one, add the variants (and the key
to the table's `CHECK`): the compiler lists each `match` to extend.

The sessions are in the memory of the `grpc` worker, one per site, because
a site's requests must wait in one queue. Replacing a cookie keeps the queue.
That is also why no AI operation reaches a site: the MCP worker may be
another process, with a queue of its own. `DownloadSiteTorrent` hands the
site's `SiteSource` to `AddFromSite`; only a site makes one, so no caller can
pass off a URL of its own as a site's.

## AI

`ai/` holds the toolset `torrents` ([`ai_toolset`](../../lib/ai_toolset)),
which `app-server` hands to the MCP endpoint and to agents' scripts. Each
operation proves the rule of the service operation it calls; the permission
gate lists an operation for a caller who satisfies that rule now.

| Operation | Calls | Listed for |
|---|---|---|
| `list` | `ListTorrents`, `ListCategories` | `torrents.base` |
| `search` | `FindTorrents` (`SearchTorrents`, joined to the live torrents), `ListCategories` | `torrents.base` |
| `add` | `Classify`, then `AddKnown` or `AddArbitrary` | + `torrents.add` or `torrents.add_arbitrary` |
| `start`, `stop`, `remove` | `Manage` | + `torrents.manage` |

`add` takes a URL or a magnet link, never a file. Whether a URL is on a
known source is known only once it is given, so a caller holding only
`torrents.add` is listed `add` and refused an arbitrary URL.

`search` is how a model finds a torrent it has no info-hash for: Meilisearch
matches typos and the beginning of a word, best match first. `list` and
`search` return the same fields, the category by name; qBittorrent's own
category is `qb_category`.

## The agent

`agent::run` connects, serves the link, and reconnects after a backoff of
1 s doubling to 30 s. Each poll asks qBittorrent's `sync/maindata` for what
changed, merges it into the agent's copy (`agent/merge.rs`) and sends the
complete records of the changed torrents; when qBittorrent does not answer,
the update says so and the next good poll is a full one. Commands run one at
a time, in order, through [qbit-rs](https://crates.io/crates/qbit-rs),
except speed limits and preferences, which the agent posts itself.
Preferences (`agent/preferences.rs`) are read leniently, a value of another
type being left unset, and only the keys `QbPreferences` names are ever read
or written: qBittorrent's Web UI, its credentials and external programs stay
out of reach. qBittorrent must let clients on localhost in without
authentication.

## Tests

| File | Needs | Checks |
|---|---|---|
| unit tests | nothing | info-hashes, known hosts, metadata bounds, preference and layout bounds, the preference keys, the hub, the sync merge, the ratio forecast, what a U2 promotion counts |
| `tests/catalog.rs` | PostgreSQL | the upsert and the two document queries |
| `tests/search.rs` | PostgreSQL, Meilisearch | a title is found once reindexed, and gone with its row |
| `tests/link.rs` | PostgreSQL, Redis, Meilisearch | the agent against the server over a real stream, with a fake qBittorrent |
