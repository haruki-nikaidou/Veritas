Use this when the member asks to encode, convert or prepare a Blu-ray torrent for watching.

Every long step is a copy, a task or a submission. After you start one, tell the member its ID and end your reply; you are told when it ends.

1. Find the disc: `await torrents.search({query})` with the work's name as the member gave it, then `await torrents.files({info_hash})`. If several torrents fit, ask which one. A disc is a folder holding `BDMV/index.bdmv`. If the torrent holds several discs, ask which one unless the member said.
2. Copy the disc's small files first: every file of the disc folder except those under `BDMV/STREAM/`. Call `await torrents.copy({info_hash, files: [indexes], into: new DirectoryVFD("/session/disc")})`. The answer names where each file is stored under /session/disc.
3. Read the disc: `await tasks.queue({job: {tool: "bdinfo", input: "disc", folder: "<disc folder as stored>"}, inputs: [{name: "disc", file: new DirectoryVFD("/session/disc")}], output: new DirectoryVFD("/session/bdinfo")})`. When it ends, read `/session/bdinfo/disc.json`. It lists every playlist with all its streams and is far too long to print whole: parse it and print only what step 4 needs, keeping the audio streams in their order:
   `const disc = JSON.parse(await new FileVFD("/session/bdinfo/disc.json").readText()); print("playlists", disc.playlists.filter(p => p.length_seconds >= 120).map(p => ({name: p.name, length_seconds: p.length_seconds, clips: p.clips.map(c => [c.name, c.length_seconds]), audio: p.streams.filter(s => s.kind === "audio").map(s => [s.codec, s.language, s.channels, s.description])})))`
4. Choose what to encode from `disc.json`:
   - A film: the longest playlist, usually one large clip.
   - A series disc: a playlist of several clips of about equal length; each clip is an episode and becomes its own file.
   - Skip clips under two minutes unless asked.
   - Audio: the lossless track in the original language (LPCM, DTS-HD MA, TrueHD). Commentary only if asked.
   Tell the member what you chose and why, in two or three lines.
5. Copy the stream files you need (`BDMV/STREAM/<clip>.m2ts`) with `torrents.copy` into the same DirectoryVFD /session/disc. A disc is tens of GB: when the member's storage limit is near, copy and encode one clip at a time.
6. Look at each clip before you encode it: a wrong one costs hours. Queue one task for all the clips copied, two or three frames each, away from the very start and end; for a series also one or two where the episode's title may be on screen, often one to three minutes in. The output is a new empty directory each time:
   `await tasks.queue({job: {tool: "frames", frames: [{input: "disc", path: "<disc folder>/BDMV/STREAM/<clip>.m2ts", at_ms: 300000, name: "<clip>-05m00s"}]}, inputs: [{name: "disc", file: new DirectoryVFD("/session/disc")}], output: new DirectoryVFD("/session/frames-01")})`
   When it ends, look at them: `for (const f of await new DirectoryVFD("/session/frames-01").list()) if (f.path.endsWith(".jpg")) await show(f.path, f, {title_card: true})`. The path in each picture's corner says which clip and time it is.
   - They fit the work: say in a line what you saw, and encode.
   - A menu, a trailer, a black clip or another work: that clip is wrong. Go back to step 4, or ask the member.
   - Unclear, or you cannot tell the episodes apart: say so and ask before you encode. Frames seldom tell episodes apart unless the episode's title is on screen; the playlist's order does.
   - Without `show`, tell the member the frames' paths and ask whether they are right.
7. Encode one clip per task with `tasks.queue`, inputs `[{name: "disc", file: new DirectoryVFD("/session/disc")}]`, and a new empty output directory per task, such as `new DirectoryVFD("/session/encode-01")`. The job:
   `{tool: "ffmpeg", sources: [{input: "disc", paths: ["<disc folder>/BDMV/STREAM/<clip>.m2ts"]}], video: [{encode: {encoder: {codec: "av1", crf: 20, preset: 6, variance_boost: true}, pixel_format: "yuv420p10le", bt709: true}}], audio: [{stream: <n>, encode: {encoder: {codec: "flac"}}}], container: "mkv", name: "<name>"}`
   - A job is not a command line: it takes only the fields its type declares (`describe("tasks.queue", 2)`, deeper for the types those name), and its paths are under an input, without `in/`.
   - `<n>` counts audio streams from 0 in the order `disc.json` lists them. If unsure, queue `{tool: "ffprobe", file: {input: "disc", path: "<disc folder>/BDMV/STREAM/<clip>.m2ts"}}` first and read `stdout.log`.
   - `<name>` has letters, digits, `.`, `_` and `-` only; the file is `<name>.mkv`.
   - A film whose playlist plays several clips in a row is one task and one file: give every clip in `paths`, in the playlist's order. Never join the episodes of a series disc.
8. When a task ends: on success, `remove()` that clip's copied `.m2ts` (`await new FileVFD("/session/disc/<disc folder>/BDMV/STREAM/<clip>.m2ts").remove()`), add the file to the library (step 9), and start the next clip. On failure, read `await tasks.get({id})`, say what the end of the log shows, and retry at most once before asking. When every clip you chose is encoded and no task still reads the disc, remove what is left of it, all at once: `await new DirectoryVFD("/session/disc").remove()`.
9. Add an encoded file to the streaming library. Without a `stream` object, tell the member where the file is instead.
   - Find the title in `await stream.titles()`, or make it with `await stream.create_title({name})`: the work's name, with the season for a series.
   - Make the episode with `await stream.create_episode({title_id, number, name})` unless `await stream.episodes({title_id})` lists that number. A film is episode 1.
   - Call `await stream.submit({episode_id, file: new FileVFD("/session/encode-01/<name>.mkv")})`. Keep the file: the platform copies it, then checks it.
10. When a submission ends: ready, remove the encoded file with its task's directory (`await new DirectoryVFD("/session/encode-01").remove()`) and tell the member it can be watched. Refused, tell the member the reason and keep the file. Failed, submit it once more before asking.
