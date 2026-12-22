//! What a task does: one typed job per tool. A job says what to do, never a
//! command line: the runner alone builds one from it, and every file a job
//! names is an [`InputRef`] under the task's `in/` or an [`OutputName`]
//! under its `out/`.
//!
//! The doc comments here are what a model reads as the schema of
//! `tasks.queue`.

use super::Tool;
use super::value::{InputName, Invalid, Language, OutputName, Ranged, RelPath};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

/// The most files ffmpeg or mkvmerge reads.
pub const MAX_SOURCES: usize = 8;
/// The most files read one after another as one source.
pub const MAX_JOINED: usize = 64;
/// The most tracks of one kind a job names.
pub const MAX_TRACKS: usize = 32;
/// The most playlists a disc scan measures by name.
pub const MAX_PLAYLISTS: usize = 64;
/// The most frames one job takes.
pub const MAX_FRAMES: usize = 16;

const fn yes() -> bool {
    true
}

/// One file of an input: `in/<input>/<path>`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct InputRef {
    /// The name of one of the task's `inputs`.
    pub input: InputName,
    /// The file's path under that input's directory, as
    /// `DirectoryVFD.list()` shows it; for a file input, its name.
    pub path: RelPath,
}

/// What a task does, by tool.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(tag = "tool", rename_all = "snake_case")]
pub enum Job {
    /// Encode, convert or remux with ffmpeg into one file,
    /// `<name>.<container>` in the output directory.
    Ffmpeg(FfmpegJob),
    /// Describe a media file with ffprobe: its format, streams and chapters
    /// as JSON in `stdout.log`.
    Ffprobe(FfprobeJob),
    /// Join files into one Matroska file with mkvmerge, `<name>.mkv`.
    Mkvmerge(MkvmergeJob),
    /// Take tracks or chapters out of a Matroska file with mkvextract.
    Mkvextract(MkvextractJob),
    /// Read a Blu-ray folder into `disc.json`: its playlists, clips and
    /// streams.
    Bdinfo(BdinfoJob),
    /// Take single frames of videos as pictures, `<name>.jpg`, 960 pixels
    /// wide, to look at with `show`.
    Frames(FramesJob),
}

/// An ffmpeg run. The output holds the `video` tracks, then the `audio`
/// tracks, then the `subtitles`, each list in the order given; a stream no
/// track names is left out.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct FfmpegJob {
    /// The files read, 1 to 8. Tracks name them by position from 0.
    pub sources: Vec<FfmpegSource>,
    /// The output's video tracks.
    #[serde(default)]
    pub video: Vec<VideoTrack>,
    /// The output's audio tracks.
    #[serde(default)]
    pub audio: Vec<AudioTrack>,
    /// The output's subtitle tracks.
    #[serde(default)]
    pub subtitles: Vec<SubtitleTrack>,
    /// Keep the first source's chapters.
    #[serde(default = "yes")]
    pub chapters: bool,
    /// Copy every source's attachments, such as the fonts of ASS subtitles.
    /// Only Matroska holds them.
    #[serde(default)]
    pub attachments: bool,
    /// Skip this many milliseconds of every source.
    pub start_ms: Option<u32>,
    /// Stop once the output is this many milliseconds long.
    pub duration_ms: Option<u32>,
    /// The output's format, and its file extension.
    pub container: Container,
    /// The output's name without its extension.
    pub name: OutputName,
}

/// A file ffmpeg reads; any common media or subtitle format.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct FfmpegSource {
    /// The name of one of the task's `inputs`.
    pub input: InputName,
    /// The file's path under that input. Several paths, at most 64, are read
    /// one after another as one file: only for MPEG-TS, such as the `.m2ts`
    /// clips of one Blu-ray playlist in its order.
    pub paths: Vec<RelPath>,
}

