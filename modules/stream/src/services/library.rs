//! `LibraryService`: titles, episodes and their videos. Its subtitle
//! operations are in [`subtitle`](super::subtitle), its cover operations in
//! [`cover`](super::cover), reading a thumbnail in
//! [`thumbnail`](super::thumbnail).

use crate::entities::db::episode::{
    DeleteEpisode as DeleteEpisodeRow, EpisodeEntity, EpisodeId, EpisodeRow, FindEpisode,
    InsertEpisode, ListEpisodes, UpdateEpisode as UpdateEpisodeRow,
};
use crate::entities::db::submission::{
    DeleteSubmission, FindLiveSubmission, SubmissionEntity, SubmissionState,
};
use crate::entities::db::subtitle::{ListSubtitles, ListTitleSubtitles, SubtitleEntity};
use crate::entities::db::title::{
    DeleteTitle as DeleteTitleRow, FindTitle, InsertTitle, ListTitles as ListTitleRows,
    TitleEntity, TitleId, UpdateTitle as UpdateTitleRow,
};
use crate::entities::db::title_source::FindTitleSource;
use crate::entities::db::watch::{ListContinueWatching, ListTitleWatches, WatchEntity};
use crate::error::Error;
use crate::services::bucket::{
    PlatformBucket, cover_path, delete_media, delete_object, subtitle_path,
};
use crate::services::{BaseGuard, ManageGuard, member_of};
use kanau::processor::Processor;
use service_storage::services::grant::GrantService;
use service_storage::services::transfer::TransferService;
use std::collections::HashMap;
use uuid::Uuid;
use wakuwaku::entity::sqlx::backend::PgSource;
use wakuwaku::entity::{Db, ReadWrite};

/// The longest name and original name of a title, in characters.
pub(super) const MAX_TITLE_CHARS: usize = 200;
/// The longest synopsis, in characters.
pub(super) const MAX_SYNOPSIS_CHARS: usize = 5000;
/// The years a title may be of.
pub(super) const YEARS: std::ops::RangeInclusive<i32> = 1870..=2200;
/// The longest category and tag, in characters.
pub(super) const MAX_LABEL_CHARS: usize = 40;
/// The most tags of a title.
pub(super) const MAX_TAGS: usize = 30;
/// The longest episode name, in characters.
pub(super) const MAX_EPISODE_NAME_CHARS: usize = 200;
/// The highest episode number.
pub(super) const MAX_EPISODE_NUMBER: u32 = 9999;

/// Keeps the library: titles, episodes, their videos and subtitles.
#[derive(Clone)]
pub struct LibraryService {
    pub(super) db: Db<PgSource, ReadWrite>,
    pub(super) bucket: PlatformBucket,
    pub(super) grants: GrantService,
    pub(super) transfers: TransferService,
}

/// Whether an episode can be watched.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VideoState {
    /// Nothing submitted, or the last submission ended without a video.
    None,
    /// A submission is received, waits or is packaged.
    Processing,
    Ready,
}

impl VideoState {
    /// The video state of an episode whose live submission is in `state`.
    pub fn of(state: Option<SubmissionState>) -> Self {
        match state {
            Some(SubmissionState::Ready) => Self::Ready,
            Some(state) if state.live() => Self::Processing,
            _ => Self::None,
        }
    }
}

/// An episode, and whether it can be watched.
#[derive(Debug, Clone)]
pub struct EpisodeView {
    pub episode: EpisodeEntity,
    pub video: VideoState,
    /// Set when the video is ready.
    pub duration_ms: Option<i64>,
    /// The thumbnail of a ready video, if it has one.
    pub thumbnail: Option<Uuid>,
}

impl EpisodeView {
    /// `episode` with its live submission.
    pub fn new(episode: EpisodeEntity, live: Option<&SubmissionEntity>) -> Self {
        let state = live.map(|submission| submission.state);
        Self {
            episode,
            video: VideoState::of(state),
            duration_ms: live
                .filter(|submission| submission.state == SubmissionState::Ready)
                .and_then(|submission| submission.duration_ms),
            thumbnail: live
                .filter(|submission| submission.thumbnail)
                .map(|submission| submission.id),
        }
    }
}

