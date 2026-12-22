//! The model's types to and from their protobuf messages. Reading a job
//! from its message checks it as a script's is checked: a runner never
//! holds a [`Job`] the server could not have queued.

use super::Failure;
use super::job::{
    AudioEncode, AudioEncoder, AudioTrack, BdinfoJob, Channels, ChapterFormat, Container,
    ExtractedTrack, FfmpegJob, FfmpegSource, FfprobeJob, Frame, FramesJob, InputRef, Job,
    MkvextractJob, MkvmergeJob, MkvmergeSource, PixelFormat, SpeedPreset, SubtitleFormat,
    SubtitleTrack, VideoEncode, VideoEncoder, VideoTrack,
};
use super::value::{InputName, Invalid, Language, OutputName, Ranged, RelPath};
use app_protobuf::ai_background_task::api as pb;

const MISSING: Invalid = Invalid("the job lacks a part it needs");
const UNKNOWN: Invalid = Invalid("the job makes a choice this version does not know");
const TOO_LARGE: Invalid = Invalid("a number is outside its range");

/// The choice an enum field of a message states.
fn choice<Wire, Choice>(field: i32) -> Result<Choice, Invalid>
where
    Wire: TryFrom<i32>,
    Choice: TryFrom<Wire, Error = Invalid>,
{
    Wire::try_from(field)
        .map_err(|_| UNKNOWN)
        .and_then(Choice::try_from)
}

/// A count or an index, which the model keeps in a byte.
fn small(value: u32) -> Result<u8, Invalid> {
    u8::try_from(value).map_err(|_| TOO_LARGE)
}

fn language(code: Option<String>) -> Result<Option<Language>, Invalid> {
    code.map(Language::new).transpose()
}

impl From<Container> for pb::Container {
    fn from(container: Container) -> Self {
        match container {
            Container::Mkv => Self::Mkv,
            Container::Mp4 => Self::Mp4,
            Container::Mov => Self::Mov,
            Container::Webm => Self::Webm,
            Container::Ts => Self::Ts,
            Container::Mka => Self::Mka,
            Container::M4a => Self::M4a,
            Container::Flac => Self::Flac,
            Container::Ogg => Self::Ogg,
            Container::Opus => Self::Opus,
            Container::Mp3 => Self::Mp3,
            Container::Wav => Self::Wav,
            Container::Srt => Self::Srt,
            Container::Ass => Self::Ass,
            Container::Vtt => Self::Vtt,
            Container::Sup => Self::Sup,
        }
    }
}

impl TryFrom<pb::Container> for Container {
    type Error = Invalid;

    fn try_from(container: pb::Container) -> Result<Self, Invalid> {
        match container {
            pb::Container::Unspecified => Err(MISSING),
            pb::Container::Mkv => Ok(Self::Mkv),
            pb::Container::Mp4 => Ok(Self::Mp4),
            pb::Container::Mov => Ok(Self::Mov),
            pb::Container::Webm => Ok(Self::Webm),
            pb::Container::Ts => Ok(Self::Ts),
            pb::Container::Mka => Ok(Self::Mka),
            pb::Container::M4a => Ok(Self::M4a),
            pb::Container::Flac => Ok(Self::Flac),
            pb::Container::Ogg => Ok(Self::Ogg),
            pb::Container::Opus => Ok(Self::Opus),
            pb::Container::Mp3 => Ok(Self::Mp3),
            pb::Container::Wav => Ok(Self::Wav),
            pb::Container::Srt => Ok(Self::Srt),
            pb::Container::Ass => Ok(Self::Ass),
            pb::Container::Vtt => Ok(Self::Vtt),
            pb::Container::Sup => Ok(Self::Sup),
        }
    }
}

impl From<PixelFormat> for pb::PixelFormat {
    fn from(format: PixelFormat) -> Self {
        match format {
            PixelFormat::Yuv420p => Self::Yuv420p,
            PixelFormat::Yuv420p10le => Self::Yuv420p10le,
        }
    }
}

impl TryFrom<pb::PixelFormat> for PixelFormat {
    type Error = Invalid;