/// A video track of the output.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct VideoTrack {
    /// Which of `sources`, from 0.
    #[serde(default)]
    pub source: u8,
    /// Which of that source's video streams, from 0.
    #[serde(default)]
    pub stream: u8,
    /// How to encode it. Without this the stream is copied as it is.
    pub encode: Option<VideoEncode>,
    pub language: Option<Language>,
    /// Whether players choose this track first. Unset keeps the source's
    /// flags.
    pub default: Option<bool>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct VideoEncode {
    pub encoder: VideoEncoder,
    /// Unset keeps the source's.
    pub pixel_format: Option<PixelFormat>,
    /// Scale to this height in pixels, an even number; the width follows.
    pub height: Option<Ranged<16, 4320>>,
    /// Tag the picture as BT.709, limited range: for HD sources that carry
    /// no colour tags, as Blu-ray video often does.
    #[serde(default)]
    pub bt709: bool,
}

/// A video encoder and its quality. A lower `crf` is better and larger.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(tag = "codec", rename_all = "snake_case", deny_unknown_fields)]
pub enum VideoEncoder {
    /// AV1 by SVT-AV1, tuned for how it looks.
    Av1 {
        crf: Ranged<1, 63>,
        /// Speed: 0 is the slowest and best.
        preset: Ranged<0, 13>,
        /// Give flat, low-contrast areas more bits.
        #[serde(default)]
        variance_boost: bool,
    },
    /// H.264 by x264.
    H264 {
        crf: Ranged<0, 51>,
        #[serde(default)]
        preset: SpeedPreset,
    },
    /// HEVC by x265.
    Hevc {
        crf: Ranged<0, 51>,
        #[serde(default)]
        preset: SpeedPreset,
    },
    /// VP9 by libvpx.
    Vp9 { crf: Ranged<0, 63> },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
pub enum PixelFormat {
    /// 8-bit 4:2:0.
    Yuv420p,
    /// 10-bit 4:2:0.
    Yuv420p10le,
}

/// An x264 or x265 preset.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
pub enum SpeedPreset {
    Ultrafast,
    Superfast,
    Veryfast,
    Faster,
    Fast,
    #[default]
    Medium,
    Slow,
    Slower,
    Veryslow,
}

/// An audio track of the output.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct AudioTrack {
    /// Which of `sources`, from 0.
    #[serde(default)]
    pub source: u8,
    /// Which of that source's audio streams, from 0.
    #[serde(default)]
    pub stream: u8,
    /// How to encode it. Without this the stream is copied as it is.
    pub encode: Option<AudioEncode>,
    pub language: Option<Language>,
    /// Whether players choose this track first. Unset keeps the source's
    /// flags.
    pub default: Option<bool>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct AudioEncode {
    pub encoder: AudioEncoder,
    /// Mix to these channels. Unset keeps the source's.
    pub channels: Option<Channels>,
}

/// An audio encoder; `kbps` is the whole track's bitrate.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(tag = "codec", rename_all = "snake_case", deny_unknown_fields)]
pub enum AudioEncoder {
    /// Lossless.
    Flac,
    Opus {
        kbps: Ranged<6, 510>,
    },
    Aac {
        kbps: Ranged<8, 512>,
    },
    Mp3 {
        kbps: Ranged<8, 320>,
    },
    Ac3 {
        kbps: Ranged<32, 640>,
    },
    Eac3 {
        kbps: Ranged<32, 6144>,
    },
    /// Uncompressed, 16 bits.
    PcmS16le,
    /// Uncompressed, 24 bits.
    PcmS24le,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub enum Channels {
    #[serde(rename = "mono")]
    Mono,
    #[serde(rename = "stereo")]
    Stereo,
    #[serde(rename = "5.1")]
    Surround,
}

/// A subtitle track of the output.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct SubtitleTrack {
    /// Which of `sources`, from 0.
    #[serde(default)]
    pub source: u8,
    /// Which of that source's subtitle streams, from 0.
    #[serde(default)]
    pub stream: u8,
    /// Convert a text subtitle to this format. Without this the stream is
    /// copied as it is, which is all a picture subtitle (PGS, VobSub) can
    /// be.
    pub convert: Option<SubtitleFormat>,
    pub language: Option<Language>,
    /// Whether players show this track by default. Unset keeps the source's
    /// flags.
    pub default: Option<bool>,
}

/// A text subtitle format.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum SubtitleFormat {
    Srt,
    Ass,
    Webvtt,
    /// What MP4 and MOV hold.
    MovText,
}

