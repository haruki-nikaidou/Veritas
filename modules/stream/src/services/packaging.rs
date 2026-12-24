//! The agent's side of [`SubmissionService`]: claiming a submission,
//! reporting on it and finishing it. Every operation takes an
//! [`AgentGuard`]; a lease that is no longer the agent's is
//! [`Error::LeaseLost`].

use crate::entities::db::submission::{
    ClaimSubmission, FindSubmission, ListExpiredSubmissions, MarkReady, ReportSubmission,
    RequeueSubmission, SubmissionEntity, SubmissionState,
};
use crate::entities::redis::agent::{AGENT_KEY, AGENT_SEEN, AgentSeen};
use crate::error::Error;
use crate::model::{
    Chapter, Failure, LEASE, MAX_ATTEMPTS, MAX_AUDIO_TRACKS, MAX_CHAPTERS, MAX_PROGRESS_CHARS,
    MAX_THUMBNAIL_BYTES, Refusal, THUMBNAIL_FILE, Track, TrackKind, detail, track_file,
};
use crate::services::bucket::{delete_object, incoming_path, media_path, media_prefix};
use crate::services::submission::SubmissionService;
use crate::services::{AgentGuard, now_utc, utc};
use kanau::processor::Processor;
use object_store::ObjectStoreExt;
use std::time::SystemTime;
use time::PrimitiveDateTime;
use uuid::Uuid;

/// The expired submissions handled per call of [`RequeueExpired`].
const EXPIRED_BATCH: i64 = 50;
/// The longest codec string, in bytes.
const MAX_CODEC_STRING_BYTES: usize = 40;
/// The longest language tag, in bytes.
const MAX_LANGUAGE_BYTES: usize = 35;
/// The longest track name, in characters.
const MAX_TRACK_NAME_CHARS: usize = 100;
/// The longest chapter title, in characters.
const MAX_CHAPTER_TITLE_CHARS: usize = 200;

/// A submission leased to the agent, and where its file and HLS files go.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WorkOrder {
    pub id: Uuid,
    pub lease: Uuid,
    /// The submitted file in the platform bucket.
    pub source_path: String,
    pub size_bytes: u64,
    /// The HLS files go to `<output_prefix><file name>`.
    pub output_prefix: String,
}

/// How the agent says a submission ended.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Outcome {
    /// Every track's `.m4s` and `.m3u8` is stored under the output prefix.
    Packaged {
        duration_ms: u64,
        /// The video, then the audio tracks by position.
        tracks: Vec<Track>,
        chapters: Vec<Chapter>,
        /// Whether a thumbnail is stored beside them.
        thumbnail: bool,
    },
    Refused {
        refusal: Refusal,
        detail: String,
    },
    Failed(Failure),
}

/// The end of a lease, from now.
fn lease_end() -> PrimitiveDateTime {
    now_utc().saturating_add(time::Duration::seconds(
        i64::try_from(LEASE.as_secs()).unwrap_or(i64::MAX),
    ))
}

/// `text` cut to its first `max` characters.
fn first_chars(text: String, max: usize) -> String {
    match text.char_indices().nth(max) {
        Some((cut, _)) => text.get(..cut).unwrap_or_default().to_owned(),
        None => text,
    }
}

/// Whether `track` is a stream the platform accepts at `position` of its
/// kind, with values a playlist can carry.
fn track_allowed(track: &Track, kind: TrackKind, position: u32) -> bool {
    let codec = match kind {
        TrackKind::Video => track.codec == "av1",
        TrackKind::Audio => matches!(track.codec.as_str(), "flac" | "aac" | "opus"),
    };
    codec
        && track.kind == kind
        && track.position == position
        && (1..=MAX_CODEC_STRING_BYTES).contains(&track.codec_string.len())
        && track
            .codec_string
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || byte == b'.')
        && track.language.len() <= MAX_LANGUAGE_BYTES
        && track
            .language
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-')
        && track.name.chars().count() <= MAX_TRACK_NAME_CHARS
        && !track.name.chars().any(|c| c.is_control() || c == '"')
}

/// Whether a packaged video is one the platform accepts: one AV1 video
/// track, then 1 to [`MAX_AUDIO_TRACKS`] FLAC, AAC or Opus tracks by
/// position, a duration, and at most [`MAX_CHAPTERS`] chapters with short
/// titles.
pub fn packaged_allowed(duration_ms: u64, tracks: &[Track], chapters: &[Chapter]) -> bool {
    let Some((video, audio)) = tracks.split_first() else {
        return false;
    };
    duration_ms > 0
        && i64::try_from(duration_ms).is_ok()
        && track_allowed(video, TrackKind::Video, 0)
        && (1..=MAX_AUDIO_TRACKS).contains(&audio.len())
        && audio.iter().enumerate().all(|(index, track)| {
            u32::try_from(index)
                .is_ok_and(|position| track_allowed(track, TrackKind::Audio, position))
        })
        && chapters.len() <= MAX_CHAPTERS
        && chapters
            .iter()
            .all(|chapter| chapter.title.chars().count() <= MAX_CHAPTER_TITLE_CHARS)
}