    fn try_from(format: pb::PixelFormat) -> Result<Self, Invalid> {
        match format {
            pb::PixelFormat::Unspecified => Err(MISSING),
            pb::PixelFormat::Yuv420p => Ok(Self::Yuv420p),
            pb::PixelFormat::Yuv420p10le => Ok(Self::Yuv420p10le),
        }
    }
}

impl From<SpeedPreset> for pb::SpeedPreset {
    fn from(preset: SpeedPreset) -> Self {
        match preset {
            SpeedPreset::Ultrafast => Self::Ultrafast,
            SpeedPreset::Superfast => Self::Superfast,
            SpeedPreset::Veryfast => Self::Veryfast,
            SpeedPreset::Faster => Self::Faster,
            SpeedPreset::Fast => Self::Fast,
            SpeedPreset::Medium => Self::Medium,
            SpeedPreset::Slow => Self::Slow,
            SpeedPreset::Slower => Self::Slower,
            SpeedPreset::Veryslow => Self::Veryslow,
        }
    }
}

impl TryFrom<pb::SpeedPreset> for SpeedPreset {
    type Error = Invalid;

    fn try_from(preset: pb::SpeedPreset) -> Result<Self, Invalid> {
        match preset {
            pb::SpeedPreset::Unspecified => Err(MISSING),
            pb::SpeedPreset::Ultrafast => Ok(Self::Ultrafast),
            pb::SpeedPreset::Superfast => Ok(Self::Superfast),
            pb::SpeedPreset::Veryfast => Ok(Self::Veryfast),
            pb::SpeedPreset::Faster => Ok(Self::Faster),
            pb::SpeedPreset::Fast => Ok(Self::Fast),
            pb::SpeedPreset::Medium => Ok(Self::Medium),
            pb::SpeedPreset::Slow => Ok(Self::Slow),
            pb::SpeedPreset::Slower => Ok(Self::Slower),
            pb::SpeedPreset::Veryslow => Ok(Self::Veryslow),
        }
    }
}

impl From<Channels> for pb::Channels {
    fn from(channels: Channels) -> Self {
        match channels {
            Channels::Mono => Self::Mono,
            Channels::Stereo => Self::Stereo,
            Channels::Surround => Self::Surround,
        }
    }
}

impl TryFrom<pb::Channels> for Channels {
    type Error = Invalid;

    fn try_from(channels: pb::Channels) -> Result<Self, Invalid> {
        match channels {
            pb::Channels::Unspecified => Err(MISSING),
            pb::Channels::Mono => Ok(Self::Mono),
            pb::Channels::Stereo => Ok(Self::Stereo),
            pb::Channels::Surround => Ok(Self::Surround),
        }
    }
}

impl From<SubtitleFormat> for pb::SubtitleFormat {
    fn from(format: SubtitleFormat) -> Self {
        match format {
            SubtitleFormat::Srt => Self::Srt,
            SubtitleFormat::Ass => Self::Ass,
            SubtitleFormat::Webvtt => Self::Webvtt,
            SubtitleFormat::MovText => Self::MovText,
        }
    }
}

impl TryFrom<pb::SubtitleFormat> for SubtitleFormat {
    type Error = Invalid;

    fn try_from(format: pb::SubtitleFormat) -> Result<Self, Invalid> {
        match format {
            pb::SubtitleFormat::Unspecified => Err(MISSING),
            pb::SubtitleFormat::Srt => Ok(Self::Srt),
            pb::SubtitleFormat::Ass => Ok(Self::Ass),
            pb::SubtitleFormat::Webvtt => Ok(Self::Webvtt),
            pb::SubtitleFormat::MovText => Ok(Self::MovText),
        }
    }
}

impl From<ChapterFormat> for pb::ChapterFormat {
    fn from(format: ChapterFormat) -> Self {
        match format {
            ChapterFormat::Xml => Self::Xml,
            ChapterFormat::Simple => Self::Simple,
        }
    }
}

impl TryFrom<pb::ChapterFormat> for ChapterFormat {
    type Error = Invalid;

    fn try_from(format: pb::ChapterFormat) -> Result<Self, Invalid> {
        match format {
            pb::ChapterFormat::Unspecified => Err(MISSING),
            pb::ChapterFormat::Xml => Ok(Self::Xml),
            pb::ChapterFormat::Simple => Ok(Self::Simple),
        }
    }
}

