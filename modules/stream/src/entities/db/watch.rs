//! The `stream.watch` table: how far each member is in each episode they
//! opened, and what follows from it.

use super::episode::{EpisodeEntity, EpisodeId};
use super::submission::SubmissionEntity;
use super::title::{TitleEntity, TitleId};
use membership::entities::db::member::MemberId;
use sqlx::PgConnection;
use time::PrimitiveDateTime;
use uuid::Uuid;
use wakuwaku::entity::sqlx::backend::PgSource;
use wakuwaku::entity::{Entity, Execute, Query, Read, Write};

/// A row of `stream.watch`: `position_ms` is within `0..=duration_ms`.
#[derive(Debug, Clone)]
pub struct WatchEntity {
    pub member_id: MemberId,
    pub episode_id: EpisodeId,
    pub position_ms: i64,
    /// The video's length when the position was reported.
    pub duration_ms: i64,
    /// Watched to the end, which the table computes.
    pub finished: bool,
    /// UTC.
    pub watched_at: PrimitiveDateTime,
}

impl Entity for WatchEntity {}

/// Record how far `member` is in `episode`, at `at`.
#[derive(Debug, Clone, Copy)]
pub struct UpsertWatch {
    pub member: MemberId,
    pub episode: EpisodeId,
    pub position_ms: i64,
    pub duration_ms: i64,
    /// UTC.
    pub at: PrimitiveDateTime,
}

impl Query for UpsertWatch {
    type Effect = Write<WatchEntity>;
}

impl Execute<PgSource> for UpsertWatch {
    type Output = ();
    type Error = sqlx::Error;

    #[tracing::instrument(name = "SQL:UpsertWatch", skip_all, err)]
    async fn execute(self, conn: &mut PgConnection) -> Result<Self::Output, Self::Error> {
        sqlx::query!(
            r#"INSERT INTO "stream"."watch" ("member_id", "episode_id", "position_ms", "duration_ms",
                   "watched_at")
               VALUES ($1, $2, $3, $4, $5)
               ON CONFLICT ("member_id", "episode_id") DO UPDATE SET "position_ms" = $3,
                   "duration_ms" = $4, "watched_at" = $5"#,
            self.member as MemberId,
            self.episode as EpisodeId,
            self.position_ms,
            self.duration_ms,
            self.at,
        )
        .execute(conn)
        .await?;
        Ok(())
    }
}

/// How far `member` is in `episode`; `None` when they never opened it.
#[derive(Debug, Clone, Copy)]
pub struct FindWatch {
    pub member: MemberId,
    pub episode: EpisodeId,
}

impl Query for FindWatch {
    type Effect = Read<WatchEntity>;
}

impl Execute<PgSource> for FindWatch {
    type Output = Option<WatchEntity>;
    type Error = sqlx::Error;

    #[tracing::instrument(name = "SQL:FindWatch", skip_all, err)]
    async fn execute(self, conn: &mut PgConnection) -> Result<Self::Output, Self::Error> {
        sqlx::query_as!(
            WatchEntity,
            r#"SELECT "member_id" AS "member_id: MemberId", "episode_id" AS "episode_id: EpisodeId",
                   "position_ms", "duration_ms", "finished", "watched_at"
               FROM "stream"."watch" WHERE "member_id" = $1 AND "episode_id" = $2"#,
            self.member as MemberId,
            self.episode as EpisodeId,
        )
        .fetch_optional(conn)
        .await
    }
}

/// How far `member` is in each episode of `title` they opened, by number.
#[derive(Debug, Clone, Copy)]
pub struct ListTitleWatches {
    pub member: MemberId,
    pub title: TitleId,
}

impl Query for ListTitleWatches {
    type Effect = (Read<WatchEntity>, Read<EpisodeEntity>);
}

impl Execute<PgSource> for ListTitleWatches {
    type Output = Vec<WatchEntity>;
    type Error = sqlx::Error;

