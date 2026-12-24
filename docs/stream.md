# Streaming platform

The family's videos, watched in the browser behind Veritas's login: a
library of titles and their episodes with covers and descriptions from AniDB
and TMDB, a full-window player with a choice of audio tracks, subtitles and
chapters that goes on where each member stopped, and uploads from the
browser or from the [home agent](home-agent.md).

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
| `app-server` | as usual | Keeps the library, the submissions and how far each member watched, receives each submitted file into the platform bucket, asks AniDB and TMDB about titles, and hands the browser playlists whose media links are signed bucket URLs, valid for 12 hours. |
| The platform bucket | an S3-compatible store of its own | Holds incoming files, the packaged tracks and a thumbnail of each video, the subtitles and the covers. Browsers read the tracks from it directly. |
| `stream-agent` | beside ffmpeg and ffprobe | Asks `app-server` for queued submissions, one at a time, checks each with ffprobe, splits it and takes a frame as its thumbnail with ffmpeg, and stores the result in the platform bucket. Nothing connects to it. |
| The web app | beside the dashboard, on a host of its own | *Explore*, *Library*, *History* and *Search*, the player, uploads, and *Administration* with the queue, the bucket and the metadata settings. It shares the dashboard's login. |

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
| `stream.base` | Open the streaming platform and watch what is in its library. Each member's history is their own. |
| `stream.manage` | Submit and upload videos, edit and delete titles, episodes, covers and subtitles, link titles to AniDB and TMDB, and use *Administration*: the queue, the platform's bucket and the metadata settings. Needs `stream.base` too. |
| `stream.agent` | Claim and package submitted videos. Give it to the agent's service account only. |

## Setting up

### The platform bucket

Make a bucket of its own for the platform, then save its endpoint, region,
name, path style and key under *Administration → Bucket* in the web app;
saving checks that the key can write and read it back. Until it is set,
every upload, submission and cover is refused.

Browsers fetch the tracks from the bucket, so it must be reachable from
them and allow the web app's origin with CORS for `GET` requests carrying
the `Range` header. Give it a lifecycle rule that aborts incomplete
multipart uploads.

### Titles' metadata

Optional. *Administration → Metadata API* takes one source or both:

