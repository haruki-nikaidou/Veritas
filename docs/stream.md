# Streaming platform

The family's videos, watched in the browser behind Veritas's login: a
library of titles and their episodes, a player with a choice of audio
tracks, subtitles and chapters, and uploads from the browser or from the
[home agent](home-agent.md).

Each episode has one video: one file, Matroska or MP4, with exactly one AV1
video stream, one to eight audio streams in FLAC, AAC or Opus, and key
frames at most 10 seconds apart. Veritas never re-encodes it: the file is
split into byte-range fMP4 HLS, one file per track, by copying the streams.
Encode to that shape first (the home agent's `encode-bluray` skill does it
for a Blu-ray disc).

## How it works

```mermaid
flowchart LR
    B[Browser] --> W[Stream web app<br/>its own host]
    W -- gRPC api --> A[app-server]
    B -- signed URLs --> S[(Platform bucket)]
    A --> S
    G[stream-agent<br/>beside ffmpeg] -- gRPC api, dialled out --> A
    G --> S
    A --> P[(PostgreSQL)]
```

| Part | Runs | Does |
|---|---|---|
| `app-server` | as usual | Keeps the library and the submissions, receives each submitted file into the platform bucket, and hands the browser playlists whose media links are signed bucket URLs, valid for 12 hours. |
| The platform bucket | an S3-compatible store of its own | Holds incoming files, the packaged tracks and the subtitles. Browsers read the tracks from it directly. |
| `stream-agent` | beside ffmpeg and ffprobe | Asks `app-server` for queued submissions, one at a time, checks each with ffprobe and splits it with ffmpeg, and stores the result in the platform bucket. Nothing connects to it. |
| The web app | beside the dashboard, on a host of its own | The library, the player, uploads, the queue and the settings. It shares the dashboard's login. |

A submission goes *receiving* (the file is copied into the bucket),
*queued*, *packaging* (the agent works on it), then *ready*, *refused* (the
file is not of the accepted shape) or *failed*. A refused or failed file is
deleted from the platform bucket, and the episode takes another one. A
submission the agent stops reporting on is queued again, and fails after
three attempts; a receive that stops for ten minutes fails.

## Permissions

No built-in role holds these. Put them in a role of your own in the admin
console; the first administrator (root) holds everything.

| Permission | Lets a member |
|---|---|
| `stream.base` | Open the streaming platform and watch what is in its library. |
| `stream.manage` | Submit and upload videos, edit and delete titles, episodes and subtitles, see the queue, and set the platform's bucket. Needs `stream.base` too. |
| `stream.agent` | Claim and package submitted videos. Give it to the agent's service account only. |

## Setting up

### The platform bucket

Make a bucket of its own for the platform, then save its endpoint, region,
name, path style and key on the web app's Settings page; saving checks that
the key can write and read it back. Until it is set, every upload and
submission is refused.

Browsers fetch the tracks from the bucket, so it must be reachable from
them and allow the web app's origin with CORS for `GET` requests carrying
the `Range` header. Give it a lifecycle rule that aborts incomplete
multipart uploads.

### The agent

1. In the admin console, create a role holding `stream.agent`, a service
   account, grant it the role, and issue it a secret (`svc_…`).
2. Start the agent on a machine with ffmpeg and ffprobe on its `PATH` (the
   Nix package brings them):

| Variable | Default | |
|---|---|---|
| `VERITAS_API_URL` | (required) | `app-server`'s gRPC `api` listener, e.g. `https://grpc.example.com` |
| `STREAM_AGENT_SECRET` | (required) | the service account's secret |
| `STORAGE_ENDPOINT`, `STORAGE_REGION`, `STORAGE_BUCKET`, `STORAGE_PATH_STYLE`, `STORAGE_ACCESS_KEY_ID`, `STORAGE_SECRET_ACCESS_KEY` | (required; region `us-east-1`, path-style `true`) | the **platform** bucket, with a key that may read and write it |
| `WORK_DIR` | the system's temporary directory | where a submission's files are kept while it is packaged; needs room for a file and its tracks |
| `POLL_INTERVAL_MS` | `2000` | time between two asks while nothing is queued; at least 250 |
| `LOG_FORMAT` | `text` | `text` or `json`; the filter is `RUST_LOG` (default `info`) |
| `OTEL_ENABLED` | `false` | `true` sends traces to an OpenTelemetry collector; see [Tracing](tracing.md) |

The queue page says when the agent has not been heard from for 30 seconds;
submissions wait in *queued* until it is back.

### The web app

It is served from its own host, a sibling of the dashboard's, as the
[torrent manager](torrent-manager.md#the-web-app) is: set
`SESSION_COOKIE_DOMAIN` on both web apps, and add its origin to
`app_origins` in `@base/site_metadata`. Its environment is the torrent
manager's. Run it with `BODY_SIZE_LIMIT=536870912`, or uploads over 512 KiB
are refused; the Nix package sets it.

## Using it

- **Library:** a member holding `stream.manage` creates titles (names are
  unique, ignoring case) and their episodes, numbered 0 to 9999. A title or
  episode is deleted with its videos and subtitles, unless a video of it is
  being processed.
- **Uploading:** on an episode's page, choose a file of up to 512 MiB. A
  larger file goes through the home agent instead. To replace a ready video,
  remove it first.
- **Queue:** every submission with its state, progress and, when it ended
  badly, the reason. Refused and failed rows can be dismissed.
- **Subtitles:** add `.vtt` (WebVTT) or `.ass` files to an episode, with a
  language tag (`ja`, `en-US`) and a label, up to 2 MiB each. An `.ass` file
  is converted to WebVTT: its dialogue only, without styling or drawings.
- **Watching:** the player lists the subtitles and the file's chapters, and
  with several audio tracks an audio menu. Tracks of the same codec switch
  in place; switching to a track of another codec reloads the video and
  resumes at the same time.

A file is refused when:

| Reason | |
|---|---|
| neither Matroska nor MP4 | the container is something else |
| ffprobe cannot read it | the file is damaged, or not what its header says |
| no video, or several video streams | one is accepted (a cover picture does not count) |
| the video is not AV1 | |
| no audio, or more than 8 audio streams | |
| an audio stream is not FLAC, AAC or Opus | |
| key frames over 10 s apart | |
| the streams cannot be split into HLS by copying | |

## From the home agent

The home agent's `stream` object (and the MCP tools `stream_*`, except
`stream_submit`) list titles and episodes, create them, and submit a file
from the member's storage: `stream.submit` takes an episode and the
`FileVFD` of the file, which the agent's script opens. It returns at once
with a submission ID; `app-server` copies the file into the platform
bucket, and the agent is told when the submission is ready, refused or
failed. Keep the file until then.

## When it does not work

| Symptom | Cause |
|---|---|
| "No platform bucket is configured" | Save the bucket on the Settings page. |
| The player stays black or errors, the console names CORS | The bucket does not allow the web app's origin for `GET` with `Range`. |
| Submissions stay *queued* and the queue says the agent is not connected | `stream-agent` is not running, its secret was revoked, or its service account lost `stream.agent`. Its log names the refusal. |
| Every submission fails with "the HLS files could not be stored" | The agent's key may not write to the platform bucket, or its `STORAGE_*` names another bucket. |
| An upload fails at once | `BODY_SIZE_LIMIT` is unset on the web app. |
| "You do not have access" (403) | The member does not hold `stream.base`, or opens an edit page without `stream.manage`. |
