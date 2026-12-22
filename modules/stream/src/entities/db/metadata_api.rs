//! The `stream.metadata_api` table: the metadata providers' settings. At
//! most one row; without one, both providers are off.

use sqlx::PgConnection;
use time::PrimitiveDateTime;
use type_safe_data::encryption::{DefaultSymmetricEncryption, EncryptedString};
use wakuwaku::entity::sqlx::backend::PgSource;
use wakuwaku::entity::{Entity, Execute, Query, Read, Write};

/// TMDB's API read access token, encrypted under `MAILER_SECRET_KEY`.
pub type TmdbToken = EncryptedString<DefaultSymmetricEncryption>;

/// Associated data of the encrypted TMDB token.
pub const TMDB_TOKEN_ASSOCIATED_DATA: &[u8] = b"stream.metadata_api.tmdb_token";

/// The row of `stream.metadata_api`.
#[derive(Debug, Clone)]
pub struct MetadataApiEntity {
    /// The client registered at AniDB; empty: AniDB is off.
    pub anidb_client: String,
    /// At least 1.
    pub anidb_client_version: i32,
    /// `None`: TMDB is off.
    pub tmdb_token_encrypted: Option<TmdbToken>,
    /// A BCP 47 tag.
    pub language: String,
    /// UTC; the last attempt to download AniDB's title list.
    pub anidb_titles_tried_at: Option<PrimitiveDateTime>,
    /// UTC; the last download that succeeded.
    pub anidb_titles_loaded_at: Option<PrimitiveDateTime>,
    /// UTC.
    pub updated_at: PrimitiveDateTime,
}

impl Entity for MetadataApiEntity {}

/// The settings, if any are saved.
#[derive(Debug, Clone, Copy)]
pub struct FindMetadataApi;

impl Query for FindMetadataApi {
    type Effect = Read<MetadataApiEntity>;
}

impl Execute<PgSource> for FindMetadataApi {
    type Output = Option<MetadataApiEntity>;
    type Error = sqlx::Error;

    #[tracing::instrument(name = "SQL:FindMetadataApi", skip_all, err)]
    async fn execute(self, conn: &mut PgConnection) -> Result<Self::Output, Self::Error> {
        sqlx::query_as!(
            MetadataApiEntity,
            r#"SELECT "anidb_client", "anidb_client_version",
                   "tmdb_token_encrypted" AS "tmdb_token_encrypted: TmdbToken", "language",
                   "anidb_titles_tried_at", "anidb_titles_loaded_at", "updated_at"
               FROM "stream"."metadata_api""#,
        )
        .fetch_optional(conn)
        .await
    }
}

/// What a save does to the TMDB token.
#[derive(Debug)]
pub enum TokenChange {
    /// The stored one stays, or none does.
    Keep,
    Set(TmdbToken),
    /// Turns TMDB off.
    Clear,
}

/// Save the settings at `at`.
#[derive(Debug)]
pub struct UpsertMetadataApi {
    pub anidb_client: String,
    pub anidb_client_version: i32,
    pub language: String,
    pub token: TokenChange,
    /// Forget the last attempt to download AniDB's title list, so the next
    /// one is not held back.
    pub reset_anidb_titles: bool,
    /// UTC.
    pub at: PrimitiveDateTime,
}

impl Query for UpsertMetadataApi {
    type Effect = Write<MetadataApiEntity>;
}

impl Execute<PgSource> for UpsertMetadataApi {
    type Output = MetadataApiEntity;
    type Error = sqlx::Error;