- **AniDB**, for anime: [register a client](https://anidb.net/perl-bin/animedb.pl?show=client)
  of its HTTP API and enter the client's name and version. `app-server`
  downloads AniDB's list of titles within five minutes of saving, then once
  a day, and searches in it.
- **TMDB**, for films and series: create an API read access token in your
  [TMDB account's settings](https://www.themoviedb.org/settings/api). Saving
  checks it. It is stored encrypted with `MAILER_SECRET_KEY` and never shown
  again.

The language is the one names and synopses are asked for in. `app-server`
must reach `anidb.net`, `cdn.anidb.net`, `api.themoviedb.org` and
`image.tmdb.org` over HTTPS, and `api.anidb.net` over HTTP on port 9001.

### The agent

1. In the admin console, create a role holding `stream.agent`, a service
   account, grant it the role, and issue it a secret (`svc_…`).
2. Start the agent on a machine with ffmpeg and ffprobe on its `PATH` (the
   Nix package brings them). ffmpeg needs an AV1 decoder, such as libdav1d,
   for the thumbnails:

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

- **Explore:** the first page: the episode the member is in, or the next one
  once they finished it, the titles added last, and titles like those they
  watched.
- **Library:** every title, narrowed down by category and tags. A member
  holding `stream.manage` creates titles (names are unique, ignoring case)
  and their episodes, numbered 0 to 9999. A title or episode is deleted with
  its videos and subtitles, unless a video of it is being processed.
- **History:** the titles the member watched, by day.
- **Search:** by name, original name, other names known to AniDB or TMDB,
  category and tag.
- **Details and cover:** a title's edit page takes its original name, year,
  category, up to 30 tags, a synopsis and a cover: a JPEG, PNG or WebP image
  of up to 2 MiB, shown at 2:3. A title without a cover shows its name on a
  colour of its own.
- **Metadata:** a new title is looked for by itself, at AniDB first, then
  TMDB, and linked when exactly one entry has its name (a TMDB series only
  when it has one season). Linking fills in the original name, synopsis,
  year, cover and the names of unnamed episodes; the category and tags are
  suggested on the edit page. Titles without a certain match are listed
  under *Administration → Metadata API*: search for the entry on the title's
  edit page, or mark the title as having none.
- **Uploading:** on an episode's page, choose a file of up to 512 MiB. A
  larger file goes through the home agent instead. To replace a ready video,
  remove it first.
- **Thumbnails:** the agent takes one from every video it packages: the
  frame a tenth into it, or the next tenth whose frame is not black or white
  all over. A title's episodes and *Continue watching* show it. A video
  without such a frame, or packaged before thumbnails were added, has none;
  removing it and uploading it again gives it one.
- **Queue** (*Administration*): every submission with its state, progress
  and, when it ended badly, the reason. Refused and failed rows can be
  dismissed.
- **Subtitles:** add `.vtt` (WebVTT) or `.ass` files to an episode, with a
  language tag (`ja`, `en-US`) and a label, up to 2 MiB each. An `.ass` file
  is converted to WebVTT: its dialogue only, without styling or drawings.
- **Watching:** the player fills the window, and its controls go away after
  three seconds. It starts where the member stopped, and from the start once
  they reached the end. It offers the file's chapters, its audio tracks, the
  subtitles, the speed and the next episode. Audio tracks of the same codec
  switch in place; switching to a track of another codec reloads the video
  and resumes at the same time. Keys: Space or `K` plays and pauses, ← and →
  skip 10 seconds, ↑ and ↓ change the volume, `M` mutes, `F` is full screen.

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
`stream_submit` and `stream_add_subtitle`) list titles and episodes, create
them, look works up at AniDB and TMDB, link titles to them, edit titles'
details, renumber and rename episodes, and add files from the member's
storage to an episode. The agent's script opens the file and hands over its
`FileVFD`:

- `stream.submit` submits a video. It returns at once with a submission ID;
  `app-server` copies the file into the platform bucket, and the agent is
  told when the submission is ready, refused or failed. Keep the file until
  then.
- `stream.add_subtitle` adds a `.vtt` or `.ass` file as a subtitle, under
  the same limits as in the web app, with its language tag and label. It is
  in the player when the call returns. `stream.episodes` lists the subtitles
  each episode has, by language and label; the agent cannot delete one.

## When it does not work

| Symptom | Cause |
|---|---|
| "No platform bucket is configured" | Save the bucket under *Administration → Bucket*. |
| The player stays black or errors, the console names CORS | The bucket does not allow the web app's origin for `GET` with `Range`. |
| Submissions stay *queued* and the queue says the agent is not connected | `stream-agent` is not running, its secret was revoked, or its service account lost `stream.agent`. Its log names the refusal. |
| Every submission fails with "the HLS files could not be stored" | The agent's key may not write to the platform bucket, or its `STORAGE_*` names another bucket. |
| New episodes have no thumbnail | `stream-agent` is older than the server, or its ffmpeg has no AV1 decoder: its log then says "a tool failed" while taking the thumbnail. |
| An upload fails at once | `BODY_SIZE_LIMIT` is unset on the web app. |
| "The metadata source refused or could not be reached" | TMDB's token was revoked, AniDB does not know the client's name and version or has banned the address for a while, or `app-server` has no way out. Its log says which. |
| A search at AniDB finds nothing | Its title list is not loaded yet; the Metadata API page says when it was. |
| "You don't have permission to do this" (403) | The member does not hold `stream.base`, or opens an edit or Administration page without `stream.manage`. |
