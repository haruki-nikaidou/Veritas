Use this when the member asks to encode, convert or prepare a Blu-ray torrent for watching.

Every long step is a copy or a task. After you start one, tell the member its ID and end your reply; you are told when it ends.

1. Find the disc: `torrents.list()`, then `torrents.files({info_hash})`. A disc is a folder holding `BDMV/index.bdmv`. If the torrent holds several discs, ask which one unless the member said.
2. Copy the disc's small files first: every file of the disc folder except those under `BDMV/STREAM/`. Get `files.grant({path: "/session/disc", access: "write"})` and call `torrents.copy({info_hash, files: [indexes], grant})`. The answer names where each file is stored under /session/disc.
3. Read the disc: queue `bdinfo` with input `disc` (a read grant on /session/disc), arguments `["in/disc/<disc folder as stored>"]`, and a write grant on a new directory such as /session/bdinfo. When it ends, read `disc.json` there.
4. Choose what to encode from `disc.json`:
   - A film: the longest playlist, usually one large clip.
   - A series disc: a playlist of several clips of about equal length; each clip is an episode and becomes its own file.
   - Skip clips under two minutes unless asked.
   - Audio: the lossless track in the original language (LPCM, DTS-HD MA, TrueHD). Commentary only if asked.
   Tell the member what you chose and why, in two or three lines.
5. Copy the stream files you need (`BDMV/STREAM/<clip>.m2ts`) with a new write grant on /session/disc. A disc is tens of GB: when the member's storage limit is near, copy and encode one clip at a time.
6. Encode one clip per task with `ffmpeg`, input `disc`, and a new empty output directory per task such as /session/encode-01:
   `["-nostdin","-hide_banner","-stats_period","5","-i","in/disc/<disc folder>/BDMV/STREAM/<clip>.m2ts","-map","0:v:0","-map","0:a:<n>","-vf","setparams=range=tv:color_primaries=bt709:color_trc=bt709:colorspace=bt709","-c:v","libsvtav1","-preset","6","-crf","20","-pix_fmt","yuv420p10le","-svtav1-params","tune=0:enable-variance-boost=1","-c:a","flac","out/<name>.mkv"]`
   - `<n>` counts audio streams from 0 in the order `disc.json` lists them. If unsure, run `ffprobe` first: `["-v","error","-show_streams","-of","json","in/disc/<disc folder>/BDMV/STREAM/<clip>.m2ts"]` and read `stdout.log`.
   - Leave the key-frame interval at the encoder's default; never set one above 10 seconds.
   - Name outputs with letters, digits, `.`, `_` and `-` only.
7. When a task ends: on success, `files.remove` that clip's copied `.m2ts`, tell the member where the file is, and start the next clip. On failure, read `tasks.get({id})`, say what the end of the log shows, and retry at most once before asking.