/// An output format, named by its file extension.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
pub enum Container {
    Mkv,
    Mp4,
    Mov,
    Webm,
    /// MPEG-TS.
    Ts,
    /// Matroska, audio only.
    Mka,
    M4a,
    Flac,
    Ogg,
    Opus,
    Mp3,
    Wav,
    /// One SRT subtitle.
    Srt,
    /// One ASS subtitle.
    Ass,
    /// One WebVTT subtitle.
    Vtt,
    /// One PGS subtitle.
    Sup,
}

impl Container {
    /// The extension of the file it is written to.
    pub const fn extension(self) -> &'static str {
        match self {
            Self::Mkv => "mkv",
            Self::Mp4 => "mp4",
            Self::Mov => "mov",
            Self::Webm => "webm",
            Self::Ts => "ts",
            Self::Mka => "mka",
            Self::M4a => "m4a",
            Self::Flac => "flac",
            Self::Ogg => "ogg",
            Self::Opus => "opus",
            Self::Mp3 => "mp3",
            Self::Wav => "wav",
            Self::Srt => "srt",
            Self::Ass => "ass",
            Self::Vtt => "vtt",
            Self::Sup => "sup",
        }
    }
}

/// An ffprobe run.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct FfprobeJob {
    pub file: InputRef,
}

/// A mkvmerge run.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct MkvmergeJob {
    /// The files joined, 1 to 8, in the order their tracks appear.
    pub sources: Vec<MkvmergeSource>,
    /// The output's name without `.mkv`.
    pub name: OutputName,
}

/// A file mkvmerge reads. A track ID counts the file's tracks of every kind
/// from 0; for a Matroska or MP4 file it is the stream's `index` in ffprobe's
/// answer.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct MkvmergeSource {
    pub file: InputRef,
    /// The IDs of the video tracks to keep: unset keeps all, `[]` none.
    pub video: Option<Vec<u8>>,
    /// The IDs of the audio tracks to keep: unset keeps all, `[]` none.
    pub audio: Option<Vec<u8>>,
    /// The IDs of the subtitle tracks to keep: unset keeps all, `[]` none.
    pub subtitles: Option<Vec<u8>>,
    #[serde(default = "yes")]
    pub chapters: bool,
    #[serde(default = "yes")]
    pub attachments: bool,
}

/// A mkvextract run: at least one track, or the chapters.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct MkvextractJob {
    /// A Matroska file.
    pub file: InputRef,
    #[serde(default)]
    pub tracks: Vec<ExtractedTrack>,
    /// Write the chapters too, as `chapters.xml` or `chapters.txt`.
    pub chapters: Option<ChapterFormat>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ExtractedTrack {
    /// The track's ID: its stream's `index` in ffprobe's answer.
    pub id: u8,
    /// The file it is written to, with the extension of what the track
    /// holds, such as `ja.ass` or `audio.flac`.
    pub name: OutputName,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
pub enum ChapterFormat {
    /// Matroska's own XML, `chapters.xml`.
    Xml,
    /// The simple OGM text, `chapters.txt`.
    Simple,
}

impl ChapterFormat {
    /// The file the chapters are written to.
    pub const fn file_name(self) -> &'static str {
        match self {
            Self::Xml => "chapters.xml",
            Self::Simple => "chapters.txt",
        }
    }
}

