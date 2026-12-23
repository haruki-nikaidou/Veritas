//! The `stream.subtitle` table: external subtitle files of episodes,
//! stored as WebVTT in the platform bucket.

use super::episode::EpisodeId;
use super::title::TitleId;
use sqlx::PgConnection;
use time::PrimitiveDateTime;
use uuid::Uuid;
use wakuwaku::entity::sqlx::backend::PgSource;
use wakuwaku::entity::{Entity, Execute, Query, Read, Write};

/// A row of `stream.subtitle`.
#[derive(Debug, Clone)]
pub struct SubtitleEntity {
    pub id: Uuid,
    pub episode_id: EpisodeId,
    /// A BCP 47 language tag.
    pub language: String,
    /// 1 to 100 characters.
    pub label: String,
    /// The stored WebVTT's size.
    pub size_bytes: i64,
    /// UTC.
    pub created_at: PrimitiveDateTime,
}

impl Entity for SubtitleEntity {}

/// Add a subtitle. An unknown episode is a foreign key violation.
#[derive(Debug, Clone)]
pub struct InsertSubtitle {
    pub id: Uuid,
    pub episode: EpisodeId,
    pub language: String,
    pub label: String,
    pub size_bytes: i64,
}

impl Query for InsertSubtitle {
    type Effect = Write<SubtitleEntity>;
}

impl Execute<PgSource> for InsertSubtitle {
    type Output = SubtitleEntity;
    type Error = sqlx::Error;

    #[tracing::instrument(name = "SQL:InsertSubtitle", skip_all, err)]
    async fn execute(self, conn: &mut PgConnection) -> Result<Self::Output, Self::Error> {
        sqlx::query_as!(
            SubtitleEntity,
            r#"INSERT INTO "stream"."subtitle" ("id", "episode_id", "language", "label", "size_bytes")
               VALUES ($1, $2, $3, $4, $5)
               RETURNING "id", "episode_id" AS "episode_id: EpisodeId", "language", "label",
                   "size_bytes", "created_at""#,
            self.id,
            self.episode as EpisodeId,
            self.language,
            self.label,
            self.size_bytes,
        )
        .fetch_one(conn)
        .await
    }
}

/// Subtitle `id`.
#[derive(Debug, Clone, Copy)]
pub struct FindSubtitle {
    pub id: Uuid,
}

impl Query for FindSubtitle {
    type Effect = Read<SubtitleEntity>;
}

impl Execute<PgSource> for FindSubtitle {
    type Output = Option<SubtitleEntity>;
    type Error = sqlx::Error;

    #[tracing::instrument(name = "SQL:FindSubtitle", skip_all, err)]
    async fn execute(self, conn: &mut PgConnection) -> Result<Self::Output, Self::Error> {
        sqlx::query_as!(
            SubtitleEntity,
            r#"SELECT "id", "episode_id" AS "episode_id: EpisodeId", "language", "label",
                   "size_bytes", "created_at"
               FROM "stream"."subtitle" WHERE "id" = $1"#,
            self.id,
        )
        .fetch_optional(conn)
        .await
    }
}

/// The subtitles of `episode`, by language and label.
#[derive(Debug, Clone, Copy)]
pub struct ListSubtitles {
    pub episode: EpisodeId,
}

impl Query for ListSubtitles {
    type Effect = Read<SubtitleEntity>;
}

impl Execute<PgSource> for ListSubtitles {
    type Output = Vec<SubtitleEntity>;
    type Error = sqlx::Error;

    #[tracing::instrument(name = "SQL:ListSubtitles", skip_all, err)]
    async fn execute(self, conn: &mut PgConnection) -> Result<Self::Output, Self::Error> {
        sqlx::query_as!(
            SubtitleEntity,
            r#"SELECT "id", "episode_id" AS "episode_id: EpisodeId", "language", "label",
                   "size_bytes", "created_at"
               FROM "stream"."subtitle" WHERE "episode_id" = $1
               ORDER BY "language", "label""#,
            self.episode as EpisodeId,
        )
        .fetch_all(conn)
        .await
    }
}

/// The subtitles of every episode of `title`, by language and label.
#[derive(Debug, Clone, Copy)]
pub struct ListTitleSubtitles {
    pub title: TitleId,
}

impl Query for ListTitleSubtitles {
    type Effect = Read<SubtitleEntity>;
}

impl Execute<PgSource> for ListTitleSubtitles {
    type Output = Vec<SubtitleEntity>;
    type Error = sqlx::Error;

    #[tracing::instrument(name = "SQL:ListTitleSubtitles", skip_all, err)]
    async fn execute(self, conn: &mut PgConnection) -> Result<Self::Output, Self::Error> {
        sqlx::query_file_as!(
            SubtitleEntity,
            "sql/list_title_subtitles.sql",
            self.title as TitleId
        )
        .fetch_all(conn)
        .await
    }
}

/// Forget subtitle `id`; whether it existed.
#[derive(Debug, Clone, Copy)]
pub struct DeleteSubtitle {
    pub id: Uuid,
}

impl Query for DeleteSubtitle {
    type Effect = Write<SubtitleEntity>;
}

impl Execute<PgSource> for DeleteSubtitle {
    type Output = bool;
    type Error = sqlx::Error;

    #[tracing::instrument(name = "SQL:DeleteSubtitle", skip_all, err)]
    async fn execute(self, conn: &mut PgConnection) -> Result<Self::Output, Self::Error> {
        let done = sqlx::query!(
            r#"DELETE FROM "stream"."subtitle" WHERE "id" = $1"#,
            self.id
        )
        .execute(conn)
        .await?;
        Ok(done.rows_affected() > 0)
    }
}
