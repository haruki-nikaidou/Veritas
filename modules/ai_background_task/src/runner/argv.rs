//! The command line of each external tool, built from its typed job. A
//! tool's arguments are written here and nowhere else, and each is a
//! constant, a number, the name of a fixed choice, or a path under `in/` or
//! `out/` made of checked values: nothing a script wrote is passed on as it
//! came.
//!
//! Paths are relative to the task's directory, where the tool runs.

use crate::model::job::{
    AudioEncoder, AudioTrack, Channels, ChapterFormat, Container, FfmpegJob, FfprobeJob, FramesJob,
    MkvextractJob, MkvmergeJob, PixelFormat, SpeedPreset, SubtitleFormat, SubtitleTrack,
    VideoEncode, VideoEncoder, VideoTrack,
};
use crate::model::value::{InputName, Language, RelPath};

/// A program the runner starts in the sandbox. The built-in `bdinfo` is not
/// one: the runner never starts itself.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Program {
    Ffmpeg,
    Ffprobe,
    Mkvmerge,
    Mkvextract,
}

impl Program {
    /// Its name on `PATH`.
    pub const fn name(self) -> &'static str {
        match self {
            Self::Ffmpeg => "ffmpeg",
            Self::Ffprobe => "ffprobe",
            Self::Mkvmerge => "mkvmerge",
            Self::Mkvextract => "mkvextract",
        }
    }

    /// Whether it did its work when it exited with `code`. MKVToolNix exits
    /// with 1 when it finished with warnings: the files are written.
    pub const fn ended_well(self, code: Option<i32>) -> bool {
        match self {
            Self::Ffmpeg | Self::Ffprobe => matches!(code, Some(0)),
            Self::Mkvmerge | Self::Mkvextract => matches!(code, Some(0 | 1)),
        }
    }
}

/// What tags a picture as BT.709, limited range. The output flags
/// (`-color_primaries` and the like) do not tag an untagged source.
const BT709: &str = "setparams=range=tv:color_primaries=bt709:color_trc=bt709:colorspace=bt709";

/// How long before a frame its file is read from. Longer than the distance
/// between key frames, which a Blu-ray keeps within two seconds.
const RUN_UP_MS: u32 = 5_000;

/// What makes a frame a picture 960 pixels wide. A JPEG is BT.601 at full
/// range, and has square pixels.
const PICTURE: &str =
    "scale=960:960/dar:out_color_matrix=bt601:out_range=full,setsar=1,format=yuvj420p";

/// Adds arguments to a command line.
struct Arguments(Vec<String>);

impl Arguments {
    fn new(fixed: &[&str]) -> Self {
        Self(
            fixed
                .iter()
                .map(|argument| (*argument).to_owned())
                .collect(),
        )
    }

    fn flag(&mut self, flag: &str) {
        self.0.push(flag.to_owned());
    }

    fn option(&mut self, name: impl Into<String>, value: impl Into<String>) {
        self.0.push(name.into());
        self.0.push(value.into());
    }
}

/// `in/<input>/<path>`. A path has no `:`, so ffmpeg never reads it as a
/// URL, and it starts with `in/`, so no tool reads it as an option.
fn input_path(input: &InputName, path: &RelPath) -> String {
    format!("in/{}/{}", input.as_str(), path.as_str())
}

/// `ms` milliseconds as seconds.
fn seconds(ms: u32) -> String {
    format!("{}.{:03}", ms / 1000, ms % 1000)
}

/// The muxer ffmpeg is told to use, so the file's name never chooses it.
const fn muxer(container: Container) -> &'static str {
    match container {
        Container::Mkv | Container::Mka => "matroska",
        Container::Mp4 => "mp4",
        Container::Mov => "mov",
        Container::Webm => "webm",
        Container::Ts => "mpegts",
        Container::M4a => "ipod",
        Container::Flac => "flac",
        Container::Ogg => "ogg",
        Container::Opus => "opus",
        Container::Mp3 => "mp3",
        Container::Wav => "wav",
        Container::Srt => "srt",
        Container::Ass => "ass",
        Container::Vtt => "webvtt",
        Container::Sup => "sup",
    }
}