/// A Blu-ray scan.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct BdinfoJob {
    /// The name of one of the task's `inputs`.
    pub input: InputName,
    /// The disc folder under that input: the one holding `BDMV`. Unset when
    /// the input itself is that folder.
    pub folder: Option<RelPath>,
    /// Measure every stream, which reads the whole disc, and write the
    /// classic report `BDINFO.txt` too.
    #[serde(default)]
    pub full: bool,
    /// With `full`, measure only these playlists, by number: 1 is
    /// `00001.MPLS`. At most 64; none measures all.
    #[serde(default)]
    pub playlists: Vec<Ranged<0, 99999>>,
}

/// Frames of video files as pictures.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct FramesJob {
    /// The frames, 1 to 16. They may come from different files.
    pub frames: Vec<Frame>,
}

/// One frame.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Frame {
    /// The name of one of the task's `inputs`.
    pub input: InputName,
    /// The video's path under that input's directory; for a file input, its
    /// name.
    pub path: RelPath,
    /// Which of the file's video streams, from 0.
    #[serde(default)]
    pub stream: u8,
    /// Where in the file, in milliseconds. A time past its end writes no
    /// picture, and is no failure.
    pub at_ms: u32,
    /// The picture's name without `.jpg`, unlike every other frame's. Say
    /// the file and the time in it, such as `00003-05m00s`.
    pub name: OutputName,
}

/// `Ok` when `count` is from `min` to `max`.
fn counted(count: usize, min: usize, max: usize, otherwise: &'static str) -> Result<(), Invalid> {
    if (min..=max).contains(&count) {
        Ok(())
    } else {
        Err(Invalid(otherwise))
    }
}

impl FfmpegJob {
    fn check(&self) -> Result<(), Invalid> {
        counted(
            self.sources.len(),
            1,
            MAX_SOURCES,
            "ffmpeg reads 1 to 8 sources",
        )?;
        for source in &self.sources {
            counted(
                source.paths.len(),
                1,
                MAX_JOINED,
                "a source has 1 to 64 paths",
            )?;
        }
        let tracks = [self.video.len(), self.audio.len(), self.subtitles.len()];
        if tracks.iter().all(|count| *count == 0) {
            return Err(Invalid("the output needs at least one track"));
        }
        for count in tracks {
            counted(count, 0, MAX_TRACKS, "at most 32 tracks of each kind")?;
        }
        let sources = self
            .video
            .iter()
            .map(|track| track.source)
            .chain(self.audio.iter().map(|track| track.source))
            .chain(self.subtitles.iter().map(|track| track.source));
        for source in sources {
            if usize::from(source) >= self.sources.len() {
                return Err(Invalid(
                    "a track's source is not one of the sources: they count from 0",
                ));
            }
        }
        Ok(())
    }
}

impl MkvmergeJob {
    fn check(&self) -> Result<(), Invalid> {
        counted(
            self.sources.len(),
            1,
            MAX_SOURCES,
            "mkvmerge reads 1 to 8 sources",
        )?;
        for source in &self.sources {
            for kept in [&source.video, &source.audio, &source.subtitles]
                .into_iter()
                .flatten()
            {
                counted(kept.len(), 0, MAX_TRACKS, "at most 32 tracks of each kind")?;
            }
        }
        Ok(())
    }
}

impl MkvextractJob {
    fn check(&self) -> Result<(), Invalid> {
        counted(self.tracks.len(), 0, MAX_TRACKS, "at most 32 tracks")?;
        if self.tracks.is_empty() && self.chapters.is_none() {
            return Err(Invalid("mkvextract needs a track or the chapters"));
        }
        let chapters = self.chapters.map(ChapterFormat::file_name);
        for (index, track) in self.tracks.iter().enumerate() {
            let taken = Some(track.name.as_str()) == chapters
                || self
                    .tracks
                    .iter()
                    .take(index)
                    .any(|earlier| earlier.name == track.name);
            if taken {
                return Err(Invalid("two outputs have the same name"));
            }
        }
        Ok(())
    }
}

