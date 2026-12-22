//! `PlaybackService`: what a player needs to play an episode. The master
//! playlist is written from the stored tracks; a media playlist is the
//! agent's with its media URIs replaced by signed URLs of the platform
//! bucket, which browsers read directly.

use crate::entities::db::episode::{EpisodeEntity, EpisodeId, FindEpisode};
use crate::entities::db::submission::{FindLiveSubmission, SubmissionEntity, SubmissionState};
use crate::entities::db::subtitle::{FindSubtitle, ListSubtitles, SubtitleEntity};
use crate::entities::db::title::{FindTitle, TitleEntity};
use crate::error::{self, Error};
use crate::model::{Chapter, Track, TrackKind, parse_track_file, track_file};
use crate::services::BaseGuard;
use crate::services::bucket::{PlatformBucket, media_path, read_object, subtitle_path};
use crate::services::library::EpisodeView;
use crate::utils::playlist;
use kanau::processor::Processor;
use std::time::Duration;
use uuid::Uuid;
use wakuwaku::entity::sqlx::backend::PgSource;
use wakuwaku::entity::{Db, ReadOnly};

/// How long a signed URL in a media playlist can be read.
pub const PLAYBACK_URL_TTL: Duration = Duration::from_secs(12 * 60 * 60);

/// Serves playlists and subtitles.
#[derive(Clone)]
pub struct PlaybackService {
    db: Db<PgSource, ReadOnly>,
    bucket: PlatformBucket,
}

/// What a player is given about an episode.
#[derive(Debug, Clone)]
pub struct Playback {
    pub title: TitleEntity,
    pub episode: EpisodeView,
    /// By position.
    pub audio: Vec<Track>,
    pub subtitles: Vec<SubtitleEntity>,
    pub chapters: Vec<Chapter>,
}

impl PlaybackService {
    pub const fn new(db: Db<PgSource, ReadOnly>, bucket: PlatformBucket) -> Self {
        Self { db, bucket }
    }

    /// Episode `id` and its ready video; `NotFound` without the episode,
    /// [`Error::NotReady`] without a ready video.
    async fn ready(&self, id: EpisodeId) -> Result<(EpisodeEntity, SubmissionEntity), Error> {
        let episode = self
            .db
            .process(FindEpisode { id })
            .await?
            .ok_or(base::Error::NotFound)?;
        let ready = self
            .db
            .process(FindLiveSubmission { episode: id })
            .await?
            .filter(|submission| submission.state == SubmissionState::Ready)
            .ok_or(Error::NotReady)?;
        Ok((episode, ready))
    }
}

/// The tracks of `submission` of `kind`.
fn tracks_of(submission: &SubmissionEntity, kind: TrackKind) -> Vec<Track> {
    submission
        .tracks
        .iter()
        .filter(|track| track.kind == kind)
        .cloned()
        .collect()
}

/// Episode `episode` as a player opens it.
pub struct GetPlayback {
    pub guard: BaseGuard,
    pub episode: EpisodeId,
}

impl Processor<GetPlayback> for PlaybackService {
    type Output = Playback;
    type Error = Error;

    #[tracing::instrument(name = "Service:GetPlayback", skip_all, err, fields(identity = %input.guard.subject().caller.subject()))]
    async fn process(&self, input: GetPlayback) -> Result<Playback, Error> {
        let (episode, ready) = self.ready(input.episode).await?;
        let title = self
            .db
            .process(FindTitle {
                id: episode.title_id,
            })
            .await?
            .ok_or(base::Error::NotFound)?;
        let subtitles = self
            .db
            .process(ListSubtitles {
                episode: input.episode,
            })
            .await?;
        let mut audio = tracks_of(&ready, TrackKind::Audio);
        audio.sort_by_key(|track| track.position);
        Ok(Playback {
            title,
            episode: EpisodeView::new(episode, Some(&ready)),
            audio,
            subtitles,
            chapters: ready.chapters.0.clone(),
        })
    }
}

/// The master playlist of `episode` with audio track `audio` as the
/// default; `NotFound` for an audio track it does not have.
pub struct MasterPlaylist {
    pub guard: BaseGuard,
    pub episode: EpisodeId,
    pub audio: u32,
}

impl Processor<MasterPlaylist> for PlaybackService {
    type Output = String;
    type Error = Error;

    #[tracing::instrument(name = "Service:MasterPlaylist", skip_all, err, fields(identity = %input.guard.subject().caller.subject()))]
    async fn process(&self, input: MasterPlaylist) -> Result<String, Error> {
        let (_, ready) = self.ready(input.episode).await?;
        let video = tracks_of(&ready, TrackKind::Video)
            .into_iter()
            .next()
            .ok_or(base::Error::NotFound)?;
        let audio = tracks_of(&ready, TrackKind::Audio);
        Ok(playlist::master(&video, &audio, input.audio).ok_or(base::Error::NotFound)?)
    }
}

/// The media playlist of track `track` (`video`, `audio-<position>`) of
/// `episode`, its media signed for [`PLAYBACK_URL_TTL`]; `NotFound` for a
/// track it does not have.
pub struct MediaPlaylist {
    pub guard: BaseGuard,
    pub episode: EpisodeId,
    pub track: String,
}

impl Processor<MediaPlaylist> for PlaybackService {
    type Output = String;
    type Error = Error;

    #[tracing::instrument(name = "Service:MediaPlaylist", skip_all, err, fields(identity = %input.guard.subject().caller.subject()))]
    async fn process(&self, input: MediaPlaylist) -> Result<String, Error> {
        let (kind, position) = parse_track_file(&input.track).ok_or(base::Error::NotFound)?;
        let (_, ready) = self.ready(input.episode).await?;
        if !ready
            .tracks
            .iter()
            .any(|track| track.kind == kind && track.position == position)
        {
            return Err(base::Error::NotFound.into());
        }
        let file = track_file(kind, position);
        let platform = self.bucket.platform().await?;
        let text = read_object(
            platform.store.as_ref(),
            &media_path(ready.id, &format!("{file}.m3u8")),
        )
        .await?;
        let url = bucket_client::signed_get_url(
            platform.signer.as_ref(),
            &media_path(ready.id, &format!("{file}.m4s")),
            PLAYBACK_URL_TTL,
        )
        .await
        .map_err(error::backend)?;
        Ok(playlist::signed(&String::from_utf8_lossy(&text), &url))
    }
}

/// Subtitle `id` as WebVTT; `NotFound` without it.
pub struct SubtitleText {
    pub guard: BaseGuard,
    pub id: Uuid,
}

impl Processor<SubtitleText> for PlaybackService {
    type Output = String;
    type Error = Error;

    #[tracing::instrument(name = "Service:SubtitleText", skip_all, err, fields(identity = %input.guard.subject().caller.subject()))]
    async fn process(&self, input: SubtitleText) -> Result<String, Error> {
        self.db
            .process(FindSubtitle { id: input.id })
            .await?
            .ok_or(base::Error::NotFound)?;
        let store = self.bucket.platform().await?.store;
        let text = read_object(store.as_ref(), &subtitle_path(input.id)).await?;
        Ok(String::from_utf8_lossy(&text).into_owned())
    }
}
