# Torrent manager

A web UI for one qBittorrent, behind Veritas's login: the list of torrents
with live progress, adding from a link or a file, starting, stopping and
deleting, metadata of your own (a title, a category, free attributes) with
full-text search over it, and qBittorrent's own settings.

## How it works

```mermaid
flowchart LR
    B[Browser] --> T[Torrent manager<br/>web app, its own host]
    T -- gRPC api --> A[app-server]
    G[Torrent agent] -- one gRPC stream, dialled out --> A
    G -- Web API on localhost --> Q[qBittorrent]
    A --> P[(PostgreSQL)]
    A --> M[(Meilisearch)]
```

Two programs join the [deployment](deployment.md):

| Program | Runs | Does |
|---|---|---|
| The torrent manager | beside the dashboard, on a host of its own | The web app. It shares the dashboard's login. |
| `torrent-agent` | beside qBittorrent | Polls qBittorrent every second and holds one stream to `app-server`'s gRPC `api` listener: state goes up, commands come down. Nothing connects to it, so qBittorrent needs no open port. |

What you see in the list is what the agent last reported, kept in the memory
of the `app-server` process that holds the agent's stream. Run the `grpc`
worker as one process: with several, a request reaching another one sees the
agent as offline. While the agent is away the last known list stays up, and
every action answers "agent offline".

Veritas keeps one row per torrent the agent has reported, with the metadata
members gave it, and projects those rows into a Meilisearch index for the
search box. A row is deleted when qBittorrent removes its torrent; a torrent
that is merely missing when the agent reconnects (another qBittorrent behind
the agent, say) keeps its metadata.

## Permissions

No built-in role holds these. Put them in a role of your own in the admin
console; the first administrator (root) holds everything.