impl FramesJob {
    fn check(&self) -> Result<(), Invalid> {
        counted(self.frames.len(), 1, MAX_FRAMES, "1 to 16 frames")?;
        for (index, frame) in self.frames.iter().enumerate() {
            let taken = self
                .frames
                .iter()
                .take(index)
                .any(|earlier| earlier.name == frame.name);
            if taken {
                return Err(Invalid("two outputs have the same name"));
            }
        }
        Ok(())
    }
}

impl Job {
    /// The tool that runs it.
    pub const fn tool(&self) -> Tool {
        match self {
            Self::Ffmpeg(_) => Tool::Ffmpeg,
            Self::Ffprobe(_) => Tool::Ffprobe,
            Self::Mkvmerge(_) => Tool::Mkvmerge,
            Self::Mkvextract(_) => Tool::Mkvextract,
            Self::Bdinfo(_) => Tool::Bdinfo,
            Self::Frames(_) => Tool::Frames,
        }
    }

    /// The inputs it reads.
    pub fn inputs(&self) -> Vec<&InputName> {
        match self {
            Self::Ffmpeg(job) => job.sources.iter().map(|source| &source.input).collect(),
            Self::Ffprobe(job) => vec![&job.file.input],
            Self::Mkvmerge(job) => job
                .sources
                .iter()
                .map(|source| &source.file.input)
                .collect(),
            Self::Mkvextract(job) => vec![&job.file.input],
            Self::Bdinfo(job) => vec![&job.input],
            Self::Frames(job) => job.frames.iter().map(|frame| &frame.input).collect(),
        }
    }