const fn speed(preset: SpeedPreset) -> &'static str {
    match preset {
        SpeedPreset::Ultrafast => "ultrafast",
        SpeedPreset::Superfast => "superfast",
        SpeedPreset::Veryfast => "veryfast",
        SpeedPreset::Faster => "faster",
        SpeedPreset::Fast => "fast",
        SpeedPreset::Medium => "medium",
        SpeedPreset::Slow => "slow",
        SpeedPreset::Slower => "slower",
        SpeedPreset::Veryslow => "veryslow",
    }
}

/// What every kind of track may state: its language and whether it is the
/// default. `stream` is the output stream, such as `a:1`.
fn describe(
    args: &mut Arguments,
    stream: &str,
    language: Option<&Language>,
    default: Option<bool>,
) {
    if let Some(language) = language {
        args.option(
            format!("-metadata:s:{stream}"),
            format!("language={}", language.as_str()),
        );
    }
    if let Some(default) = default {
        args.option(
            format!("-disposition:{stream}"),
            if default { "default" } else { "0" },
        );
    }
}

/// The options of video track `index` of the output.
fn video(args: &mut Arguments, index: usize, track: &VideoTrack, container: Container) {
    let stream = format!("v:{index}");
    args.option("-map", format!("{}:v:{}", track.source, track.stream));
    match &track.encode {
        None => args.option(format!("-c:{stream}"), "copy"),
        Some(encode) => video_encode(args, &stream, encode, container),
    }
    describe(args, &stream, track.language.as_ref(), track.default);
}

fn video_encode(args: &mut Arguments, stream: &str, encode: &VideoEncode, container: Container) {
    let codec = format!("-c:{stream}");
    let crf = format!("-crf:{stream}");
    let preset = format!("-preset:{stream}");
    match encode.encoder {
        VideoEncoder::Av1 {
            crf: quality,
            preset: effort,
            variance_boost,
        } => {
            args.option(codec, "libsvtav1");
            args.option(crf, quality.get().to_string());
            args.option(preset, effort.get().to_string());
            args.option(
                format!("-svtav1-params:{stream}"),
                if variance_boost {
                    "tune=0:enable-variance-boost=1"
                } else {
                    "tune=0"
                },
            );
        }
        VideoEncoder::H264 {
            crf: quality,
            preset: effort,
        } => {
            args.option(codec, "libx264");
            args.option(crf, quality.get().to_string());
            args.option(preset, speed(effort));
        }
        VideoEncoder::Hevc {
            crf: quality,
            preset: effort,
        } => {
            args.option(codec, "libx265");
            args.option(crf, quality.get().to_string());
            args.option(preset, speed(effort));
            if matches!(container, Container::Mp4 | Container::Mov) {
                // What Apple's players need to take HEVC.
                args.option(format!("-tag:{stream}"), "hvc1");
            }
        }
        VideoEncoder::Vp9 { crf: quality } => {
            args.option(codec, "libvpx-vp9");
            args.option(crf, quality.get().to_string());
            // Constant quality: without it `-crf` is only a bitrate's cap.
            args.option(format!("-b:{stream}"), "0");
        }
    }
    if let Some(format) = encode.pixel_format {
        args.option(
            format!("-pix_fmt:{stream}"),
            match format {
                PixelFormat::Yuv420p => "yuv420p",
                PixelFormat::Yuv420p10le => "yuv420p10le",
            },
        );
    }
    let mut filters = Vec::new();
    if let Some(height) = encode.height {
        filters.push(format!("scale=-2:{}", height.get()));
    }
    if encode.bt709 {
        filters.push(BT709.to_owned());
    }
    if !filters.is_empty() {
        args.option(format!("-filter:{stream}"), filters.join(","));
    }
}

