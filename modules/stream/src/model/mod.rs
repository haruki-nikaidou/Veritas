//! What the server and the stream agent both speak: the limits of a
//! submission, its tracks and chapters, and why it can be refused or fail.

pub mod convert;

use serde::{Deserialize, Serialize};
use std::time::Duration;

/// How long a claim holds without a report.
pub const LEASE: Duration = Duration::from_secs(60);
/// How often the agent reports while it holds a submission, and the server
/// while it receives one.
pub const REPORT_EVERY: Duration = Duration::from_secs(5);
/// How many times a submission is claimed before a lost agent fails it.
pub const MAX_ATTEMPTS: i32 = 3;
/// The largest video a browser uploads.
pub const MAX_UPLOAD_BYTES: u64 = 512 * 1024 * 1024;
/// The largest subtitle file.
pub const MAX_SUBTITLE_BYTES: usize = 2 * 1024 * 1024;
/// The most audio tracks a video has.
pub const MAX_AUDIO_TRACKS: usize = 8;
/// The longest distance between key frames, in seconds.
pub const MAX_KEY_FRAME_SECONDS: f64 = 10.0;
/// The HLS segment length asked of ffmpeg, in seconds; segments follow the
/// key frames.
pub const SEGMENT_SECONDS: u32 = 6;
/// The longest progress line, in characters.
pub const MAX_PROGRESS_CHARS: usize = 200;
/// The most chapters kept of a video.
pub const MAX_CHAPTERS: usize = 500;
/// The longest refusal detail, in characters.
pub const MAX_DETAIL_CHARS: usize = 32;

/// The frame of a packaged video shown for it, beside its HLS files.
pub const THUMBNAIL_FILE: &str = "thumbnail.jpg";
/// The largest thumbnail.
pub const MAX_THUMBNAIL_BYTES: u64 = 1024 * 1024;

/// What a track carries.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TrackKind {
    Video,
    Audio,
}

/// A stream of a packaged video, as `stream.submission.tracks` stores it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Track {
    pub kind: TrackKind,
    /// The video's is 0; audio tracks count from 0 in the file's order.
    pub position: u32,
    /// ffprobe's codec name: `av1`, `flac`, `aac`, `opus`.
    pub codec: String,
    /// The RFC 6381 codec string a player is given.
    pub codec_string: String,
    /// Empty when the file does not tag it.
    pub language: String,
    /// Empty when the file does not name it.
    pub name: String,
    /// Audio only; 0 for the video.
    pub channels: u32,
    /// Video only; 0 for audio.
    pub width: u32,
    /// Video only; 0 for audio.
    pub height: u32,
    pub bits_per_second: u64,
    /// The size of the track's `.m4s` file.
    pub size_bytes: u64,
}

/// A chapter of a packaged video, as `stream.submission.chapters` stores
/// it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Chapter {
    pub start_ms: u64,
    pub title: String,
}

/// The name of a track's files, without the extension: `video`,
/// `audio-<position>`.
pub fn track_file(kind: TrackKind, position: u32) -> String {
    match kind {
        TrackKind::Video => "video".to_owned(),
        TrackKind::Audio => format!("audio-{position}"),
    }
}

/// The track `name` names: the exact inverse of [`track_file`].
pub fn parse_track_file(name: &str) -> Option<(TrackKind, u32)> {
    if name == "video" {
        return Some((TrackKind::Video, 0));
    }
    let digits = name.strip_prefix("audio-")?;
    let position: u32 = digits.parse().ok()?;
    (track_file(TrackKind::Audio, position) == name).then_some((TrackKind::Audio, position))
}

/// Why a file cannot be streamed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Refusal {
    /// Neither Matroska nor MP4.
    Container,
    Unreadable,
    NoVideo,
    ManyVideos,
    /// Not AV1.
    VideoCodec,
    NoAudio,
    TooManyAudio,
    /// Not FLAC, AAC or Opus.
    AudioCodec,
    /// Key frames too far apart to split.
    KeyFrames,
    /// ffmpeg could not split the streams by copying.
    NotSplittable,
}

impl Refusal {
    /// Every refusal.
    pub const ALL: [Self; 10] = [
        Self::Container,
        Self::Unreadable,
        Self::NoVideo,
        Self::ManyVideos,
        Self::VideoCodec,
        Self::NoAudio,
        Self::TooManyAudio,
        Self::AudioCodec,
        Self::KeyFrames,
        Self::NotSplittable,
    ];