impl From<InputRef> for pb::InputRef {
    fn from(file: InputRef) -> Self {
        Self {
            input: file.input.into(),
            path: file.path.into(),
        }
    }
}

impl TryFrom<pb::InputRef> for InputRef {
    type Error = Invalid;

    fn try_from(file: pb::InputRef) -> Result<Self, Invalid> {
        Ok(Self {
            input: InputName::new(file.input)?,
            path: RelPath::new(file.path)?,
        })
    }
}

impl From<VideoEncoder> for pb::video_encode::Encoder {
    fn from(encoder: VideoEncoder) -> Self {
        match encoder {
            VideoEncoder::Av1 {
                crf,
                preset,
                variance_boost,
            } => Self::Av1(pb::Av1 {
                crf: crf.get(),
                preset: preset.get(),
                variance_boost,
            }),
            VideoEncoder::H264 { crf, preset } => Self::H264(pb::X26x {
                crf: crf.get(),
                preset: pb::SpeedPreset::from(preset).into(),
            }),
            VideoEncoder::Hevc { crf, preset } => Self::Hevc(pb::X26x {
                crf: crf.get(),
                preset: pb::SpeedPreset::from(preset).into(),
            }),
            VideoEncoder::Vp9 { crf } => Self::Vp9(pb::Vp9 { crf: crf.get() }),
        }
    }
}

impl TryFrom<pb::video_encode::Encoder> for VideoEncoder {
    type Error = Invalid;

    fn try_from(encoder: pb::video_encode::Encoder) -> Result<Self, Invalid> {
        use pb::video_encode::Encoder;
        Ok(match encoder {
            Encoder::Av1(av1) => Self::Av1 {
                crf: Ranged::new(av1.crf)?,
                preset: Ranged::new(av1.preset)?,
                variance_boost: av1.variance_boost,
            },
            Encoder::H264(x264) => Self::H264 {
                crf: Ranged::new(x264.crf)?,
                preset: choice::<pb::SpeedPreset, _>(x264.preset)?,
            },
            Encoder::Hevc(x265) => Self::Hevc {
                crf: Ranged::new(x265.crf)?,
                preset: choice::<pb::SpeedPreset, _>(x265.preset)?,
            },
            Encoder::Vp9(vp9) => Self::Vp9 {
                crf: Ranged::new(vp9.crf)?,
            },
        })
    }
}

impl From<VideoTrack> for pb::VideoTrack {
    fn from(track: VideoTrack) -> Self {
        Self {
            source: track.source.into(),
            stream: track.stream.into(),
            encode: track.encode.map(|encode| pb::VideoEncode {
                encoder: Some(encode.encoder.into()),
                pixel_format: encode
                    .pixel_format
                    .map(|format| pb::PixelFormat::from(format).into()),
                height: encode.height.map(Ranged::get),
                bt709: encode.bt709,
            }),
            language: track.language.map(String::from),
            is_default: track.default,
        }
    }
}

impl TryFrom<pb::VideoTrack> for VideoTrack {
    type Error = Invalid;

    fn try_from(track: pb::VideoTrack) -> Result<Self, Invalid> {
        let encode = match track.encode {
            Some(encode) => Some(VideoEncode {
                encoder: encode.encoder.ok_or(MISSING)?.try_into()?,
                pixel_format: encode
                    .pixel_format
                    .map(choice::<pb::PixelFormat, _>)
                    .transpose()?,
                height: encode.height.map(Ranged::new).transpose()?,
                bt709: encode.bt709,
            }),
            None => None,
        };
        Ok(Self {
            source: small(track.source)?,
            stream: small(track.stream)?,
            encode,
            language: language(track.language)?,
            default: track.is_default,
        })
    }
}

impl From<AudioEncoder> for pb::audio_encode::Encoder {
    fn from(encoder: AudioEncoder) -> Self {
        match encoder {
            AudioEncoder::Flac => Self::Flac(()),
            AudioEncoder::Opus { kbps } => Self::Opus(kbps.get()),
            AudioEncoder::Aac { kbps } => Self::Aac(kbps.get()),
            AudioEncoder::Mp3 { kbps } => Self::Mp3(kbps.get()),
            AudioEncoder::Ac3 { kbps } => Self::Ac3(kbps.get()),
            AudioEncoder::Eac3 { kbps } => Self::Eac3(kbps.get()),
            AudioEncoder::PcmS16le => Self::PcmS16le(()),
            AudioEncoder::PcmS24le => Self::PcmS24le(()),
        }
    }
}