/// The options of audio track `index` of the output.
fn audio(args: &mut Arguments, index: usize, track: &AudioTrack) {
    let stream = format!("a:{index}");
    args.option("-map", format!("{}:a:{}", track.source, track.stream));
    let codec = format!("-c:{stream}");
    match &track.encode {
        None => args.option(codec, "copy"),
        Some(encode) => {
            let (encoder, kbps) = match encode.encoder {
                AudioEncoder::Flac => ("flac", None),
                AudioEncoder::Opus { kbps } => ("libopus", Some(kbps.get())),
                AudioEncoder::Aac { kbps } => ("aac", Some(kbps.get())),
                AudioEncoder::Mp3 { kbps } => ("libmp3lame", Some(kbps.get())),
                AudioEncoder::Ac3 { kbps } => ("ac3", Some(kbps.get())),
                AudioEncoder::Eac3 { kbps } => ("eac3", Some(kbps.get())),
                AudioEncoder::PcmS16le => ("pcm_s16le", None),
                AudioEncoder::PcmS24le => ("pcm_s24le", None),
            };
            args.option(codec, encoder);
            if let Some(kbps) = kbps {
                args.option(format!("-b:{stream}"), format!("{kbps}k"));
            }
            if let Some(channels) = encode.channels {
                args.option(
                    format!("-ac:{stream}"),
                    match channels {
                        Channels::Mono => "1",
                        Channels::Stereo => "2",
                        Channels::Surround => "6",
                    },
                );
            }
        }
    }
    describe(args, &stream, track.language.as_ref(), track.default);
}

/// The options of subtitle track `index` of the output.
fn subtitle(args: &mut Arguments, index: usize, track: &SubtitleTrack) {
    let stream = format!("s:{index}");
    args.option("-map", format!("{}:s:{}", track.source, track.stream));
    args.option(
        format!("-c:{stream}"),
        match track.convert {
            None => "copy",
            Some(SubtitleFormat::Srt) => "subrip",
            Some(SubtitleFormat::Ass) => "ass",
            Some(SubtitleFormat::Webvtt) => "webvtt",
            Some(SubtitleFormat::MovText) => "mov_text",
        },
    );
    describe(args, &stream, track.language.as_ref(), track.default);
}

/// ffmpeg's arguments for `job`: every source read as a file, the tracks
/// in the job's order, one output under `out/`.
pub fn ffmpeg(job: &FfmpegJob) -> Vec<String> {
    let mut args = Arguments::new(&["-nostdin", "-hide_banner", "-stats_period", "5"]);
    for source in &job.sources {
        if let Some(start) = job.start_ms {
            args.option("-ss", seconds(start));
        }
        let paths: Vec<String> = source
            .paths
            .iter()
            .map(|path| input_path(&source.input, path))
            .collect();
        // Whatever the file holds, ffmpeg opens nothing but files for it.
        if let [path] = paths.as_slice() {
            args.option("-protocol_whitelist", "file");
            args.option("-i", path.as_str());
        } else {
            args.option("-protocol_whitelist", "concat,file");
            args.option("-i", format!("concat:{}", paths.join("|")));
        }
    }
    for (index, track) in job.video.iter().enumerate() {
        video(&mut args, index, track, job.container);
    }
    for (index, track) in job.audio.iter().enumerate() {
        audio(&mut args, index, track);
    }
    for (index, track) in job.subtitles.iter().enumerate() {
        subtitle(&mut args, index, track);
    }
    if job.attachments {
        for source in 0..job.sources.len() {
            args.option("-map", format!("{source}:t?"));
        }
        args.option("-c:t", "copy");
    }
    args.option("-map_chapters", if job.chapters { "0" } else { "-1" });
    if let Some(duration) = job.duration_ms {
        args.option("-t", seconds(duration));
    }
    if matches!(
        job.container,
        Container::Mp4 | Container::Mov | Container::M4a
    ) {
        args.option("-movflags", "+faststart");
    }
    args.option("-f", muxer(job.container));
    args.flag(&format!(
        "out/{}.{}",
        job.name.as_str(),
        job.container.extension()
    ));
    args.0
}

