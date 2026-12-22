//! The `stream.episode` table: the episodes of each title.

use super::submission::SubmissionState;
use super::title::TitleId;
use sqlx::PgConnection;
use time::PrimitiveDateTime;
use uuid::Uuid;
use wakuwaku::entity::sqlx::backend::PgSource;
use wakuwaku::entity::{Entity, Execute, Query, Read, Write};

/// The ID of an episode.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, sqlx::Type)]
#[sqlx(transparent)]
pub struct EpisodeId(pub Uuid);

impl EpisodeId {
    /// A fresh, time-ordered ID.
    pub fn generate() -> Self {
        Self(Uuid::now_v7())
    }
}

/// A row of `stream.episode`. No two episodes of a title share a number.
#[derive(Debug, Clone)]
pub struct EpisodeEntity {
    pub id: EpisodeId,
    pub title_id: TitleId,
    /// 0 to 9999.
    pub number: i32,
    /// Empty when the episode has no name of its own; at most 200
    /// characters.
    pub name: String,
    /// UTC.
    pub created_at: PrimitiveDateTime,
}

impl Entity for EpisodeEntity {}

/// Add an episode. An unknown title is a foreign key violation; a number
/// the title has a unique violation of `episode_number`.
#[derive(Debug, Clone)]
pub struct InsertEpisode {
    pub id: EpisodeId,
    pub title: TitleId,
    pub number: i32,
    pub name: String,
}

impl Query for InsertEpisode {
    type Effect = Write<EpisodeEntity>;
}

impl Execute<PgSource> for InsertEpisode {
    type Output = EpisodeEntity;
    type Error = sqlx::Error;

    #[tracing::instrument(name = "SQL:InsertEpisode", skip_all, err)]
    async fn execute(self, conn: &mut PgConnection) -> Result<Self::Output, Self::Error> {
        sqlx::query_as!(
            EpisodeEntity,
            r#"INSERT INTO "stream"."episode" ("id", "title_id", "number", "name")
               VALUES ($1, $2, $3, $4)
               RETURNING "id" AS "id: EpisodeId", "title_id" AS "title_id: TitleId", "number",
                   "name", "created_at""#,
            self.id as EpisodeId,
            self.title as TitleId,
            self.number,
            self.name,
        )
        .fetch_one(conn)
        .await
    }
}

/// Episode `id`.
#[derive(Debug, Clone, Copy)]
pub struct FindEpisode {
    pub id: EpisodeId,
}

impl Query for FindEpisode {
    type Effect = Read<EpisodeEntity>;
}

impl Execute<PgSource> for FindEpisode {
    type Output = Option<EpisodeEntity>;
    type Error = sqlx::Error;

    #[tracing::instrument(name = "SQL:FindEpisode", skip_all, err)]
    async fn execute(self, conn: &mut PgConnection) -> Result<Self::Output, Self::Error> {
        sqlx::query_as!(
            EpisodeEntity,
            r#"SELECT "id" AS "id: EpisodeId", "title_id" AS "title_id: TitleId", "number",
                   "name", "created_at"
               FROM "stream"."episode" WHERE "id" = $1"#,
            self.id as EpisodeId,
        )
        .fetch_optional(conn)
        .await
    }
}

/// Renumber and rename episode `id`; `None` without it. A number the
/// title has is a unique violation of `episode_number`.
#[derive(Debug, Clone)]
pub struct UpdateEpisode {
    pub id: EpisodeId,
    pub number: i32,
    pub name: String,
}

impl Query for UpdateEpisode {
    type Effect = Write<EpisodeEntity>;
}

impl Execute<PgSource> for UpdateEpisode {
    type Output = Option<EpisodeEntity>;
    type Error = sqlx::Error;