    #[tracing::instrument(name = "SQL:ListTitleWatches", skip_all, err)]
    async fn execute(self, conn: &mut PgConnection) -> Result<Self::Output, Self::Error> {
        sqlx::query_file_as!(
            WatchEntity,
            "sql/list_title_watches.sql",
            self.member as MemberId,
            self.title as TitleId,
        )
        .fetch_all(conn)
        .await
    }
}

/// Where a member goes on in a title.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ContinueRow {
    pub title_id: TitleId,
    pub episode_id: EpisodeId,
    pub number: i32,
    pub name: String,
    /// Where in the episode; 0 for one not started.
    pub position_ms: i64,
    pub duration_ms: i64,
    /// UTC; when the member last watched the title.
    pub watched_at: PrimitiveDateTime,
    /// The submission of the episode, when it has a thumbnail.
    pub thumbnail_id: Option<Uuid>,
}

/// Where `member` goes on in each title they watch, or in `title` alone,
/// the last watched first: the episode they were in at its position, or
/// after its end the next one with a ready video. A title without such an
/// episode is left out.
#[derive(Debug, Clone, Copy)]
pub struct ListContinueWatching {
    pub member: MemberId,
    pub title: Option<TitleId>,
    pub limit: i64,
}

impl Query for ListContinueWatching {
    type Effect = (
        Read<WatchEntity>,
        Read<EpisodeEntity>,
        Read<SubmissionEntity>,
    );
}

impl Execute<PgSource> for ListContinueWatching {
    type Output = Vec<ContinueRow>;
    type Error = sqlx::Error;

    #[tracing::instrument(name = "SQL:ListContinueWatching", skip_all, err)]
    async fn execute(self, conn: &mut PgConnection) -> Result<Self::Output, Self::Error> {
        sqlx::query_file_as!(
            ContinueRow,
            "sql/list_continue_watching.sql",
            self.member as MemberId,
            self.title.map(|title| title.0) as Option<Uuid>,
            self.limit,
        )
        .fetch_all(conn)
        .await
    }
}

/// A title a member watched.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HistoryRow {
    pub title_id: TitleId,
    /// The episode they watched last.
    pub episode_id: EpisodeId,
    pub number: i32,
    pub name: String,
    /// How many of its episodes they opened.
    pub episodes_watched: i64,
    /// UTC.
    pub watched_at: PrimitiveDateTime,
}

/// Every title `member` watched, the last watched first.
#[derive(Debug, Clone, Copy)]
pub struct ListWatchHistory {
    pub member: MemberId,
}

impl Query for ListWatchHistory {
    type Effect = (Read<WatchEntity>, Read<EpisodeEntity>);
}

impl Execute<PgSource> for ListWatchHistory {
    type Output = Vec<HistoryRow>;
    type Error = sqlx::Error;

    #[tracing::instrument(name = "SQL:ListWatchHistory", skip_all, err)]
    async fn execute(self, conn: &mut PgConnection) -> Result<Self::Output, Self::Error> {
        sqlx::query_file_as!(
            HistoryRow,
            "sql/list_watch_history.sql",
            self.member as MemberId,
        )
        .fetch_all(conn)
        .await
    }
}

/// The titles `member` has not opened and can watch that share a tag or the
/// category of those they have, the closest first.
#[derive(Debug, Clone, Copy)]
pub struct ListSimilarTitles {
    pub member: MemberId,
    pub limit: i64,
}

impl Query for ListSimilarTitles {
    type Effect = (
        Read<WatchEntity>,
        Read<TitleEntity>,
        Read<EpisodeEntity>,
        Read<SubmissionEntity>,
    );
}

impl Execute<PgSource> for ListSimilarTitles {
    type Output = Vec<TitleId>;
    type Error = sqlx::Error;

    #[tracing::instrument(name = "SQL:ListSimilarTitles", skip_all, err)]
    async fn execute(self, conn: &mut PgConnection) -> Result<Self::Output, Self::Error> {
        sqlx::query_file_scalar!(
            "sql/list_similar_titles.sql",
            self.member as MemberId,
            self.limit,
        )
        .fetch_all(conn)
        .await
    }
}