/// ffprobe's arguments for `job`: the file's format, streams and chapters
/// as JSON on standard output.
pub fn ffprobe(job: &FfprobeJob) -> Vec<String> {
    let mut args = Arguments::new(&[
        "-v",
        "error",
        "-protocol_whitelist",
        "file",
        "-show_format",
        "-show_streams",
        "-show_chapters",
        "-of",
        "json",
    ]);
    args.flag(&input_path(&job.file.input, &job.file.path));
    args.0
}

/// The tracks of one kind mkvmerge keeps of the next file.
fn kept(args: &mut Arguments, kept: Option<&Vec<u8>>, none: &str, only: &str) {
    match kept {
        None => {}
        Some(ids) if ids.is_empty() => args.flag(none),
        Some(ids) => {
            let ids: Vec<String> = ids.iter().map(u8::to_string).collect();
            args.option(only, ids.join(","));
        }
    }
}

/// mkvmerge's arguments for `job`.
pub fn mkvmerge(job: &MkvmergeJob) -> Vec<String> {
    let mut args = Arguments::new(&[]);
    args.option("--output", format!("out/{}.mkv", job.name.as_str()));
    for source in &job.sources {
        kept(
            &mut args,
            source.video.as_ref(),
            "--no-video",
            "--video-tracks",
        );
        kept(
            &mut args,
            source.audio.as_ref(),
            "--no-audio",
            "--audio-tracks",
        );
        kept(
            &mut args,
            source.subtitles.as_ref(),
            "--no-subtitles",
            "--subtitle-tracks",
        );
        if !source.chapters {
            args.flag("--no-chapters");
        }
        if !source.attachments {
            args.flag("--no-attachments");
        }
        args.flag(&input_path(&source.file.input, &source.file.path));
    }
    args.0
}

/// mkvextract's arguments for `job`.
pub fn mkvextract(job: &MkvextractJob) -> Vec<String> {
    let mut args = Arguments::new(&[]);
    args.flag(&input_path(&job.file.input, &job.file.path));
    if !job.tracks.is_empty() {
        args.flag("tracks");
        for track in &job.tracks {
            args.flag(&format!("{}:out/{}", track.id, track.name.as_str()));
        }
    }
    if let Some(format) = job.chapters {
        args.flag("chapters");
        if format == ChapterFormat::Simple {
            args.flag("--simple");
        }
        args.flag(&format!("out/{}", format.file_name()));
    }
    args.0
}

