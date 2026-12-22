//! The `stream.title_source` table: what a metadata provider said about a
//! linked title.

use super::title::TitleId;
use serde::{Deserialize, Serialize};
use sqlx::PgConnection;
use sqlx::types::Json;
use time::PrimitiveDateTime;
use wakuwaku::entity::sqlx::backend::PgSource;
use wakuwaku::entity::{Entity, Execute, Query, Read, Write};

/// Where metadata comes from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Provider {
    /// <https://anidb.net>: anime.
    Anidb,
    /// <https://www.themoviedb.org>: films and series.
    Tmdb,
}

impl Provider {
    /// The provider named `name`.
    pub fn parse(name: &str) -> Option<Self> {
        [Self::Anidb, Self::Tmdb]
            .into_iter()
            .find(|provider| provider.as_str() == name)
    }

    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Anidb => "anidb",
            Self::Tmdb => "tmdb",
        }
    }
}

text_enum!(Provider, "metadata provider");

/// The name a provider gives an episode.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProviderEpisode {
    pub number: u32,
    pub name: String,
}

/// A row of `stream.title_source`: it exists exactly while the title is
/// linked to the provider's entry.
#[derive(Debug, Clone)]
pub struct TitleSourceEntity {
    pub title_id: TitleId,
    pub provider: Provider,
    /// AniDB: the anime's ID; TMDB: `movie/<id>` or `tv/<id>/<season>`.
    pub reference: String,
    pub aliases: Vec<String>,
    /// Empty for none.
    pub suggested_category: String,
    pub suggested_tags: Vec<String>,
    pub episode_names: Json<Vec<ProviderEpisode>>,
    /// UTC.
    pub fetched_at: PrimitiveDateTime,
}

impl Entity for TitleSourceEntity {}

/// The provider's entry `title` is linked to.
#[derive(Debug, Clone, Copy)]
pub struct FindTitleSource {
    pub title: TitleId,
}

impl Query for FindTitleSource {
    type Effect = Read<TitleSourceEntity>;
}

impl Execute<PgSource> for FindTitleSource {
    type Output = Option<TitleSourceEntity>;
    type Error = sqlx::Error;

    #[tracing::instrument(name = "SQL:FindTitleSource", skip_all, err)]
    async fn execute(self, conn: &mut PgConnection) -> Result<Self::Output, Self::Error> {
        sqlx::query_as!(
            TitleSourceEntity,
            r#"SELECT "title_id" AS "title_id: TitleId", "provider" AS "provider: Provider",
                   "reference", "aliases", "suggested_category", "suggested_tags",
                   "episode_names" AS "episode_names: Json<Vec<ProviderEpisode>>", "fetched_at"
               FROM "stream"."title_source" WHERE "title_id" = $1"#,
            self.title as TitleId,
        )
        .fetch_optional(conn)
        .await
    }
}

/// Link `title` to a provider's entry as fetched at `at`, replacing any
/// link. An unknown title is a foreign key violation.
#[derive(Debug, Clone)]
pub struct UpsertTitleSource {
    pub title: TitleId,
    pub provider: Provider,
    pub reference: String,
    pub aliases: Vec<String>,
    pub suggested_category: String,
    pub suggested_tags: Vec<String>,
    pub episode_names: Vec<ProviderEpisode>,
    /// UTC.
    pub at: PrimitiveDateTime,
}

impl Query for UpsertTitleSource {
    type Effect = Write<TitleSourceEntity>;
}

impl Execute<PgSource> for UpsertTitleSource {
    type Output = ();
    type Error = sqlx::Error;

    #[tracing::instrument(name = "SQL:UpsertTitleSource", skip_all, err)]
    async fn execute(self, conn: &mut PgConnection) -> Result<Self::Output, Self::Error> {
        sqlx::query!(
            r#"INSERT INTO "stream"."title_source" ("title_id", "provider", "reference", "aliases",
                   "suggested_category", "suggested_tags", "episode_names", "fetched_at")
               VALUES ($1, $2, $3, $4, $5, $6, $7, $8)
               ON CONFLICT ("title_id") DO UPDATE SET "provider" = EXCLUDED."provider",
                   "reference" = EXCLUDED."reference", "aliases" = EXCLUDED."aliases",
                   "suggested_category" = EXCLUDED."suggested_category",
                   "suggested_tags" = EXCLUDED."suggested_tags",
                   "episode_names" = EXCLUDED."episode_names", "fetched_at" = EXCLUDED."fetched_at""#,
            self.title as TitleId,
            self.provider as Provider,
            self.reference,
            &self.aliases,
            self.suggested_category,
            &self.suggested_tags,
            Json(self.episode_names) as Json<Vec<ProviderEpisode>>,
            self.at,
        )
        .execute(conn)
        .await?;
        Ok(())
    }
}

/// Unlink `title`; whether it was linked.
#[derive(Debug, Clone, Copy)]
pub struct DeleteTitleSource {
    pub title: TitleId,
}

impl Query for DeleteTitleSource {
    type Effect = Write<TitleSourceEntity>;
}

impl Execute<PgSource> for DeleteTitleSource {
    type Output = bool;
    type Error = sqlx::Error;

    #[tracing::instrument(name = "SQL:DeleteTitleSource", skip_all, err)]
    async fn execute(self, conn: &mut PgConnection) -> Result<Self::Output, Self::Error> {
        let done = sqlx::query!(
            r#"DELETE FROM "stream"."title_source" WHERE "title_id" = $1"#,
            self.title as TitleId,
        )
        .execute(conn)
        .await?;
        Ok(done.rows_affected() > 0)
    }
}