impl From<EpisodeRow> for EpisodeView {
    fn from(row: EpisodeRow) -> Self {
        Self {
            episode: row.entity(),
            video: VideoState::of(row.state),
            duration_ms: row
                .duration_ms
                .filter(|_| row.state == Some(SubmissionState::Ready)),
            thumbnail: row.thumbnail_id,
        }
    }
}

/// Where a member goes on in a title.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Resume {
    pub episode: EpisodeId,
    /// 0 for an episode not started.
    pub position_ms: i64,
}

/// A title as the member who opens it sees it.
#[derive(Debug, Clone)]
pub struct TitleDetail {
    pub title: TitleEntity,
    /// By number.
    pub episodes: Vec<EpisodeView>,
    /// How far they are in each episode they opened.
    pub watched: Vec<WatchEntity>,
    /// `None` when they never opened it, or watched all there is.
    pub resume: Option<Resume>,
}

/// An episode with its title and subtitles.
#[derive(Debug, Clone)]
pub struct EpisodeDetail {
    pub title: TitleEntity,
    pub episode: EpisodeView,
    pub subtitles: Vec<SubtitleEntity>,
}

/// A title's name trimmed; `InvalidInput` unless 1 to 200 characters.
fn title_name(name: &str) -> Result<String, Error> {
    let name = name.trim();
    let length = name.chars().count();
    if length == 0 || length > MAX_TITLE_CHARS {
        return Err(base::Error::InvalidInput.into());
    }
    Ok(name.to_owned())
}

/// What a manager writes of a title besides its name.
#[derive(Debug, PartialEq, Eq)]
struct TitleFacts {
    original_name: String,
    synopsis: String,
    year: Option<i32>,
    category: String,
    tags: Vec<String>,
}

/// `text` trimmed; `InvalidInput` over `limit` characters.
fn bounded(text: &str, limit: usize) -> Result<String, Error> {
    let text = text.trim();
    if text.chars().count() > limit {
        return Err(base::Error::InvalidInput.into());
    }
    Ok(text.to_owned())
}

/// A title's facts, trimmed, each tag once. `InvalidInput` for an original
/// name over 200 characters, a synopsis over 5000, a year outside
/// [`YEARS`], a category over 40, more than 30 tags, or a tag that is
/// empty, over 40 characters or has a `,`.
fn title_facts(
    original_name: &str,
    synopsis: &str,
    year: Option<i32>,
    category: &str,
    tags: &[String],
) -> Result<TitleFacts, Error> {
    if year.is_some_and(|year| !YEARS.contains(&year)) {
        return Err(base::Error::InvalidInput.into());
    }
    let mut kept: Vec<String> = Vec::with_capacity(tags.len().min(MAX_TAGS));
    for tag in tags {
        let tag = bounded(tag, MAX_LABEL_CHARS)?;
        if tag.is_empty() || tag.contains(',') {
            return Err(base::Error::InvalidInput.into());
        }
        if kept.contains(&tag) {
            continue;
        }
        if kept.len() == MAX_TAGS {
            return Err(base::Error::InvalidInput.into());
        }
        kept.push(tag);
    }
    Ok(TitleFacts {
        original_name: bounded(original_name, MAX_TITLE_CHARS)?,
        synopsis: bounded(synopsis, MAX_SYNOPSIS_CHARS)?,
        year,
        category: bounded(category, MAX_LABEL_CHARS)?,
        tags: kept,
    })
}

/// An episode's number and trimmed name; `InvalidInput` for a number over
/// 9999 or a name over 200 characters.
fn episode_fields(number: u32, name: &str) -> Result<(i32, String), Error> {
    let name = name.trim();
    if number > MAX_EPISODE_NUMBER || name.chars().count() > MAX_EPISODE_NAME_CHARS {
        return Err(base::Error::InvalidInput.into());
    }
    let number = i32::try_from(number).map_err(|_| base::Error::InvalidInput)?;
    Ok((number, name.to_owned()))
}

/// A title write's error: a taken name is [`Error::TitleNameTaken`].
fn title_error(error: sqlx::Error) -> Error {
    match &error {
        sqlx::Error::Database(db) if db.is_unique_violation() => Error::TitleNameTaken,
        _ => error.into(),
    }
}