| Permission | Lets a member |
|---|---|
| `torrents.base` | Open the torrent manager, see every torrent and edit torrent metadata. Every other permission here needs it too. |
| `torrents.add` | Add torrents from a link to a [known source](#known-sources), and search the [private sites](#private-sites) and download from them. |
| `torrents.add_arbitrary` | Add torrents from any link, magnet link or `.torrent` file. |
| `torrents.manage` | Start, stop, change and delete torrents, change the categories, the known sources and the accounts at private sites, and change qBittorrent's settings. |
| `torrents.agent` | Connect as the torrent agent. Give it to the agent's service account only. |

## Setting up

### Search

`app-server` needs a Meilisearch (`MEILISEARCH_URL`, and
`MEILISEARCH_API_KEY` when it has a master key). Create the index with the
other [deploy commands](deployment.md#on-every-deploy):

```sh
manage-tool search provision
```

### The agent

1. In the admin console, create a role holding `torrents.agent`, a service
   account, grant it the role, and issue it a secret (`svc_…`).
2. In qBittorrent's Web UI settings, turn on *Bypass authentication for
   clients on localhost*: the agent logs in without credentials.
3. Start the agent on qBittorrent's machine:

| Variable | Default | |
|---|---|---|
| `VERITAS_API_URL` | (required) | `app-server`'s gRPC `api` listener, e.g. `https://grpc.example.com`. `https` is verified against the system's certificate roots. |
| `TORRENT_AGENT_SECRET` | (required) | the service account's secret |
| `QBITTORRENT_URL` | `http://127.0.0.1:8080` | qBittorrent's Web UI |
| `POLL_INTERVAL_MS` | `1000` | time between two polls of qBittorrent; at least 250 |
| `LOG_FORMAT` | `text` | `text` or `json`; the filter is `RUST_LOG` (default `info`) |
| `OTEL_ENABLED` | `false` | `true` sends traces to an OpenTelemetry collector; see [Tracing](tracing.md) |
| `STORAGE_ENDPOINT`, `STORAGE_REGION`, `STORAGE_BUCKET`, `STORAGE_PATH_STYLE`, `STORAGE_ACCESS_KEY_ID`, `STORAGE_SECRET_ACCESS_KEY` | unset (region `us-east-1`, path-style `true`) | the storage bucket, for [copies](#copying-files-into-storage); without them every copy fails |

The agent reconnects by itself, waiting from one second up to thirty between
attempts. A second agent connecting with the same permission replaces the
first.

### Copying files into storage

The home agent can copy downloaded files of a torrent into a member's
storage, keeping the torrent's folders: `torrents.files` lists a torrent's
files, `torrents.copy` takes the chosen ones and the `DirectoryVFD` to copy
into, which the agent's script opens, and the agent is told when the copy
ends. `torrents.base` is enough. The torrent agent uploads the files
itself, one copy at a time, so it needs a key that may write to the bucket
`service_storage` uses. A name that cannot be stored as it is (anything but
`A-Z a-z 0-9 . _ -`) is stored cleaned, with a hash of the original name. A
copy the agent stops reporting on for ten minutes fails, and what it stored
is deleted.

Give the bucket a lifecycle rule that aborts incomplete multipart uploads:
an agent stopped mid-upload leaves parts behind. Deploy `app-server` before
the agent: an older server ends the link on a copy's messages.

### The web app

The torrent manager is served from its own host, a sibling of the
dashboard's (`torrents.example.com` beside `id.example.com`), and reads the
session cookie the dashboard sets. Two settings make that work, and neither
has a default:

- `SESSION_COOKIE_DOMAIN`, in the environment of **both** web apps: the
  parent domain (`example.com`). Without it the cookie stays on the
  dashboard's host, and the torrent manager sends every visitor to sign in
  again and again.
- `app_origins` in `@base/site_metadata`: the torrent manager's origin.
  Without it sign-in refuses to return there. `config set` replaces the
  whole setting, so read it first and send back what should stay:

  ```sh
  manage-tool config get @base/site_metadata
  manage-tool config set @base/site_metadata \
    '{…, "web_origin":"https://id.example.com","app_origins":["https://torrents.example.com"]}'
  ```

Its environment is the dashboard's: `EDGE_SECRET`, `GRPC_API_URL`,
`GRPC_EDGE_URL`, `SESSION_COOKIE_DOMAIN`, and adapter-bun's `ORIGIN`,
`HOST`, `PORT` and `ADDRESS_HEADER`
([reference](https://github.com/haruki-nikaidou/Veritas/blob/main/typescript/torrent-manager/README.md#environment)).
Run it with `BODY_SIZE_LIMIT=16777216`, or `.torrent` files over 512 KiB are
refused; the Nix package sets it.

## Known sources

The known sources are a list of host names, edited on the torrent manager's
Settings page (*Known sources*). A member holding `torrents.add` may add
a torrent from an `http` or `https` link on one of those hosts or on a
subdomain of one (`nyaa.si` also covers `sukebei.nyaa.si`); anything else,
magnet links and files included, needs `torrents.add_arbitrary`. Veritas
never fetches the link itself: qBittorrent does.

## Private sites

Veritas can sign in to a private tracker with the family's account, so that
members search it and start downloads without an account of their own. It
knows U2 (<https://u2.dmhy.org>), which also has subtitles.

Set `MAILER_SECRET_KEY` on `app-server`, then set the account on the Settings
page (*PT*), which needs `torrents.manage`: sign in to U2 in a browser and
copy the value of its cookie `nexusphp_u2`. Veritas asks U2 once whether it
takes the cookie, and stores it encrypted; nobody can read it back.

Members holding `torrents.add` or `torrents.add_arbitrary` then have:

- *PT*, to search the tracker. Before a download it shows what the account
  uploaded and downloaded and what the download does to its ratio, warns when
  that falls below 1.0, 3.0 or 5.0, and for a download that counts estimates
  the UCoin of a magic that would make it free for a day. qBittorrent then
  downloads the torrent with its default options.
- *Subtitle*, while an account at a site with subtitles is set, to search them
  and download their files.

U2 is asked at most once in 10 seconds for the whole family, so answers can
take a while; Veritas gives up after a minute. A proxy in front of the web
app must wait that long too. Casting a magic is left to U2's own page.

## qBittorrent's settings

The Settings page also has a part of qBittorrent's own preferences, asked
of qBittorrent through the agent each time the page opens: the save paths
and how torrents are added, the listening port and connection limits, the
global and alternative speed limits (and whether the alternative ones are in
use), peer discovery, encryption, the queue, share limits and trackers added
to new torrents. Saving a page changes only what that page shows. While the
agent is offline these pages say so.

qBittorrent's Web UI, its authentication and the programs it runs are never
among them: nothing in Veritas can change them.

## The list

Each member picks the columns the list shows and drags their widths; Veritas
keeps that layout per member, in `torrent.table_layout`.

## Categories and search

A torrent's category here is the torrent manager's own, separate from
qBittorrent's categories and tags, which are shown beside it and changed
with `torrents.manage`. The categories are listed on the Settings page (*Metadata*),
where a member holding `torrents.manage` creates, renames and deletes them.
Search covers the title, the torrent's name, the category's name and the
attributes.

PostgreSQL is the source of truth. When Meilisearch was unreachable during a
change, or lost its data, refill the index from the tables:

```sh
manage-tool search rebuild
```

## When it does not work

| Symptom | Cause |
|---|---|
| The torrent manager redirects to sign-in again and again | `SESSION_COOKIE_DOMAIN` is unset on one of the web apps, or is not a parent domain of both hosts. |
| Sign-in ends with an error instead of returning to the torrent manager | Its origin is not in `app_origins`. |
| "You do not have access" (403) | The member does not hold `torrents.base`. |
| "Agent not connected" | The agent is not running, its secret was revoked, its service account lost `torrents.agent`, or the request reached another `grpc` process than the agent's stream. The agent's log names the refusal. |
| "qBittorrent unreachable" | The agent runs but qBittorrent does not answer at `QBITTORRENT_URL`, or the localhost bypass is off. |
| Search finds nothing that the list shows | The index is behind: `manage-tool search rebuild`. |
| A `.torrent` upload fails at once | `BODY_SIZE_LIMIT` is unset on the torrent manager. |
| Settings says qBittorrent's settings can't be shown: "the agent does not know this command" | The agent is older than `app-server`: update `torrent-agent`. |
| "U2: the site does not see a signed-in member" | The cookie is wrong or expired: sign in to U2 again and replace it on the Settings page (*PT*). |
| Setting a site's cookie fails with an internal error | `MAILER_SECRET_KEY` is unset on `app-server`. |