impl SubmissionService {
    /// Whether the bucket holds every HLS file of `tracks` for `submission`,
    /// each `.m4s` of its track's size.
    #[tracing::instrument(name = "Bucket:HeadMedia", skip_all, err, fields(submission = %submission))]
    async fn media_stored(&self, submission: Uuid, tracks: &[Track]) -> Result<bool, Error> {
        let store = self.bucket.platform().await?.store;
        for track in tracks {
            let file = track_file(track.kind, track.position);
            let media = store
                .head(&media_path(submission, &format!("{file}.m4s")))
                .await;
            let playlist = store
                .head(&media_path(submission, &format!("{file}.m3u8")))
                .await;
            match (media, playlist) {
                (Ok(media), Ok(_)) if media.size == track.size_bytes => {}
                (media, playlist) => {
                    tracing::warn!(
                        submission = %submission,
                        file,
                        media = ?media.err(),
                        playlist = ?playlist.err(),
                        "an HLS file of a submission is not stored"
                    );
                    return Ok(false);
                }
            }
        }
        Ok(true)
    }

    /// Whether the bucket holds a thumbnail of `submission` small enough to
    /// be served.
    #[tracing::instrument(name = "Bucket:HeadThumbnail", skip_all, err, fields(submission = %submission))]
    async fn thumbnail_stored(&self, submission: Uuid) -> Result<bool, Error> {
        let store = self.bucket.platform().await?.store;
        match store.head(&media_path(submission, THUMBNAIL_FILE)).await {
            Ok(thumbnail) => Ok((1..=MAX_THUMBNAIL_BYTES).contains(&thumbnail.size)),
            Err(error) => {
                tracing::warn!(%error, submission = %submission, "a thumbnail is not stored");
                Ok(false)
            }
        }
    }

    /// Mark the agent as connected. A failure is logged: the call goes on.
    async fn mark_agent_seen(&self) {
        if let Err(error) = self
            .redis
            .process(AGENT_SEEN.put(AGENT_KEY, AgentSeen))
            .await
        {
            tracing::warn!(%error, "the agent's call was not noted");
        }
    }
}

/// Lease the oldest queued submission to the agent; `None` when nothing is
/// queued.
pub struct Claim {
    pub guard: AgentGuard,
    pub version: String,
}

impl Processor<Claim> for SubmissionService {
    type Output = Option<WorkOrder>;
    type Error = Error;

    #[tracing::instrument(name = "Service:Claim", skip_all, err, fields(identity = %input.guard.subject().caller.subject(), agent_version = %input.version))]
    async fn process(&self, input: Claim) -> Result<Option<WorkOrder>, Error> {
        self.mark_agent_seen().await;
        let lease = Uuid::now_v7();
        let claimed = self
            .db
            .process(ClaimSubmission {
                lease,
                expires_at: lease_end(),
            })
            .await?;
        Ok(claimed.map(|submission| WorkOrder {
            id: submission.id,
            lease,
            source_path: incoming_path(submission.id).to_string(),
            size_bytes: u64::try_from(submission.size_bytes).unwrap_or(0),
            output_prefix: media_prefix(submission.id),
        }))
    }
}

/// Record the agent's progress on a held submission and extend its lease.
pub struct Report {
    pub guard: AgentGuard,
    pub submission: Uuid,
    pub lease: Uuid,
    pub progress: String,
}

impl Processor<Report> for SubmissionService {
    type Output = ();
    type Error = Error;

    #[tracing::instrument(name = "Service:Report", skip_all, err, fields(identity = %input.guard.subject().caller.subject()))]
    async fn process(&self, input: Report) -> Result<(), Error> {
        // The agent claims nothing while it packages a submission.
        self.mark_agent_seen().await;
        let reported = self
            .db
            .process(ReportSubmission {
                id: input.submission,
                lease: input.lease,
                progress: first_chars(input.progress, MAX_PROGRESS_CHARS),
                expires_at: lease_end(),
            })
            .await?;
        if !reported {
            return Err(Error::LeaseLost);
        }
        Ok(())
    }
}

/// End a held submission as `outcome`. Packaged tracks the platform does
/// not accept are `InvalidInput`; a packaged video whose files are not all
/// in the bucket fails. A submission that ended already is told again.
pub struct Finish {
    pub guard: AgentGuard,
    pub submission: Uuid,
    pub lease: Uuid,
    pub outcome: Outcome,
}

impl Processor<Finish> for SubmissionService {
    type Output = ();
    type Error = Error;