impl TryFrom<pb::audio_encode::Encoder> for AudioEncoder {
    type Error = Invalid;

    fn try_from(encoder: pb::audio_encode::Encoder) -> Result<Self, Invalid> {
        use pb::audio_encode::Encoder;
        Ok(match encoder {
            Encoder::Flac(()) => Self::Flac,
            Encoder::Opus(kbps) => Self::Opus {
                kbps: Ranged::new(kbps)?,
            },
            Encoder::Aac(kbps) => Self::Aac {
                kbps: Ranged::new(kbps)?,
            },
            Encoder::Mp3(kbps) => Self::Mp3 {
                kbps: Ranged::new(kbps)?,
            },
            Encoder::Ac3(kbps) => Self::Ac3 {
                kbps: Ranged::new(kbps)?,
            },
            Encoder::Eac3(kbps) => Self::Eac3 {
                kbps: Ranged::new(kbps)?,
            },
            Encoder::PcmS16le(()) => Self::PcmS16le,
            Encoder::PcmS24le(()) => Self::PcmS24le,
        })
    }
}

impl From<AudioTrack> for pb::AudioTrack {
    fn from(track: AudioTrack) -> Self {
        Self {
            source: track.source.into(),
            stream: track.stream.into(),
            encode: track.encode.map(|encode| pb::AudioEncode {
                encoder: Some(encode.encoder.into()),
                channels: encode
                    .channels
                    .map(|channels| pb::Channels::from(channels).into()),
            }),
            language: track.language.map(String::from),
            is_default: track.default,
        }
    }
}

impl TryFrom<pb::AudioTrack> for AudioTrack {
    type Error = Invalid;

    fn try_from(track: pb::AudioTrack) -> Result<Self, Invalid> {
        let encode = match track.encode {
            Some(encode) => Some(AudioEncode {
                encoder: encode.encoder.ok_or(MISSING)?.try_into()?,
                channels: encode.channels.map(choice::<pb::Channels, _>).transpose()?,
            }),
            None => None,
        };
        Ok(Self {
            source: small(track.source)?,
            stream: small(track.stream)?,
            encode,
            language: language(track.language)?,
            default: track.is_default,
        })
    }
}

impl From<SubtitleTrack> for pb::SubtitleTrack {
    fn from(track: SubtitleTrack) -> Self {
        Self {
            source: track.source.into(),
            stream: track.stream.into(),
            convert: track
                .convert
                .map(|format| pb::SubtitleFormat::from(format).into()),
            language: track.language.map(String::from),
            is_default: track.default,
        }
    }
}

impl TryFrom<pb::SubtitleTrack> for SubtitleTrack {
    type Error = Invalid;

    fn try_from(track: pb::SubtitleTrack) -> Result<Self, Invalid> {
        Ok(Self {
            source: small(track.source)?,
            stream: small(track.stream)?,
            convert: track
                .convert
                .map(choice::<pb::SubtitleFormat, _>)
                .transpose()?,
            language: language(track.language)?,
            default: track.is_default,
        })
    }
}

impl From<FfmpegJob> for pb::FfmpegJob {
    fn from(job: FfmpegJob) -> Self {
        Self {
            sources: job
                .sources
                .into_iter()
                .map(|source| pb::FfmpegSource {
                    input: source.input.into(),
                    paths: source.paths.into_iter().map(String::from).collect(),
                })
                .collect(),
            video: job.video.into_iter().map(Into::into).collect(),
            audio: job.audio.into_iter().map(Into::into).collect(),
            subtitles: job.subtitles.into_iter().map(Into::into).collect(),
            chapters: job.chapters,
            attachments: job.attachments,
            start_ms: job.start_ms,
            duration_ms: job.duration_ms,
            container: pb::Container::from(job.container).into(),
            name: job.name.into(),
        }
    }
}