/// An episode write's error: an unknown title is `NotFound`, a taken
/// number [`Error::EpisodeNumberTaken`].
fn episode_error(error: sqlx::Error) -> Error {
    match &error {
        sqlx::Error::Database(db) if db.is_unique_violation() => Error::EpisodeNumberTaken,
        sqlx::Error::Database(db) if db.is_foreign_key_violation() => base::Error::NotFound.into(),
        _ => error.into(),
    }
}

impl LibraryService {
    pub const fn new(
        db: Db<PgSource, ReadWrite>,
        bucket: PlatformBucket,
        grants: GrantService,
        transfers: TransferService,
    ) -> Self {
        Self {
            db,
            bucket,
            grants,
            transfers,
        }
    }

    /// Episode `id`; `NotFound` without it.
    pub(crate) async fn episode(&self, id: EpisodeId) -> Result<EpisodeEntity, Error> {
        Ok(self
            .db
            .process(FindEpisode { id })
            .await?
            .ok_or(base::Error::NotFound)?)
    }

    /// Title `id`; `NotFound` without it.
    pub(crate) async fn title(&self, id: TitleId) -> Result<TitleEntity, Error> {
        Ok(self
            .db
            .process(FindTitle { id })
            .await?
            .ok_or(base::Error::NotFound)?)
    }

    /// Delete `episode`'s video and subtitle files, then the episode.
    /// [`Error::InUse`] while a submission of it is being processed.
    async fn delete_episode(&self, episode: EpisodeId) -> Result<(), Error> {
        let live = self.db.process(FindLiveSubmission { episode }).await?;
        if live
            .as_ref()
            .is_some_and(|submission| submission.state != SubmissionState::Ready)
        {
            return Err(Error::InUse);
        }
        let subtitles = self.db.process(ListSubtitles { episode }).await?;
        if live.is_some() || !subtitles.is_empty() {
            let store = self.bucket.platform().await?.store;
            if let Some(ready) = &live {
                delete_media(store.as_ref(), ready.id).await?;
            }
            for subtitle in &subtitles {
                delete_object(store.as_ref(), &subtitle_path(subtitle.id)).await?;
            }
        }
        if !self.db.process(DeleteEpisodeRow { id: episode }).await? {
            return Err(base::Error::NotFound.into());
        }
        Ok(())
    }
}

/// Every title, by name.
pub struct ListTitles {
    pub guard: BaseGuard,
}

impl Processor<ListTitles> for LibraryService {
    type Output = Vec<TitleEntity>;
    type Error = Error;

    #[tracing::instrument(name = "Service:ListTitles", skip_all, err, fields(identity = %input.guard.subject().caller.subject()))]
    async fn process(&self, input: ListTitles) -> Result<Vec<TitleEntity>, Error> {
        Ok(self.db.process(ListTitleRows).await?)
    }
}

/// Title `id` with its episodes by number, and where the caller is in it;
/// `NotFound` without it. A service account watches nothing.
pub struct GetTitle {
    pub guard: BaseGuard,
    pub id: TitleId,
}

impl Processor<GetTitle> for LibraryService {
    type Output = TitleDetail;
    type Error = Error;

    #[tracing::instrument(name = "Service:GetTitle", skip_all, err, fields(identity = %input.guard.subject().caller.subject()))]
    async fn process(&self, input: GetTitle) -> Result<TitleDetail, Error> {
        let title = self.title(input.id).await?;
        let episodes = self
            .db
            .process(ListEpisodes { title: input.id })
            .await?
            .into_iter()
            .map(EpisodeView::from)
            .collect();
        let (watched, resume) = match member_of(&input.guard) {
            Ok(member) => {
                let watched = self
                    .db
                    .process(ListTitleWatches {
                        member,
                        title: input.id,
                    })
                    .await?;
                let next = self
                    .db
                    .process(ListContinueWatching {
                        member,
                        title: Some(input.id),
                        limit: 1,
                    })
                    .await?;
                let resume = next.first().map(|row| Resume {
                    episode: row.episode_id,
                    position_ms: row.position_ms,
                });
                (watched, resume)
            }
            Err(_) => (Vec::new(), None),
        };
        Ok(TitleDetail {
            title,
            episodes,
            watched,
            resume,
        })
    }
}

/// An episode with its subtitles.
#[derive(Debug, Clone)]
pub struct SubtitledEpisode {
    pub episode: EpisodeView,
    /// By language and label.
    pub subtitles: Vec<SubtitleEntity>,
}