    #[tracing::instrument(name = "Service:Finish", skip_all, err, fields(identity = %input.guard.subject().caller.subject()))]
    async fn process(&self, input: Finish) -> Result<(), Error> {
        self.mark_agent_seen().await;
        let Finish {
            submission: id,
            lease,
            outcome,
            ..
        } = input;
        let submission: SubmissionEntity = match self.db.process(FindSubmission { id }).await? {
            Some(found)
                if found.state == SubmissionState::Packaging && found.lease_id == Some(lease) =>
            {
                found
            }
            // A retried call whose answer was lost: tell the end again.
            Some(found) if found.state.ended() => return self.report_end(&found).await,
            _ => return Err(Error::LeaseLost),
        };
        match outcome {
            Outcome::Packaged {
                duration_ms,
                tracks,
                chapters,
                thumbnail,
            } => {
                if !packaged_allowed(duration_ms, &tracks, &chapters) {
                    return Err(base::Error::InvalidInput.into());
                }
                if !self.media_stored(id, &tracks).await? {
                    return self
                        .end(id, SubmissionState::Failed, None, Some(Failure::Upload))
                        .await;
                }
                // A video is watched as well without one.
                let thumbnail = thumbnail && self.thumbnail_stored(id).await?;
                let ready = self
                    .db
                    .process(MarkReady {
                        id,
                        lease,
                        duration_ms: i64::try_from(duration_ms)
                            .map_err(|_| base::Error::InvalidInput)?,
                        tracks,
                        chapters,
                        thumbnail,
                        at: now_utc(),
                    })
                    .await?
                    .ok_or(Error::LeaseLost)?;
                let store = self.bucket.platform().await?.store;
                if let Err(error) = delete_object(store.as_ref(), &incoming_path(id)).await {
                    tracing::warn!(%error, submission = %id, "a submitted file stays in the bucket");
                }
                self.report_end(&ready).await
            }
            Outcome::Refused {
                refusal,
                detail: text,
            } => {
                self.end(
                    submission.id,
                    SubmissionState::Refused,
                    Some((refusal, detail(&text))),
                    None,
                )
                .await
            }
            Outcome::Failed(failure) => {
                self.end(submission.id, SubmissionState::Failed, None, Some(failure))
                    .await
            }
        }
    }
}

/// Queue again the submissions whose agent stopped reporting before
/// `before`, or fail those claimed [`MAX_ATTEMPTS`] times; a batch at a
/// time. Each step is conditional on the lost lease, so a submission
/// another replica handled is left alone.
#[derive(Debug, Clone, Copy)]
pub struct RequeueExpired {
    pub before: SystemTime,
}

impl Processor<RequeueExpired> for SubmissionService {
    type Output = ();
    type Error = Error;

    #[tracing::instrument(name = "Service:RequeueExpired", skip_all, err)]
    async fn process(&self, input: RequeueExpired) -> Result<(), Error> {
        let expired = self
            .db
            .process(ListExpiredSubmissions {
                before: utc(input.before),
                limit: EXPIRED_BATCH,
            })
            .await?;
        for submission in expired {
            let Some(lease) = submission.lease_id else {
                continue;
            };
            if submission.attempts < MAX_ATTEMPTS {
                let requeued = self
                    .db
                    .process(RequeueSubmission {
                        id: submission.id,
                        lease,
                    })
                    .await?;
                if requeued {
                    tracing::info!(submission = %submission.id, "requeued a submission its agent lost");
                }
            } else {
                self.end(
                    submission.id,
                    SubmissionState::Failed,
                    None,
                    Some(Failure::AgentLost),
                )
                .await?;
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn track(kind: TrackKind, position: u32, codec: &str) -> Track {
        Track {
            kind,
            position,
            codec: codec.into(),
            codec_string: "av01.0.08M.10".into(),
            language: "jpn".into(),
            name: "Main".into(),
            channels: 2,
            width: 0,
            height: 0,
            bits_per_second: 1,
            size_bytes: 1,
        }
    }

    fn video() -> Track {
        track(TrackKind::Video, 0, "av1")
    }

    #[test]
    fn one_av1_video_and_accepted_audio_by_position_is_allowed() {
        let ok = [
            video(),
            track(TrackKind::Audio, 0, "flac"),
            track(TrackKind::Audio, 1, "opus"),
        ];
        assert!(packaged_allowed(1, &ok, &[]));
        assert!(!packaged_allowed(0, &ok, &[]));
        assert!(!packaged_allowed(1, &ok[..1], &[]));
        let swapped = [
            video(),
            track(TrackKind::Audio, 1, "flac"),
            track(TrackKind::Audio, 0, "opus"),
        ];
        assert!(!packaged_allowed(1, &swapped, &[]));
        let h264 = [
            track(TrackKind::Video, 0, "h264"),
            track(TrackKind::Audio, 0, "flac"),
        ];
        assert!(!packaged_allowed(1, &h264, &[]));
        let dts = [video(), track(TrackKind::Audio, 0, "dts")];
        assert!(!packaged_allowed(1, &dts, &[]));
        let mut quoted = track(TrackKind::Audio, 0, "aac");
        quoted.name = "a\"b".into();
        assert!(!packaged_allowed(1, &[video(), quoted], &[]));
        let mut injected = track(TrackKind::Audio, 0, "aac");
        injected.codec_string = "mp4a.40.2\",X=\"".into();
        assert!(!packaged_allowed(1, &[video(), injected], &[]));
        let long = Chapter {
            start_ms: 0,
            title: "x".repeat(201),
        };
        assert!(!packaged_allowed(1, &ok, &[long]));
    }
}