/// ffmpeg's arguments for `job`: one input and one picture per frame.
///
/// Each is sought in two steps, to [`RUN_UP_MS`] before it in the file and
/// from there by decoding: MPEG-TS, a Blu-ray's format, has no index, so
/// ffmpeg lands after the time asked for, and past the last frame when the
/// time is near the end.
pub fn frames(job: &FramesJob) -> Vec<String> {
    let mut args = Arguments::new(&["-nostdin", "-hide_banner", "-stats_period", "5"]);
    for frame in &job.frames {
        args.option("-ss", seconds(frame.at_ms.saturating_sub(RUN_UP_MS)));
        args.option("-protocol_whitelist", "file");
        args.option("-i", input_path(&frame.input, &frame.path));
    }
    for (index, frame) in job.frames.iter().enumerate() {
        args.option("-map", format!("{index}:v:{}", frame.stream));
        args.option("-ss", seconds(frame.at_ms.min(RUN_UP_MS)));
        args.option("-frames:v", "1");
        args.option("-vf", PICTURE);
        args.option("-c:v", "mjpeg");
        args.option("-q:v", "3");
        args.option("-f", "image2");
        args.option("-update", "1");
        args.flag(&format!("out/{}.jpg", frame.name.as_str()));
    }
    args.0
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use crate::model::job::Job;
    use serde_json::json;

    fn job(value: serde_json::Value) -> Job {
        let job: Job = serde_json::from_value(value).unwrap();
        job.check().unwrap();
        job
    }

    fn arguments(job: &Job) -> Vec<String> {
        match job {
            Job::Ffmpeg(job) => ffmpeg(job),
            Job::Ffprobe(job) => ffprobe(job),
            Job::Mkvmerge(job) => mkvmerge(job),
            Job::Mkvextract(job) => mkvextract(job),
            Job::Bdinfo(_) => unreachable!("bdinfo has no command line"),
            Job::Frames(job) => frames(job),
        }
    }

    fn line(job: serde_json::Value) -> String {
        arguments(&self::job(job)).join(" ")
    }

    #[test]
    fn a_clip_is_encoded_to_av1() {
        let line = line(json!({
            "tool": "ffmpeg",
            "sources": [{ "input": "disc", "paths": ["DISC/BDMV/STREAM/00001.m2ts"] }],
            "video": [{ "encode": {
                "encoder": { "codec": "av1", "crf": 20, "preset": 6, "variance_boost": true },
                "pixel_format": "yuv420p10le",
                "bt709": true
            } }],
            "audio": [{ "stream": 1, "encode": { "encoder": { "codec": "flac" } } }],
            "container": "mkv",
            "name": "episode-01"
        }));
        assert_eq!(
            line,
            "-nostdin -hide_banner -stats_period 5 \
             -protocol_whitelist file -i in/disc/DISC/BDMV/STREAM/00001.m2ts \
             -map 0:v:0 -c:v:0 libsvtav1 -crf:v:0 20 -preset:v:0 6 \
             -svtav1-params:v:0 tune=0:enable-variance-boost=1 -pix_fmt:v:0 yuv420p10le \
             -filter:v:0 setparams=range=tv:color_primaries=bt709:color_trc=bt709:colorspace=bt709 \
             -map 0:a:1 -c:a:0 flac \
             -map_chapters 0 -f matroska out/episode-01.mkv"
        );
    }

    #[test]
    fn tracks_are_joined_trimmed_reordered_and_converted() {
        let line = line(json!({
            "tool": "ffmpeg",
            "sources": [
                { "input": "disc", "paths": ["BDMV/STREAM/00001.m2ts", "BDMV/STREAM/00002.m2ts"] },
                { "input": "subs", "paths": ["ja.srt"] }
            ],
            "video": [{ "encode": {
                "encoder": { "codec": "hevc", "crf": 22, "preset": "slow" }, "height": 720
            } }],
            "audio": [
                { "stream": 2, "language": "jpn", "default": true },
                { "encode": { "encoder": { "codec": "aac", "kbps": 192 }, "channels": "stereo" },
                  "language": "eng", "default": false }
            ],
            "subtitles": [{ "source": 1, "convert": "mov_text", "language": "jpn" }],
            "chapters": false,
            "start_ms": 90500,
            "duration_ms": 1000,
            "container": "mp4",
            "name": "film"
        }));
        assert_eq!(
            line,
            "-nostdin -hide_banner -stats_period 5 \
             -ss 90.500 -protocol_whitelist concat,file \
             -i concat:in/disc/BDMV/STREAM/00001.m2ts|in/disc/BDMV/STREAM/00002.m2ts \
             -ss 90.500 -protocol_whitelist file -i in/subs/ja.srt \
             -map 0:v:0 -c:v:0 libx265 -crf:v:0 22 -preset:v:0 slow -tag:v:0 hvc1 \
             -filter:v:0 scale=-2:720 \
             -map 0:a:2 -c:a:0 copy -metadata:s:a:0 language=jpn -disposition:a:0 default \
             -map 0:a:0 -c:a:1 aac -b:a:1 192k -ac:a:1 2 -metadata:s:a:1 language=eng \
             -disposition:a:1 0 \
             -map 1:s:0 -c:s:0 mov_text -metadata:s:s:0 language=jpn \
             -map_chapters -1 -t 1.000 -movflags +faststart -f mp4 out/film.mp4"
        );
    }

    #[test]
    fn a_subtitle_is_taken_out_with_the_fonts_left_in() {
        let line = line(json!({
            "tool": "ffmpeg",
            "sources": [{ "input": "a", "paths": ["a.mkv"] }],
            "video": [{}],
            "subtitles": [{ "stream": 1 }],
            "attachments": true,
            "container": "mkv",
            "name": "a"
        }));
        assert_eq!(
            line,
            "-nostdin -hide_banner -stats_period 5 -protocol_whitelist file -i in/a/a.mkv \
             -map 0:v:0 -c:v:0 copy -map 0:s:1 -c:s:0 copy -map 0:t? -c:t copy \
             -map_chapters 0 -f matroska out/a.mkv"
        );
    }

    #[test]
    fn a_file_is_probed() {
        let line = line(json!({ "tool": "ffprobe", "file": { "input": "a", "path": "b/c.mkv" } }));
        assert_eq!(
            line,
            "-v error -protocol_whitelist file -show_format -show_streams -show_chapters -of json \
             in/a/b/c.mkv"
        );
        // A file named like an option is still a path.
        let named =
            self::line(json!({ "tool": "ffprobe", "file": { "input": "a", "path": "-version" } }));
        assert!(named.ends_with(" -of json in/a/-version"), "{named}");
    }

    #[test]
    fn files_are_merged_with_the_tracks_chosen() {
        let line = line(json!({
            "tool": "mkvmerge",
            "sources": [
                { "file": { "input": "a", "path": "a.mkv" }, "audio": [1, 3], "subtitles": [] },
                { "file": { "input": "b", "path": "ja.ass" }, "video": [], "audio": [],
                  "chapters": false, "attachments": false }
            ],
            "name": "joined"
        }));
        assert_eq!(
            line,
            "--output out/joined.mkv --audio-tracks 1,3 --no-subtitles in/a/a.mkv \
             --no-video --no-audio --no-chapters --no-attachments in/b/ja.ass"
        );
    }

    #[test]
    fn tracks_and_chapters_are_extracted() {
        let line = line(json!({
            "tool": "mkvextract",
            "file": { "input": "a", "path": "a.mkv" },
            "tracks": [{ "id": 2, "name": "ja.ass" }, { "id": 1, "name": "audio.flac" }],
            "chapters": "simple"
        }));
        assert_eq!(
            line,
            "in/a/a.mkv tracks 2:out/ja.ass 1:out/audio.flac chapters --simple out/chapters.txt"
        );
        let only_chapters = self::line(json!({
            "tool": "mkvextract",
            "file": { "input": "a", "path": "a.mkv" },
            "chapters": "xml"
        }));
        assert_eq!(only_chapters, "in/a/a.mkv chapters out/chapters.xml");
    }

    #[test]
    fn frames_are_taken_from_shortly_before_each() {
        let line = line(json!({
            "tool": "frames",
            "frames": [
                { "input": "c3", "path": "00003.m2ts", "at_ms": 1500, "name": "00003-01s" },
                { "input": "disc", "path": "BDMV/STREAM/00004.m2ts", "stream": 1,
                  "at_ms": 300000, "name": "00004-05m00s" }
            ]
        }));
        let picture = "-frames:v 1 \
                       -vf scale=960:960/dar:out_color_matrix=bt601:out_range=full,setsar=1,format=yuvj420p \
                       -c:v mjpeg -q:v 3 -f image2 -update 1";
        assert_eq!(
            line,
            format!(
                "-nostdin -hide_banner -stats_period 5 \
                 -ss 0.000 -protocol_whitelist file -i in/c3/00003.m2ts \
                 -ss 295.000 -protocol_whitelist file -i in/disc/BDMV/STREAM/00004.m2ts \
                 -map 0:v:0 -ss 1.500 {picture} out/00003-01s.jpg \
                 -map 1:v:1 -ss 5.000 {picture} out/00004-05m00s.jpg"
            )
        );
    }
}