/// The episodes of `title` by number, with their subtitles; `NotFound`
/// without the title.
pub struct ListSubtitledEpisodes {
    pub guard: BaseGuard,
    pub title: TitleId,
}

impl Processor<ListSubtitledEpisodes> for LibraryService {
    type Output = Vec<SubtitledEpisode>;
    type Error = Error;

    #[tracing::instrument(name = "Service:ListSubtitledEpisodes", skip_all, err, fields(identity = %input.guard.subject().caller.subject()))]
    async fn process(&self, input: ListSubtitledEpisodes) -> Result<Vec<SubtitledEpisode>, Error> {
        let title = input.title;
        self.title(title).await?;
        let episodes = self.db.process(ListEpisodes { title }).await?;
        let mut subtitles: HashMap<EpisodeId, Vec<SubtitleEntity>> = HashMap::new();
        for subtitle in self.db.process(ListTitleSubtitles { title }).await? {
            subtitles
                .entry(subtitle.episode_id)
                .or_default()
                .push(subtitle);
        }
        Ok(episodes
            .into_iter()
            .map(|row| {
                let episode = EpisodeView::from(row);
                let subtitles = subtitles.remove(&episode.episode.id).unwrap_or_default();
                SubtitledEpisode { episode, subtitles }
            })
            .collect())
    }
}

/// Add a title. `InvalidInput` for an empty name or one over 200
/// characters, [`Error::TitleNameTaken`] for a name a title has in any case.
pub struct CreateTitle {
    pub guard: ManageGuard,
    pub name: String,
}

impl Processor<CreateTitle> for LibraryService {
    type Output = TitleEntity;
    type Error = Error;

    #[tracing::instrument(name = "Service:CreateTitle", skip_all, err, fields(identity = %input.guard.subject().caller.subject()))]
    async fn process(&self, input: CreateTitle) -> Result<TitleEntity, Error> {
        let name = title_name(&input.name)?;
        self.db
            .process(InsertTitle {
                id: TitleId::generate(),
                name,
            })
            .await
            .map_err(title_error)
    }
}

/// Replace the name and the facts of title `id`: as [`CreateTitle`],
/// `NotFound` without it, and `InvalidInput` for an original name over 200
/// characters, a synopsis over 5000, a year outside 1870 to 2200, a category
/// over 40, more than 30 tags, or a tag that is empty, over 40 characters or
/// has a `,`. A tag given twice is kept once.
pub struct UpdateTitle {
    pub guard: ManageGuard,
    pub id: TitleId,
    pub name: String,
    pub original_name: String,
    pub synopsis: String,
    pub year: Option<i32>,
    pub category: String,
    pub tags: Vec<String>,
}

impl Processor<UpdateTitle> for LibraryService {
    type Output = TitleEntity;
    type Error = Error;

    #[tracing::instrument(name = "Service:UpdateTitle", skip_all, err, fields(identity = %input.guard.subject().caller.subject()))]
    async fn process(&self, input: UpdateTitle) -> Result<TitleEntity, Error> {
        let name = title_name(&input.name)?;
        let facts = title_facts(
            &input.original_name,
            &input.synopsis,
            input.year,
            &input.category,
            &input.tags,
        )?;
        self.db
            .process(UpdateTitleRow {
                id: input.id,
                name,
                original_name: facts.original_name,
                synopsis: facts.synopsis,
                year: facts.year,
                category: facts.category,
                tags: facts.tags,
            })
            .await
            .map_err(title_error)?
            .ok_or_else(|| base::Error::NotFound.into())
    }
}

/// Delete title `id` with its cover and every episode, video and subtitle.
/// [`Error::InUse`] while a video of it is being processed, which deletes
/// nothing; `NotFound` without it.
pub struct DeleteTitle {
    pub guard: ManageGuard,
    pub id: TitleId,
}

impl Processor<DeleteTitle> for LibraryService {
    type Output = ();
    type Error = Error;