impl TryFrom<pb::FfmpegJob> for FfmpegJob {
    type Error = Invalid;

    fn try_from(job: pb::FfmpegJob) -> Result<Self, Invalid> {
        let mut sources = Vec::with_capacity(job.sources.len());
        for source in job.sources {
            sources.push(FfmpegSource {
                input: InputName::new(source.input)?,
                paths: source
                    .paths
                    .into_iter()
                    .map(RelPath::new)
                    .collect::<Result<_, _>>()?,
            });
        }
        Ok(Self {
            sources,
            video: job
                .video
                .into_iter()
                .map(VideoTrack::try_from)
                .collect::<Result<_, _>>()?,
            audio: job
                .audio
                .into_iter()
                .map(AudioTrack::try_from)
                .collect::<Result<_, _>>()?,
            subtitles: job
                .subtitles
                .into_iter()
                .map(SubtitleTrack::try_from)
                .collect::<Result<_, _>>()?,
            chapters: job.chapters,
            attachments: job.attachments,
            start_ms: job.start_ms,
            duration_ms: job.duration_ms,
            container: choice::<pb::Container, _>(job.container)?,
            name: OutputName::new(job.name)?,
        })
    }
}

fn track_ids(kept: Option<Vec<u8>>) -> Option<pb::TrackIds> {
    kept.map(|ids| pb::TrackIds {
        ids: ids.into_iter().map(u32::from).collect(),
    })
}

fn kept_tracks(kept: Option<pb::TrackIds>) -> Result<Option<Vec<u8>>, Invalid> {
    kept.map(|kept| kept.ids.into_iter().map(small).collect())
        .transpose()
}

impl From<MkvmergeJob> for pb::MkvmergeJob {
    fn from(job: MkvmergeJob) -> Self {
        Self {
            sources: job
                .sources
                .into_iter()
                .map(|source| pb::MkvmergeSource {
                    file: Some(source.file.into()),
                    video: track_ids(source.video),
                    audio: track_ids(source.audio),
                    subtitles: track_ids(source.subtitles),
                    chapters: source.chapters,
                    attachments: source.attachments,
                })
                .collect(),
            name: job.name.into(),
        }
    }
}

impl TryFrom<pb::MkvmergeJob> for MkvmergeJob {
    type Error = Invalid;

    fn try_from(job: pb::MkvmergeJob) -> Result<Self, Invalid> {
        let mut sources = Vec::with_capacity(job.sources.len());
        for source in job.sources {
            sources.push(MkvmergeSource {
                file: source.file.ok_or(MISSING)?.try_into()?,
                video: kept_tracks(source.video)?,
                audio: kept_tracks(source.audio)?,
                subtitles: kept_tracks(source.subtitles)?,
                chapters: source.chapters,
                attachments: source.attachments,
            });
        }
        Ok(Self {
            sources,
            name: OutputName::new(job.name)?,
        })
    }
}

impl From<MkvextractJob> for pb::MkvextractJob {
    fn from(job: MkvextractJob) -> Self {
        Self {
            file: Some(job.file.into()),
            tracks: job
                .tracks
                .into_iter()
                .map(|track| pb::ExtractedTrack {
                    id: track.id.into(),
                    name: track.name.into(),
                })
                .collect(),
            chapters: job
                .chapters
                .map(|format| pb::ChapterFormat::from(format).into()),
        }
    }
}

impl TryFrom<pb::MkvextractJob> for MkvextractJob {
    type Error = Invalid;

    fn try_from(job: pb::MkvextractJob) -> Result<Self, Invalid> {
        let mut tracks = Vec::with_capacity(job.tracks.len());
        for track in job.tracks {
            tracks.push(ExtractedTrack {
                id: small(track.id)?,
                name: OutputName::new(track.name)?,
            });
        }
        Ok(Self {
            file: job.file.ok_or(MISSING)?.try_into()?,
            tracks,
            chapters: job
                .chapters
                .map(choice::<pb::ChapterFormat, _>)
                .transpose()?,
        })
    }
}

impl From<BdinfoJob> for pb::BdinfoJob {
    fn from(job: BdinfoJob) -> Self {
        Self {
            input: job.input.into(),
            folder: job.folder.map(String::from),
            full: job.full,
            playlists: job.playlists.into_iter().map(Ranged::get).collect(),
        }
    }
}

