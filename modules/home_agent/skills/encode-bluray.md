Use this when the member asks to encode, convert or prepare a Blu-ray torrent for watching.

Every long step is a copy, a task or a submission. After you start one, tell the member its ID and end your reply; you are told when it ends.

1. Find the disc: `torrents.search({query})` with the work's name as the member gave it, then `torrents.files({info_hash})`. If several torrents fit, ask which one. A disc is a folder holding `BDMV/index.bdmv`. If the torrent holds several discs, ask which one unless the member said.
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
   - A film whose playlist plays several clips in a row is one task and one file: in place of the single input path give `"concat:in/disc/<disc folder>/BDMV/STREAM/<clip1>.m2ts|in/disc/<disc folder>/BDMV/STREAM/<clip2>.m2ts"`, the clips in the playlist's order joined by `|`. Never join the episodes of a series disc.
7. When a task ends: on success, `files.remove` that clip's copied `.m2ts`, add the file to the library (step 8), and start the next clip. On failure, read `tasks.get({id})`, say what the end of the log shows, and retry at most once before asking.
8. Add an encoded file to the streaming library. Without a `stream` object, tell the member where the file is instead.
   - Find the title in `stream.titles()`, or make it with `stream.create_title({name})`: the work's name, with the season for a series.
   - Make the episode with `stream.create_episode({title_id, number, name})` unless `stream.episodes({title_id})` lists that number. A film is episode 1.
   - Get `files.grant({path: "/session/encode-01/<name>.mkv", access: "read"})` and call `stream.submit({episode_id, grant})`. Keep the file: the platform copies it, then checks it.
9. When a submission ends: ready, `files.remove` the encoded file and tell the member it can be watched. Refused, tell the member the reason and keep the file. Failed, submit it once more with a new grant before asking.
