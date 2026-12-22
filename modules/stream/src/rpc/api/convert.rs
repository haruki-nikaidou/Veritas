//! The services' types as their protobuf messages.

use crate::entities::db::submission::{SubmissionRow, SubmissionSource, SubmissionState};
use crate::entities::db::subtitle::SubtitleEntity;
use crate::entities::db::title::TitleEntity;
use crate::services::library::{EpisodeView, VideoState};
use app_protobuf::stream::api as pb;
use base::rpc::convert::timestamp;
use uuid::Uuid;

pub(super) fn title(title: TitleEntity) -> pb::Title {
    pb::Title {
        id: title.id.0.to_string(),
        name: title.name,
        original_name: title.original_name,
        synopsis: title.synopsis,
        year: wire_year(title.year),
        category: title.category,
        tags: title.tags,
        cover_id: title
            .cover_id
            .map(|cover| cover.to_string())
            .unwrap_or_default(),
    }
}

/// A year as the wire carries it: 0 when unknown.
pub(super) fn wire_year(year: Option<i32>) -> u32 {
    year.and_then(|year| u32::try_from(year).ok()).unwrap_or(0)
}

pub(super) fn episode(view: EpisodeView) -> pb::Episode {
    let video = match view.video {
        VideoState::None => pb::VideoState::None,
        VideoState::Processing => pb::VideoState::Processing,
        VideoState::Ready => pb::VideoState::Ready,
    };
    pb::Episode {
        id: view.episode.id.0.to_string(),
        title_id: view.episode.title_id.0.to_string(),
        number: u32::try_from(view.episode.number).unwrap_or(0),
        name: view.episode.name,
        video: video.into(),
        duration_ms: view.duration_ms.unwrap_or(0),
        thumbnail_id: thumbnail_id(view.thumbnail),
    }
}

/// A thumbnail as the wire names it: empty for none.
pub(super) fn thumbnail_id(thumbnail: Option<Uuid>) -> String {
    thumbnail.map(|id| id.to_string()).unwrap_or_default()
}

pub(super) fn subtitle(subtitle: SubtitleEntity) -> pb::Subtitle {
    pb::Subtitle {
        id: subtitle.id.to_string(),
        language: subtitle.language,
        label: subtitle.label,
    }
}

pub(super) fn submission(row: SubmissionRow) -> pb::Submission {
    let source = match row.source {
        SubmissionSource::Grant => pb::SubmissionSource::Grant,
        SubmissionSource::Upload => pb::SubmissionSource::Upload,
    };
    let state = match row.state {
        SubmissionState::Receiving => pb::SubmissionState::Receiving,
        SubmissionState::Queued => pb::SubmissionState::Queued,
        SubmissionState::Packaging => pb::SubmissionState::Packaging,
        SubmissionState::Ready => pb::SubmissionState::Ready,
        SubmissionState::Refused => pb::SubmissionState::Refused,
        SubmissionState::Failed => pb::SubmissionState::Failed,
    };
    pb::Submission {
        id: row.id.to_string(),
        episode_id: row.episode_id.0.to_string(),
        title_name: row.title_name,
        episode_number: u32::try_from(row.episode_number).unwrap_or(0),
        source: source.into(),
        state: state.into(),
        size_bytes: row.size_bytes,
        received_bytes: row.received_bytes,
        progress: row.progress,
        refusal: row
            .refusal
            .map_or(pb::Refusal::Unspecified, pb::Refusal::from)
            .into(),
        refusal_detail: row.refusal_detail,
        failure: row
            .failure
            .map_or(pb::Failure::Unspecified, pb::Failure::from)
            .into(),
        created_at: Some(timestamp(row.created_at)),
    }
}