impl TryFrom<pb::BdinfoJob> for BdinfoJob {
    type Error = Invalid;

    fn try_from(job: pb::BdinfoJob) -> Result<Self, Invalid> {
        Ok(Self {
            input: InputName::new(job.input)?,
            folder: job.folder.map(RelPath::new).transpose()?,
            full: job.full,
            playlists: job
                .playlists
                .into_iter()
                .map(Ranged::new)
                .collect::<Result<_, _>>()?,
        })
    }
}

impl From<FramesJob> for pb::FramesJob {
    fn from(job: FramesJob) -> Self {
        Self {
            frames: job
                .frames
                .into_iter()
                .map(|frame| pb::Frame {
                    file: Some(pb::InputRef {
                        input: frame.input.into(),
                        path: frame.path.into(),
                    }),
                    stream: frame.stream.into(),
                    at_ms: frame.at_ms,
                    name: frame.name.into(),
                })
                .collect(),
        }
    }
}

impl TryFrom<pb::FramesJob> for FramesJob {
    type Error = Invalid;

    fn try_from(job: pb::FramesJob) -> Result<Self, Invalid> {
        let mut frames = Vec::with_capacity(job.frames.len());
        for frame in job.frames {
            let InputRef { input, path } = frame.file.ok_or(MISSING)?.try_into()?;
            frames.push(Frame {
                input,
                path,
                stream: small(frame.stream)?,
                at_ms: frame.at_ms,
                name: OutputName::new(frame.name)?,
            });
        }
        Ok(Self { frames })
    }
}

impl From<Job> for pb::Job {
    fn from(job: Job) -> Self {
        use pb::job::Job as Wire;
        Self {
            job: Some(match job {
                Job::Ffmpeg(job) => Wire::Ffmpeg(job.into()),
                Job::Ffprobe(job) => Wire::Ffprobe(pb::FfprobeJob {
                    file: Some(job.file.into()),
                }),
                Job::Mkvmerge(job) => Wire::Mkvmerge(job.into()),
                Job::Mkvextract(job) => Wire::Mkvextract(job.into()),
                Job::Bdinfo(job) => Wire::Bdinfo(job.into()),
                Job::Frames(job) => Wire::Frames(job.into()),
            }),
        }
    }
}

/// The job a message states, [checked](Job::check).
impl TryFrom<pb::Job> for Job {
    type Error = Invalid;

    fn try_from(job: pb::Job) -> Result<Self, Invalid> {
        use pb::job::Job as Wire;
        let job = match job.job.ok_or(MISSING)? {
            Wire::Ffmpeg(job) => Self::Ffmpeg(job.try_into()?),
            Wire::Ffprobe(job) => Self::Ffprobe(FfprobeJob {
                file: job.file.ok_or(MISSING)?.try_into()?,
            }),
            Wire::Mkvmerge(job) => Self::Mkvmerge(job.try_into()?),
            Wire::Mkvextract(job) => Self::Mkvextract(job.try_into()?),
            Wire::Bdinfo(job) => Self::Bdinfo(job.try_into()?),
            Wire::Frames(job) => Self::Frames(job.try_into()?),
        };
        job.check()?;
        Ok(job)
    }
}

/// A runner's failure; [`Failure::RunnerLost`] has none: only the server
/// decides it.
impl TryFrom<Failure> for pb::Failure {
    type Error = ();

    fn try_from(failure: Failure) -> Result<Self, ()> {
        match failure {
            Failure::ToolExit => Ok(Self::ToolExit),
            Failure::ToolMissing => Ok(Self::ToolMissing),
            Failure::Input => Ok(Self::Input),
            Failure::OutputName => Ok(Self::OutputName),
            Failure::OutputUpload => Ok(Self::OutputUpload),
            Failure::Sandbox => Ok(Self::Sandbox),
            Failure::StorageLimit => Ok(Self::StorageLimit),
            Failure::OutputTaken => Ok(Self::OutputTaken),
            Failure::Job => Ok(Self::Job),
            Failure::RunnerLost => Err(()),
        }
    }
}

impl TryFrom<pb::Failure> for Failure {
    type Error = ();