    #[tracing::instrument(name = "Service:DeleteTitle", skip_all, err, fields(identity = %input.guard.subject().caller.subject()))]
    async fn process(&self, input: DeleteTitle) -> Result<(), Error> {
        let title = self.title(input.id).await?;
        let episodes = self.db.process(ListEpisodes { title: input.id }).await?;
        if episodes
            .iter()
            .any(|episode| VideoState::of(episode.state) == VideoState::Processing)
        {
            return Err(Error::InUse);
        }
        for episode in &episodes {
            self.delete_episode(episode.id).await?;
        }
        if let Some(cover) = title.cover_id {
            let store = self.bucket.platform().await?.store;
            delete_object(store.as_ref(), &cover_path(cover)).await?;
        }
        if !self.db.process(DeleteTitleRow { id: input.id }).await? {
            return Err(base::Error::NotFound.into());
        }
        Ok(())
    }
}

/// Episode `id` with its title and subtitles; `NotFound` without it.
pub struct GetEpisode {
    pub guard: BaseGuard,
    pub id: EpisodeId,
}

impl Processor<GetEpisode> for LibraryService {
    type Output = EpisodeDetail;
    type Error = Error;

    #[tracing::instrument(name = "Service:GetEpisode", skip_all, err, fields(identity = %input.guard.subject().caller.subject()))]
    async fn process(&self, input: GetEpisode) -> Result<EpisodeDetail, Error> {
        let episode = self.episode(input.id).await?;
        let title = self.title(episode.title_id).await?;
        let live = self
            .db
            .process(FindLiveSubmission { episode: input.id })
            .await?;
        let subtitles = self.db.process(ListSubtitles { episode: input.id }).await?;
        Ok(EpisodeDetail {
            title,
            episode: EpisodeView::new(episode, live.as_ref()),
            subtitles,
        })
    }
}

/// Add an episode to `title`. An empty name is the one the title's metadata
/// provider gives that number, if any. `InvalidInput` for a number over
/// 9999 or a name over 200 characters, `NotFound` for an unknown title,
/// [`Error::EpisodeNumberTaken`] for a number the title has.
pub struct CreateEpisode {
    pub guard: ManageGuard,
    pub title: TitleId,
    pub number: u32,
    pub name: String,
}

impl Processor<CreateEpisode> for LibraryService {
    type Output = EpisodeView;
    type Error = Error;

    #[tracing::instrument(name = "Service:CreateEpisode", skip_all, err, fields(identity = %input.guard.subject().caller.subject()))]
    async fn process(&self, input: CreateEpisode) -> Result<EpisodeView, Error> {
        let (number, mut name) = episode_fields(input.number, &input.name)?;
        if name.is_empty()
            && let Some(source) = self
                .db
                .process(FindTitleSource { title: input.title })
                .await?
            && let Some(known) = source
                .episode_names
                .0
                .into_iter()
                .find(|episode| episode.number == input.number)
        {
            name = known.name;
        }
        let episode = self
            .db
            .process(InsertEpisode {
                id: EpisodeId::generate(),
                title: input.title,
                number,
                name,
            })
            .await
            .map_err(episode_error)?;
        Ok(EpisodeView::new(episode, None))
    }
}

/// Renumber and rename episode `id`; as [`CreateEpisode`].
pub struct UpdateEpisode {
    pub guard: ManageGuard,
    pub id: EpisodeId,
    pub number: u32,
    pub name: String,
}

impl Processor<UpdateEpisode> for LibraryService {
    type Output = EpisodeView;
    type Error = Error;

    #[tracing::instrument(name = "Service:UpdateEpisode", skip_all, err, fields(identity = %input.guard.subject().caller.subject()))]
    async fn process(&self, input: UpdateEpisode) -> Result<EpisodeView, Error> {
        let (number, name) = episode_fields(input.number, &input.name)?;
        let episode = self
            .db
            .process(UpdateEpisodeRow {
                id: input.id,
                number,
                name,
            })
            .await
            .map_err(episode_error)?
            .ok_or(base::Error::NotFound)?;
        let live = self
            .db
            .process(FindLiveSubmission { episode: input.id })
            .await?;
        Ok(EpisodeView::new(episode, live.as_ref()))
    }
}

/// Delete episode `id` with its video and subtitles. [`Error::InUse`]
/// while its video is being processed; `NotFound` without it.
pub struct DeleteEpisode {
    pub guard: ManageGuard,
    pub id: EpisodeId,
}

impl Processor<DeleteEpisode> for LibraryService {
    type Output = ();
    type Error = Error;

