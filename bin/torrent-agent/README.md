# `torrent-agent`

The program that runs beside qBittorrent for the
[torrent manager](../../docs/torrent-manager.md). It polls qBittorrent's Web
API on localhost and holds one gRPC stream to `app-server`'s `api` listener:
state goes up, commands come down. It dials out; nothing connects to it.

## Settings

Every setting is a flag or an environment variable (`torrent-agent --help`).

| Variable | Default | Meaning |
| --- | --- | --- |
| `VERITAS_API_URL` | required | `app-server`'s gRPC `api` listener, e.g. `https://grpc.example.com`. An `https` URL is verified against the system's certificate roots. |
| `TORRENT_AGENT_SECRET` | required | A secret (`svc_…`) of a service account holding `torrents.agent`. |
| `QBITTORRENT_URL` | `http://127.0.0.1:8080` | qBittorrent's Web UI. It must bypass authentication for clients on localhost. |
| `POLL_INTERVAL_MS` | `1000` | Time between two polls of qBittorrent. Values under 250 are raised to 250. |
| `LOG_FORMAT` | `text` | `text` or `json`; the filter is `RUST_LOG` (default `info`). |

It runs until SIGTERM or Ctrl-C, reconnecting by itself after a wait of one
second doubling to thirty. While qBittorrent does not answer it stays linked
and reports qBittorrent as unreachable.

## What does *not* belong here

The agent itself. The binary is wiring only: settings, logging, the shutdown
signal. The link and the qBittorrent client are the `agent` feature of
[`modules/torrent`](../../modules/torrent).
