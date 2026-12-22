# `torrent-agent`

The program that runs beside qBittorrent for the
[torrent manager](../../docs/torrent-manager.md). It polls qBittorrent's Web
API on localhost and holds one gRPC stream to `app-server`'s `api` listener:
state goes up, commands come down. It dials out; nothing connects to it.
Given a key to the storage bucket, it also uploads the files of a torrent a
member copies into their storage.

## Settings

Every setting is a flag or an environment variable (`torrent-agent --help`).

| Variable | Default | Meaning |
| --- | --- | --- |
| `VERITAS_API_URL` | required | `app-server`'s gRPC `api` listener, e.g. `https://grpc.example.com`. An `https` URL is verified against the system's certificate roots. |
| `TORRENT_AGENT_SECRET` | required | A secret (`svc_…`) of a service account holding `torrents.agent`. |
| `QBITTORRENT_URL` | `http://127.0.0.1:8080` | qBittorrent's Web UI. It must bypass authentication for clients on localhost. |
| `POLL_INTERVAL_MS` | `1000` | Time between two polls of qBittorrent. Values under 250 are raised to 250. |
| `LOG_FORMAT` | `text` | `text` or `json`; the filter is `RUST_LOG` (default `info`). |
| `OTEL_ENABLED` | `false` | `true` sends traces to an OpenTelemetry collector; see [Tracing](../../docs/tracing.md). |
| `STORAGE_ENDPOINT` | unset | The storage bucket's S3 endpoint, `http://` or `https://`. Without the endpoint, bucket and both keys, every copy fails and the rest works as before. |
| `STORAGE_REGION` | `us-east-1` | The bucket's region. |
| `STORAGE_BUCKET` | unset | The bucket `service_storage` uses. |
| `STORAGE_PATH_STYLE` | `true` | Path-style addressing: on for MinIO, RustFS and most self-hosted servers, off for Amazon S3. |
| `STORAGE_ACCESS_KEY_ID` | unset | A key that may write to the bucket. |
| `STORAGE_SECRET_ACCESS_KEY` | unset | Its secret. |

It runs until SIGTERM or Ctrl-C, reconnecting by itself after a wait of one
second doubling to thirty. While qBittorrent does not answer it stays linked
and reports qBittorrent as unreachable.

## What does *not* belong here

The agent itself. The binary is wiring only: settings, logging, the shutdown
signal. The link and the qBittorrent client are the `agent` feature of
[`modules/torrent`](../../modules/torrent).