    #[tracing::instrument(name = "SQL:UpsertMetadataApi", skip_all, err)]
    async fn execute(self, conn: &mut PgConnection) -> Result<Self::Output, Self::Error> {
        let token = match self.token {
            TokenChange::Keep => {
                return sqlx::query_as!(
                    MetadataApiEntity,
                    r#"INSERT INTO "stream"."metadata_api" AS "api"
                           ("anidb_client", "anidb_client_version", "language", "updated_at")
                       VALUES ($1, $2, $3, $4)
                       ON CONFLICT ("id") DO UPDATE SET "anidb_client" = EXCLUDED."anidb_client",
                           "anidb_client_version" = EXCLUDED."anidb_client_version",
                           "language" = EXCLUDED."language", "updated_at" = EXCLUDED."updated_at",
                           "anidb_titles_tried_at" =
                               CASE WHEN $5 THEN NULL ELSE "api"."anidb_titles_tried_at" END
                       RETURNING "anidb_client", "anidb_client_version",
                           "tmdb_token_encrypted" AS "tmdb_token_encrypted: TmdbToken", "language",
                           "anidb_titles_tried_at", "anidb_titles_loaded_at", "updated_at""#,
                    self.anidb_client,
                    self.anidb_client_version,
                    self.language,
                    self.at,
                    self.reset_anidb_titles,
                )
                .fetch_one(conn)
                .await;
            }
            TokenChange::Set(token) => Some(token),
            TokenChange::Clear => None,
        };
        sqlx::query_as!(
            MetadataApiEntity,
            r#"INSERT INTO "stream"."metadata_api" AS "api"
                   ("anidb_client", "anidb_client_version", "language", "updated_at",
                    "tmdb_token_encrypted")
               VALUES ($1, $2, $3, $4, $6)
               ON CONFLICT ("id") DO UPDATE SET "anidb_client" = EXCLUDED."anidb_client",
                   "anidb_client_version" = EXCLUDED."anidb_client_version",
                   "language" = EXCLUDED."language", "updated_at" = EXCLUDED."updated_at",
                   "tmdb_token_encrypted" = EXCLUDED."tmdb_token_encrypted",
                   "anidb_titles_tried_at" =
                       CASE WHEN $5 THEN NULL ELSE "api"."anidb_titles_tried_at" END
               RETURNING "anidb_client", "anidb_client_version",
                   "tmdb_token_encrypted" AS "tmdb_token_encrypted: TmdbToken", "language",
                   "anidb_titles_tried_at", "anidb_titles_loaded_at", "updated_at""#,
            self.anidb_client,
            self.anidb_client_version,
            self.language,
            self.at,
            self.reset_anidb_titles,
            token as Option<TmdbToken>,
        )
        .fetch_one(conn)
        .await
    }
}

/// Record that AniDB's title list is about to be downloaded, at `at`.
#[derive(Debug, Clone, Copy)]
pub struct MarkAnidbTitlesTried {
    /// UTC.
    pub at: PrimitiveDateTime,
}

impl Query for MarkAnidbTitlesTried {
    type Effect = Write<MetadataApiEntity>;
}

impl Execute<PgSource> for MarkAnidbTitlesTried {
    type Output = ();
    type Error = sqlx::Error;

    #[tracing::instrument(name = "SQL:MarkAnidbTitlesTried", skip_all, err)]
    async fn execute(self, conn: &mut PgConnection) -> Result<Self::Output, Self::Error> {
        sqlx::query!(
            r#"UPDATE "stream"."metadata_api" SET "anidb_titles_tried_at" = $1"#,
            self.at,
        )
        .execute(conn)
        .await?;
        Ok(())
    }
}

/// Record that AniDB's title list was loaded, at `at`.
#[derive(Debug, Clone, Copy)]
pub struct MarkAnidbTitlesLoaded {
    /// UTC.
    pub at: PrimitiveDateTime,
}

impl Query for MarkAnidbTitlesLoaded {
    type Effect = Write<MetadataApiEntity>;
}

impl Execute<PgSource> for MarkAnidbTitlesLoaded {
    type Output = ();
    type Error = sqlx::Error;

    #[tracing::instrument(name = "SQL:MarkAnidbTitlesLoaded", skip_all, err)]
    async fn execute(self, conn: &mut PgConnection) -> Result<Self::Output, Self::Error> {
        sqlx::query!(
            r#"UPDATE "stream"."metadata_api" SET "anidb_titles_loaded_at" = $1"#,
            self.at,
        )
        .execute(conn)
        .await?;
        Ok(())
    }
}