    #[tracing::instrument(name = "Service:DeleteEpisode", skip_all, err, fields(identity = %input.guard.subject().caller.subject()))]
    async fn process(&self, input: DeleteEpisode) -> Result<(), Error> {
        self.delete_episode(input.id).await
    }
}

/// Delete `episode`'s ready video, so another can be submitted.
/// [`Error::InUse`] while one is being processed; `NotFound` without a
/// ready one.
pub struct RemoveVideo {
    pub guard: ManageGuard,
    pub episode: EpisodeId,
}

impl Processor<RemoveVideo> for LibraryService {
    type Output = ();
    type Error = Error;

    #[tracing::instrument(name = "Service:RemoveVideo", skip_all, err, fields(identity = %input.guard.subject().caller.subject()))]
    async fn process(&self, input: RemoveVideo) -> Result<(), Error> {
        let live = self
            .db
            .process(FindLiveSubmission {
                episode: input.episode,
            })
            .await?
            .ok_or(base::Error::NotFound)?;
        if live.state != SubmissionState::Ready {
            return Err(Error::InUse);
        }
        let store = self.bucket.platform().await?.store;
        delete_media(store.as_ref(), live.id).await?;
        self.db
            .process(DeleteSubmission {
                id: live.id,
                state: SubmissionState::Ready,
            })
            .await?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_and_numbers_are_bounded() {
        assert_eq!(title_name("  Tenbin ").ok().as_deref(), Some("Tenbin"));
        assert!(title_name("   ").is_err());
        assert!(title_name(&"字".repeat(200)).is_ok());
        assert!(title_name(&"字".repeat(201)).is_err());
        assert_eq!(
            episode_fields(9999, " x ").ok(),
            Some((9999, "x".to_owned()))
        );
        assert_eq!(episode_fields(0, "").ok(), Some((0, String::new())));
        assert!(episode_fields(10000, "").is_err());
        assert!(episode_fields(1, &"a".repeat(201)).is_err());
    }

    #[test]
    fn facts_are_trimmed_and_bounded() {
        let tags =
            |tags: &[&str]| -> Vec<String> { tags.iter().map(|tag| (*tag).to_owned()).collect() };
        assert_eq!(
            title_facts(
                " 天秤 ",
                " s\n",
                Some(1870),
                " Anime ",
                &tags(&[" b", "a", "b "])
            )
            .ok(),
            Some(TitleFacts {
                original_name: "天秤".to_owned(),
                synopsis: "s".to_owned(),
                year: Some(1870),
                category: "Anime".to_owned(),
                tags: tags(&["b", "a"]),
            })
        );
        let accepted =
            |original: usize, synopsis: usize, year: i32, category: usize, tag: usize| {
                title_facts(
                    &"字".repeat(original),
                    &"字".repeat(synopsis),
                    Some(year),
                    &"字".repeat(category),
                    &["字".repeat(tag)],
                )
                .is_ok()
            };
        assert!(accepted(200, 5000, 2200, 40, 40));
        assert!(!accepted(201, 5000, 2200, 40, 40));
        assert!(!accepted(200, 5001, 2200, 40, 40));
        assert!(!accepted(200, 5000, 2201, 40, 40));
        assert!(!accepted(200, 5000, 1869, 40, 40));
        assert!(!accepted(200, 5000, 2200, 41, 40));
        assert!(!accepted(200, 5000, 2200, 40, 41));
        assert!(!accepted(200, 5000, 2200, 40, 0));
        assert!(title_facts("", "", None, "", &tags(&["a,b"])).is_err());
        let many: Vec<String> = (0..31).map(|index| format!("tag {index}")).collect();
        assert!(title_facts("", "", None, "", &many).is_err());
        assert!(title_facts("", "", None, "", many.get(..30).unwrap_or_default()).is_ok());
    }

    #[test]
    fn a_video_is_processing_until_it_is_ready() {
        assert_eq!(VideoState::of(None), VideoState::None);
        assert_eq!(
            VideoState::of(Some(SubmissionState::Receiving)),
            VideoState::Processing
        );
        assert_eq!(
            VideoState::of(Some(SubmissionState::Packaging)),
            VideoState::Processing
        );
        assert_eq!(
            VideoState::of(Some(SubmissionState::Ready)),
            VideoState::Ready
        );
        assert_eq!(
            VideoState::of(Some(SubmissionState::Failed)),
            VideoState::None
        );
    }
}