    /// The name the submission table stores.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Container => "container",
            Self::Unreadable => "unreadable",
            Self::NoVideo => "no_video",
            Self::ManyVideos => "many_videos",
            Self::VideoCodec => "video_codec",
            Self::NoAudio => "no_audio",
            Self::TooManyAudio => "too_many_audio",
            Self::AudioCodec => "audio_codec",
            Self::KeyFrames => "key_frames",
            Self::NotSplittable => "not_splittable",
        }
    }

    /// The refusal named `name`.
    pub fn parse(name: &str) -> Option<Self> {
        Self::ALL
            .into_iter()
            .find(|refusal| refusal.as_str() == name)
    }

    /// What it means, in a sentence a model or a member may be shown;
    /// `detail` is the refusal's detail.
    pub fn sentence(self, detail: &str) -> String {
        match self {
            Self::Container => "the file is neither Matroska nor MP4".to_owned(),
            Self::Unreadable => "ffprobe cannot read the file".to_owned(),
            Self::NoVideo => "the file has no video stream".to_owned(),
            Self::ManyVideos => format!("the file has {detail} video streams; one is accepted"),
            Self::VideoCodec => format!("the video is {detail}; only AV1 is accepted"),
            Self::NoAudio => "the file has no audio stream".to_owned(),
            Self::TooManyAudio => {
                format!("the file has {detail} audio streams; at most 8 are accepted")
            }
            Self::AudioCodec => {
                format!("an audio stream is {detail}; only FLAC, AAC and Opus are accepted")
            }
            Self::KeyFrames => {
                format!("key frames are up to {detail} s apart; at most 10 s is accepted")
            }
            Self::NotSplittable => "the streams cannot be split into HLS by copying".to_owned(),
        }
    }
}

/// Why the work on a submission stopped.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Failure {
    /// The file could not be copied into the platform bucket.
    Receive,
    /// The server stopped while receiving the file. Server-only.
    ServerLost,
    /// The agent stopped reporting, as many times as a submission is
    /// claimed. Server-only.
    AgentLost,
    /// The received file is gone from the platform bucket.
    SourceMissing,
    /// The HLS files could not be stored.
    Upload,
    /// The agent could not work on the file.
    Agent,
}

impl Failure {
    /// Every failure.
    pub const ALL: [Self; 6] = [
        Self::Receive,
        Self::ServerLost,
        Self::AgentLost,
        Self::SourceMissing,
        Self::Upload,
        Self::Agent,
    ];

    /// The name the submission table stores.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Receive => "receive",
            Self::ServerLost => "server_lost",
            Self::AgentLost => "agent_lost",
            Self::SourceMissing => "source_missing",
            Self::Upload => "upload",
            Self::Agent => "agent",
        }
    }

    /// The failure named `name`.
    pub fn parse(name: &str) -> Option<Self> {
        Self::ALL
            .into_iter()
            .find(|failure| failure.as_str() == name)
    }

    /// What it means, in a fixed sentence a model or a member may be shown.
    pub const fn sentence(self) -> &'static str {
        match self {
            Self::Receive => "the file could not be copied into the platform",
            Self::ServerLost => "the server stopped while receiving the file",
            Self::AgentLost => "the stream agent stopped reporting",
            Self::SourceMissing => "the submitted file is gone",
            Self::Upload => "the HLS files could not be stored",
            Self::Agent => "the stream agent could not work on the file",
        }
    }
}

/// A refusal's detail as it is kept: only `a-z 0-9 _ .`, at most
/// [`MAX_DETAIL_CHARS`]. A detail is a codec name or a number, never text
/// from the file.
pub fn detail(text: &str) -> String {
    text.chars()
        .filter(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || matches!(c, '_' | '.'))
        .take(MAX_DETAIL_CHARS)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_round_trip() {
        for refusal in Refusal::ALL {
            assert_eq!(Refusal::parse(refusal.as_str()), Some(refusal));
        }
        for failure in Failure::ALL {
            assert_eq!(Failure::parse(failure.as_str()), Some(failure));
        }
        assert_eq!(Refusal::parse("odd"), None);
        assert_eq!(Failure::parse("odd"), None);
    }

    #[test]
    fn track_files_parse_back() {
        for (kind, position) in [
            (TrackKind::Video, 0),
            (TrackKind::Audio, 0),
            (TrackKind::Audio, 7),
            (TrackKind::Audio, 12),
        ] {
            assert_eq!(
                parse_track_file(&track_file(kind, position)),
                Some((kind, position))
            );
        }
        for name in [
            "audio-03", "video-0", "audio-", "audio-x", "audio--1", "audio-+1", "Video", "",
        ] {
            assert_eq!(parse_track_file(name), None, "{name:?}");
        }
    }

    #[test]
    fn a_detail_keeps_only_names_and_numbers() {
        assert_eq!(detail("h264"), "h264");
        assert_eq!(detail("12.5"), "12.5");
        assert_eq!(detail("pcm_s16le"), "pcm_s16le");
        assert_eq!(detail("<b>DTS HD</b>"), "bb");
        assert_eq!(detail(&"a".repeat(40)).len(), MAX_DETAIL_CHARS);
    }
}