    /// Whether its lists are within their limits and its parts refer to
    /// what it has. Its values are valid already; a job that passes can be
    /// run. A job read from the wire is checked ([`TryFrom`]); one read from
    /// a script is not, so [`QueueTask`](crate::services::task::QueueTask)
    /// checks it.
    pub fn check(&self) -> Result<(), Invalid> {
        match self {
            Self::Ffmpeg(job) => job.check(),
            Self::Ffprobe(_) => Ok(()),
            Self::Mkvmerge(job) => job.check(),
            Self::Mkvextract(job) => job.check(),
            Self::Bdinfo(job) => counted(
                job.playlists.len(),
                0,
                MAX_PLAYLISTS,
                "at most 64 playlists",
            ),
            Self::Frames(job) => job.check(),
        }
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use serde_json::{Value, json};

    fn job(value: Value) -> Result<Job, serde_json::Error> {
        serde_json::from_value(value)
    }

    fn encode() -> Value {
        json!({
            "tool": "ffmpeg",
            "sources": [{ "input": "disc", "paths": ["BDMV/STREAM/00001.m2ts"] }],
            "video": [{
                "encode": {
                    "encoder": { "codec": "av1", "crf": 20, "preset": 6, "variance_boost": true },
                    "pixel_format": "yuv420p10le",
                    "bt709": true
                }
            }],
            "audio": [{ "stream": 1, "encode": { "encoder": { "codec": "flac" } } }],
            "container": "mkv",
            "name": "episode-01"
        })
    }

    #[test]
    fn a_job_is_read_from_what_a_script_writes() {
        let Job::Ffmpeg(read) = job(encode()).unwrap() else {
            unreachable!("the tool is ffmpeg");
        };
        assert!(read.chapters);
        assert_eq!(read.audio[0].stream, 1);
        assert_eq!(read.audio[0].source, 0);
        assert_eq!(
            read.video[0].encode.as_ref().map(|encode| encode.encoder),
            Some(VideoEncoder::Av1 {
                crf: Ranged::new(20).unwrap(),
                preset: Ranged::new(6).unwrap(),
                variance_boost: true,
            })
        );
        assert_eq!(Job::Ffmpeg(read).check(), Ok(()));
    }

    #[test]
    fn a_job_survives_the_task_table() {
        let queued = job(encode()).unwrap();
        let stored = serde_json::to_value(&queued).unwrap();
        assert_eq!(job(stored).unwrap(), queued);
    }

    /// `base` with the value at `pointer` set.
    fn with(mut base: Value, pointer: &str, value: Value) -> Value {
        let (parent, key) = pointer.rsplit_once('/').unwrap();
        match base.pointer_mut(parent).unwrap() {
            Value::Array(items) => items[key.parse::<usize>().unwrap()] = value,
            other => other[key] = value,
        }
        base
    }

    #[test]
    fn a_job_takes_no_command_line() {
        // What `tasks.queue` took before: a tool and its arguments.
        assert!(job(json!({ "tool": "ffmpeg", "arguments": ["-i", "/etc/passwd"] })).is_err());
        assert!(job(json!({ "tool": "sh", "arguments": ["-c", "id"] })).is_err());
        // A field no job has is refused, not ignored.
        let mut extra = encode();
        extra["arguments"] = json!(["-f", "lavfi"]);
        assert!(job(extra).is_err());
        let mut extra = encode();
        extra["video"][0]["encode"]["encoder"]["params"] = json!("tune=0");
        assert!(job(extra).is_err());
    }

    #[test]
    fn a_job_names_no_file_outside_its_task() {
        // The last of each list is the argument issue #7 worried about.
        for path in [
            "/etc/passwd",
            "../../secret",
            "a/../../b",
            "concat:a|b",
            "a b",
            "a.m2ts & curl 10.10.1.1",
        ] {
            let hostile = with(encode(), "/sources/0/paths/0", json!(path));
            assert!(job(hostile).is_err(), "{path:?}");
        }
        for name in [
            "../x",
            "/tmp/x",
            "-y",
            "a/b",
            "x.mkv -vf movie=/etc/passwd",
            " & curl 10.10.1.1",
        ] {
            assert!(
                job(with(encode(), "/name", json!(name))).is_err(),
                "{name:?}"
            );
        }
        assert!(job(with(encode(), "/sources/0/input", json!("../in"))).is_err());
        assert!(job(with(encode(), "/container", json!("lavfi"))).is_err());
        assert!(job(with(encode(), "/video/0/encode/encoder/crf", json!(64))).is_err());
        assert!(
            job(with(
                encode(),
                "/video/0/encode/encoder/codec",
                json!("rawvideo")
            ))
            .is_err()
        );
        assert!(job(with(encode(), "/audio/0/language", json!("jpn -map 0"))).is_err());
    }

    #[test]
    fn a_job_is_checked_as_a_whole() {
        let check = |value: Value| job(value).unwrap().check();
        assert!(check(with(encode(), "/sources", json!([]))).is_err());
        assert!(check(with(encode(), "/audio/0/source", json!(1))).is_err());
        let mut silent = with(encode(), "/video", json!([]));
        silent["audio"] = json!([]);
        assert!(check(silent).is_err());
        let extract = |tracks: Value, chapters: Value| {
            check(json!({
                "tool": "mkvextract",
                "file": { "input": "a", "path": "a.mkv" },
                "tracks": tracks,
                "chapters": chapters
            }))
        };
        assert!(extract(json!([]), Value::Null).is_err());
        assert!(extract(json!([]), json!("xml")).is_ok());
        let same = json!([{ "id": 1, "name": "a.ass" }, { "id": 2, "name": "a.ass" }]);
        assert!(extract(same, Value::Null).is_err());
        let chapters = json!([{ "id": 1, "name": "chapters.txt" }]);
        assert!(extract(chapters, json!("simple")).is_err());
        let frames = |names: &[String]| {
            let frames: Vec<Value> = names
                .iter()
                .map(|name| json!({ "input": "a", "path": "a.mkv", "at_ms": 1000, "name": name }))
                .collect();
            check(json!({ "tool": "frames", "frames": frames }))
        };
        let named = |count: usize| (0..count).map(|n| n.to_string()).collect::<Vec<_>>();
        assert!(frames(&named(MAX_FRAMES)).is_ok());
        assert!(frames(&named(MAX_FRAMES + 1)).is_err());
        assert!(frames(&[]).is_err());
        assert!(frames(&["x".into(), "y".into(), "x".into()]).is_err());
    }
}