    fn try_from(failure: pb::Failure) -> Result<Self, ()> {
        match failure {
            pb::Failure::Unspecified => Err(()),
            pb::Failure::ToolExit => Ok(Self::ToolExit),
            pb::Failure::ToolMissing => Ok(Self::ToolMissing),
            pb::Failure::Input => Ok(Self::Input),
            pb::Failure::OutputName => Ok(Self::OutputName),
            pb::Failure::OutputUpload => Ok(Self::OutputUpload),
            pb::Failure::Sandbox => Ok(Self::Sandbox),
            pb::Failure::StorageLimit => Ok(Self::StorageLimit),
            pb::Failure::OutputTaken => Ok(Self::OutputTaken),
            pb::Failure::Job => Ok(Self::Job),
        }
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use serde_json::json;

    fn job(value: serde_json::Value) -> Job {
        serde_json::from_value(value).unwrap()
    }

    /// One job of every tool, making every choice a job has between them.
    fn jobs() -> Vec<Job> {
        let containers = [
            "mkv", "mp4", "mov", "webm", "ts", "mka", "m4a", "flac", "ogg", "opus", "mp3", "wav",
            "srt", "ass", "vtt", "sup",
        ];
        let presets = [
            "ultrafast",
            "superfast",
            "veryfast",
            "faster",
            "fast",
            "medium",
            "slow",
            "slower",
            "veryslow",
        ];
        let mut jobs: Vec<Job> = containers
            .into_iter()
            .map(|container| {
                job(json!({
                    "tool": "ffmpeg",
                    "sources": [{ "input": "a", "paths": ["a.mkv"] }],
                    "audio": [{}],
                    "container": container,
                    "name": "a"
                }))
            })
            .collect();
        for preset in presets {
            jobs.push(job(json!({
                "tool": "ffmpeg",
                "sources": [{ "input": "a", "paths": ["a.mkv"] }],
                "video": [{ "encode": { "encoder": { "codec": "h264", "crf": 18, "preset": preset } } }],
                "container": "mp4",
                "name": "a"
            })));
        }
        jobs.push(job(json!({
            "tool": "ffmpeg",
            "sources": [
                { "input": "disc", "paths": ["BDMV/STREAM/00001.m2ts", "BDMV/STREAM/00002.m2ts"] },
                { "input": "subs", "paths": ["ja.ass"] }
            ],
            "video": [
                { "encode": {
                    "encoder": { "codec": "av1", "crf": 20, "preset": 6, "variance_boost": true },
                    "pixel_format": "yuv420p10le", "height": 720, "bt709": true
                }, "default": true },
                { "stream": 1, "encode": { "encoder": { "codec": "hevc", "crf": 22 }, "pixel_format": "yuv420p" } },
                { "stream": 2, "encode": { "encoder": { "codec": "vp9", "crf": 30 } } },
                { "stream": 3 }
            ],
            "audio": [
                { "stream": 1, "encode": { "encoder": { "codec": "flac" } }, "language": "jpn", "default": true },
                { "encode": { "encoder": { "codec": "opus", "kbps": 160 }, "channels": "stereo" }, "default": false },
                { "encode": { "encoder": { "codec": "aac", "kbps": 192 }, "channels": "mono" } },
                { "encode": { "encoder": { "codec": "mp3", "kbps": 320 }, "channels": "5.1" } },
                { "encode": { "encoder": { "codec": "ac3", "kbps": 640 } } },
                { "encode": { "encoder": { "codec": "eac3", "kbps": 768 } } },
                { "encode": { "encoder": { "codec": "pcm_s16le" } } },
                { "encode": { "encoder": { "codec": "pcm_s24le" } } }
            ],
            "subtitles": [
                { "source": 1, "convert": "srt", "language": "ja" },
                { "source": 1, "convert": "ass" },
                { "source": 1, "convert": "webvtt" },
                { "source": 1, "convert": "mov_text" },
                { "stream": 4 }
            ],
            "chapters": false,
            "attachments": true,
            "start_ms": 1500,
            "duration_ms": 60000,
            "container": "mkv",
            "name": "film"
        })));
        jobs.push(job(
            json!({ "tool": "ffprobe", "file": { "input": "a", "path": "a.mkv" } }),
        ));
        jobs.push(job(json!({
            "tool": "mkvmerge",
            "sources": [
                { "file": { "input": "a", "path": "a.mkv" }, "audio": [1, 2], "subtitles": [] },
                { "file": { "input": "b", "path": "b.ass" }, "video": [], "chapters": false, "attachments": false }
            ],
            "name": "joined"
        })));
        for chapters in ["xml", "simple"] {
            jobs.push(job(json!({
                "tool": "mkvextract",
                "file": { "input": "a", "path": "a.mkv" },
                "tracks": [{ "id": 2, "name": "ja.ass" }],
                "chapters": chapters
            })));
        }
        jobs.push(job(json!({
            "tool": "bdinfo", "input": "disc", "folder": "DISC_1", "full": true, "playlists": [1, 800]
        })));
        jobs.push(job(json!({ "tool": "bdinfo", "input": "disc" })));
        jobs.push(job(json!({
            "tool": "frames",
            "frames": [
                { "input": "a", "path": "a.mkv", "at_ms": 0, "name": "start" },
                { "input": "b", "path": "x/b.mkv", "stream": 1, "at_ms": 90000, "name": "b-01m30s" }
            ]
        })));
        jobs
    }

    #[test]
    fn a_job_reaches_the_runner_as_it_was_queued() {
        for job in jobs() {
            assert_eq!(Job::try_from(pb::Job::from(job.clone())), Ok(job));
        }
    }

    fn probe(input: &str, path: &str) -> pb::Job {
        pb::Job {
            job: Some(pb::job::Job::Ffprobe(pb::FfprobeJob {
                file: Some(pb::InputRef {
                    input: input.into(),
                    path: path.into(),
                }),
            })),
        }
    }

    #[test]
    fn the_runner_takes_no_job_a_script_could_not_queue() {
        assert!(Job::try_from(probe("a", "a.mkv")).is_ok());
        assert!(Job::try_from(pb::Job { job: None }).is_err());
        for (input, path) in [
            ("a", "/etc/passwd"),
            ("a", "../b/a.mkv"),
            ("..", "a.mkv"),
            ("a/b", "a.mkv"),
            ("a", ""),
        ] {
            let taken = Job::try_from(probe(input, path));
            assert!(taken.is_err(), "{input:?} {path:?}");
        }
        let encode = |change: fn(&mut pb::FfmpegJob)| {
            let mut job = pb::FfmpegJob {
                sources: vec![pb::FfmpegSource {
                    input: "a".into(),
                    paths: vec!["a.mkv".into()],
                }],
                video: vec![pb::VideoTrack {
                    encode: Some(pb::VideoEncode {
                        encoder: Some(pb::video_encode::Encoder::Vp9(pb::Vp9 { crf: 30 })),
                        ..Default::default()
                    }),
                    ..Default::default()
                }],
                container: pb::Container::Webm.into(),
                name: "a".into(),
                ..Default::default()
            };
            change(&mut job);
            Job::try_from(pb::Job {
                job: Some(pb::job::Job::Ffmpeg(job)),
            })
        };
        assert!(encode(|_| {}).is_ok());
        assert!(encode(|job| job.name = "../a".into()).is_err());
        assert!(encode(|job| job.name = "a -f lavfi".into()).is_err());
        assert!(encode(|job| job.container = 0).is_err());
        assert!(encode(|job| job.container = 999).is_err());
        assert!(encode(|job| job.sources.clear()).is_err());
        assert!(encode(|job| job.sources[0].paths[0] = "concat:/etc/passwd".into()).is_err());
        assert!(encode(|job| job.video[0].source = 1).is_err());
        assert!(encode(|job| job.video[0].stream = 256).is_err());
        assert!(encode(|job| job.video[0].language = Some("und -map 0".into())).is_err());
        assert!(
            encode(|job| {
                let encode = job.video[0].encode.as_mut().unwrap();
                encode.encoder = Some(pb::video_encode::Encoder::Vp9(pb::Vp9 { crf: 64 }));
            })
            .is_err()
        );
        assert!(encode(|job| job.video[0].encode.as_mut().unwrap().encoder = None).is_err());
    }
}
