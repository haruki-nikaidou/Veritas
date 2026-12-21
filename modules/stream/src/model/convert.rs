//! The model's types to and from their protobuf messages.

use super::{Chapter, Failure, Refusal, Track, TrackKind};
use app_protobuf::stream::api as pb;

impl From<TrackKind> for pb::TrackKind {
    fn from(kind: TrackKind) -> Self {
        match kind {
            TrackKind::Video => Self::Video,
            TrackKind::Audio => Self::Audio,
        }
    }
}

impl TryFrom<pb::TrackKind> for TrackKind {
    type Error = ();

    fn try_from(kind: pb::TrackKind) -> Result<Self, ()> {
        match kind {
            pb::TrackKind::Unspecified => Err(()),
            pb::TrackKind::Video => Ok(Self::Video),
            pb::TrackKind::Audio => Ok(Self::Audio),
        }
    }
}

impl From<Refusal> for pb::Refusal {
    fn from(refusal: Refusal) -> Self {
        match refusal {
            Refusal::Container => Self::Container,
            Refusal::Unreadable => Self::Unreadable,
            Refusal::NoVideo => Self::NoVideo,
            Refusal::ManyVideos => Self::ManyVideos,
            Refusal::VideoCodec => Self::VideoCodec,
            Refusal::NoAudio => Self::NoAudio,
            Refusal::TooManyAudio => Self::TooManyAudio,
            Refusal::AudioCodec => Self::AudioCodec,
            Refusal::KeyFrames => Self::KeyFrames,
            Refusal::NotSplittable => Self::NotSplittable,
        }
    }
}

impl TryFrom<pb::Refusal> for Refusal {
    type Error = ();

    fn try_from(refusal: pb::Refusal) -> Result<Self, ()> {
        match refusal {
            pb::Refusal::Unspecified => Err(()),
            pb::Refusal::Container => Ok(Self::Container),
            pb::Refusal::Unreadable => Ok(Self::Unreadable),
            pb::Refusal::NoVideo => Ok(Self::NoVideo),
            pb::Refusal::ManyVideos => Ok(Self::ManyVideos),
            pb::Refusal::VideoCodec => Ok(Self::VideoCodec),
            pb::Refusal::NoAudio => Ok(Self::NoAudio),
            pb::Refusal::TooManyAudio => Ok(Self::TooManyAudio),
            pb::Refusal::AudioCodec => Ok(Self::AudioCodec),
            pb::Refusal::KeyFrames => Ok(Self::KeyFrames),
            pb::Refusal::NotSplittable => Ok(Self::NotSplittable),
        }
    }
}

impl From<Failure> for pb::Failure {
    fn from(failure: Failure) -> Self {
        match failure {
            Failure::Receive => Self::Receive,
            Failure::ServerLost => Self::ServerLost,
            Failure::AgentLost => Self::AgentLost,
            Failure::SourceMissing => Self::SourceMissing,
            Failure::Upload => Self::Upload,
            Failure::Agent => Self::Agent,
        }
    }
}

impl TryFrom<pb::Failure> for Failure {
    type Error = ();

    fn try_from(failure: pb::Failure) -> Result<Self, ()> {
        match failure {
            pb::Failure::Unspecified => Err(()),
            pb::Failure::Receive => Ok(Self::Receive),
            pb::Failure::ServerLost => Ok(Self::ServerLost),
            pb::Failure::AgentLost => Ok(Self::AgentLost),
            pb::Failure::SourceMissing => Ok(Self::SourceMissing),
            pb::Failure::Upload => Ok(Self::Upload),
            pb::Failure::Agent => Ok(Self::Agent),
        }
    }
}

impl From<Track> for pb::Track {
    fn from(track: Track) -> Self {
        Self {
            kind: pb::TrackKind::from(track.kind).into(),
            position: track.position,
            codec: track.codec,
            codec_string: track.codec_string,
            language: track.language,
            name: track.name,
            channels: track.channels,
            width: track.width,
            height: track.height,
            bits_per_second: i64::try_from(track.bits_per_second).unwrap_or(i64::MAX),
            size_bytes: i64::try_from(track.size_bytes).unwrap_or(i64::MAX),
        }
    }
}

/// A track of a known kind with sizes that are not negative.
impl TryFrom<pb::Track> for Track {
    type Error = ();

    fn try_from(track: pb::Track) -> Result<Self, ()> {
        let kind = pb::TrackKind::try_from(track.kind)
            .map_err(|_| ())?
            .try_into()?;
        Ok(Self {
            kind,
            position: track.position,
            codec: track.codec,
            codec_string: track.codec_string,
            language: track.language,
            name: track.name,
            channels: track.channels,
            width: track.width,
            height: track.height,
            bits_per_second: u64::try_from(track.bits_per_second).map_err(|_| ())?,
            size_bytes: u64::try_from(track.size_bytes).map_err(|_| ())?,
        })
    }
}

impl From<Chapter> for pb::Chapter {
    fn from(chapter: Chapter) -> Self {
        Self {
            start_ms: i64::try_from(chapter.start_ms).unwrap_or(i64::MAX),
            title: chapter.title,
        }
    }
}

/// A chapter that does not start before the video.
impl TryFrom<pb::Chapter> for Chapter {
    type Error = ();

    fn try_from(chapter: pb::Chapter) -> Result<Self, ()> {
        Ok(Self {
            start_ms: u64::try_from(chapter.start_ms).map_err(|_| ())?,
            title: chapter.title,
        })
    }
}