    #[tracing::instrument(name = "SQL:UpdateEpisode", skip_all, err)]
    async fn execute(self, conn: &mut PgConnection) -> Result<Self::Output, Self::Error> {
        sqlx::query_as!(
            EpisodeEntity,
            r#"UPDATE "stream"."episode" SET "number" = $2, "name" = $3 WHERE "id" = $1
               RETURNING "id" AS "id: EpisodeId", "title_id" AS "title_id: TitleId", "number",
                   "name", "created_at""#,
            self.id as EpisodeId,
            self.number,
            self.name,
        )
        .fetch_optional(conn)
        .await
    }
}

/// Name the episodes of `title` that have no name: number `numbers[i]` is
/// named `names[i]`. A named episode keeps its name.
#[derive(Debug, Clone)]
pub struct NameEpisodes {
    pub title: TitleId,
    pub numbers: Vec<i32>,
    pub names: Vec<String>,
}

impl Query for NameEpisodes {
    type Effect = Write<EpisodeEntity>;
}

impl Execute<PgSource> for NameEpisodes {
    type Output = ();
    type Error = sqlx::Error;

    #[tracing::instrument(name = "SQL:NameEpisodes", skip_all, err)]
    async fn execute(self, conn: &mut PgConnection) -> Result<Self::Output, Self::Error> {
        sqlx::query_file!(
            "sql/name_episodes.sql",
            self.title as TitleId,
            &self.numbers,
            &self.names,
        )
        .execute(conn)
        .await?;
        Ok(())
    }
}

/// Delete episode `id` with its submissions and subtitles; whether it
/// existed.
#[derive(Debug, Clone, Copy)]
pub struct DeleteEpisode {
    pub id: EpisodeId,
}

impl Query for DeleteEpisode {
    type Effect = Write<EpisodeEntity>;
}

impl Execute<PgSource> for DeleteEpisode {
    type Output = bool;
    type Error = sqlx::Error;

    #[tracing::instrument(name = "SQL:DeleteEpisode", skip_all, err)]
    async fn execute(self, conn: &mut PgConnection) -> Result<Self::Output, Self::Error> {
        let done = sqlx::query!(
            r#"DELETE FROM "stream"."episode" WHERE "id" = $1"#,
            self.id as EpisodeId,
        )
        .execute(conn)
        .await?;
        Ok(done.rows_affected() > 0)
    }
}

/// An episode with the state of its live submission.
#[derive(Debug, Clone)]
pub struct EpisodeRow {
    pub id: EpisodeId,
    pub title_id: TitleId,
    pub number: i32,
    pub name: String,
    /// UTC.
    pub created_at: PrimitiveDateTime,
    /// The state of its submission in `receiving`, `queued`, `packaging`
    /// or `ready`; `None` without one.
    pub state: Option<SubmissionState>,
    /// Set when `state` is `ready`.
    pub duration_ms: Option<i64>,
    /// The submission, when it has a thumbnail.
    pub thumbnail_id: Option<Uuid>,
}

impl EpisodeRow {
    /// The episode without its submission.
    pub fn entity(&self) -> EpisodeEntity {
        EpisodeEntity {
            id: self.id,
            title_id: self.title_id,
            number: self.number,
            name: self.name.clone(),
            created_at: self.created_at,
        }
    }
}

/// The episodes of `title` by number, each once, with its live
/// submission's state.
#[derive(Debug, Clone, Copy)]
pub struct ListEpisodes {
    pub title: TitleId,
}

impl Query for ListEpisodes {
    type Effect = Read<EpisodeEntity>;
}

impl Execute<PgSource> for ListEpisodes {
    type Output = Vec<EpisodeRow>;
    type Error = sqlx::Error;

    #[tracing::instrument(name = "SQL:ListEpisodes", skip_all, err)]
    async fn execute(self, conn: &mut PgConnection) -> Result<Self::Output, Self::Error> {
        sqlx::query_file_as!(EpisodeRow, "sql/list_episodes.sql", self.title as TitleId)
            .fetch_all(conn)
            .await
    }
}
