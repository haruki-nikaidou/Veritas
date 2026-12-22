//! The `home_agent.search_backend` table: the web search backend. At most
//! one row; without one, there is no search.

use sqlx::encode::IsNull;
use sqlx::error::BoxDynError;
use sqlx::postgres::{PgArgumentBuffer, PgTypeInfo, PgValueRef};
use sqlx::{Decode, Encode, PgConnection, Postgres, Type};
use time::PrimitiveDateTime;
use type_safe_data::encryption::{DefaultSymmetricEncryption, EncryptedString};
use wakuwaku::entity::sqlx::backend::PgSource;
use wakuwaku::entity::{Entity, Execute, Query, Read, Write};

/// An encrypted search API key.
pub type ApiKey = EncryptedString<DefaultSymmetricEncryption>;

/// Associated data of the backend's encrypted API key.
pub const API_KEY_ASSOCIATED_DATA: &[u8] = b"home_agent.search_backend.api_key";

/// Which search service answers.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SearchProvider {
    /// A SearXNG instance, usually on the LAN, at its own address.
    Searxng,
    /// The Brave Search API, with a subscription key.
    Brave,
}

impl SearchProvider {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Searxng => "searxng",
            Self::Brave => "brave",
        }
    }
}

impl Type<Postgres> for SearchProvider {
    fn type_info() -> PgTypeInfo {
        <&str as Type<Postgres>>::type_info()
    }

    fn compatible(ty: &PgTypeInfo) -> bool {
        <&str as Type<Postgres>>::compatible(ty)
    }
}

impl Encode<'_, Postgres> for SearchProvider {
    fn encode_by_ref(&self, buf: &mut PgArgumentBuffer) -> Result<IsNull, BoxDynError> {
        <&str as Encode<Postgres>>::encode(self.as_str(), buf)
    }
}

impl<'r> Decode<'r, Postgres> for SearchProvider {
    fn decode(value: PgValueRef<'r>) -> Result<Self, BoxDynError> {
        match <&str as Decode<Postgres>>::decode(value)? {
            "searxng" => Ok(Self::Searxng),
            "brave" => Ok(Self::Brave),
            other => Err(format!("unknown search provider {other:?}").into()),
        }
    }
}

/// The row of `home_agent.search_backend`. SearXNG has a `base_url` and no
/// key; Brave has a key and no `base_url`.
#[derive(Debug, Clone)]
pub struct SearchBackendEntity {
    pub provider: SearchProvider,
    pub base_url: Option<String>,
    pub api_key_encrypted: Option<ApiKey>,
    /// UTC.
    pub updated_at: PrimitiveDateTime,
}

impl Entity for SearchBackendEntity {}

/// The backend, if one is set.
#[derive(Debug, Clone, Copy)]
pub struct FindSearchBackend;

impl Query for FindSearchBackend {
    type Effect = Read<SearchBackendEntity>;
}

impl Execute<PgSource> for FindSearchBackend {
    type Output = Option<SearchBackendEntity>;
    type Error = sqlx::Error;

    #[tracing::instrument(name = "SQL:FindSearchBackend", skip_all, err)]
    async fn execute(self, conn: &mut PgConnection) -> Result<Self::Output, Self::Error> {
        sqlx::query_as!(
            SearchBackendEntity,
            r#"SELECT "provider" AS "provider: SearchProvider", "base_url",
                   "api_key_encrypted" AS "api_key_encrypted: ApiKey", "updated_at"
               FROM "home_agent"."search_backend""#,
        )
        .fetch_optional(conn)
        .await
    }
}

/// Set the backend at `at`. With `keep_key`, a stored key stays and
/// `api_key` is ignored; otherwise `api_key` replaces it.
#[derive(Debug)]
pub struct UpsertSearchBackend {
    pub provider: SearchProvider,
    pub base_url: Option<String>,
    pub api_key: Option<ApiKey>,
    pub keep_key: bool,
    /// UTC.
    pub at: PrimitiveDateTime,
}

impl Query for UpsertSearchBackend {
    type Effect = Write<SearchBackendEntity>;
}

impl Execute<PgSource> for UpsertSearchBackend {
    type Output = SearchBackendEntity;
    type Error = sqlx::Error;

    #[tracing::instrument(name = "SQL:UpsertSearchBackend", skip_all, err)]
    async fn execute(self, conn: &mut PgConnection) -> Result<Self::Output, Self::Error> {
        if self.keep_key {
            sqlx::query_as!(
                SearchBackendEntity,
                r#"INSERT INTO "home_agent"."search_backend" ("provider", "base_url", "updated_at")
                   VALUES ($1, $2, $3)
                   ON CONFLICT ("id") DO UPDATE SET "provider" = EXCLUDED."provider",
                       "base_url" = EXCLUDED."base_url", "updated_at" = EXCLUDED."updated_at"
                   RETURNING "provider" AS "provider: SearchProvider", "base_url",
                       "api_key_encrypted" AS "api_key_encrypted: ApiKey", "updated_at""#,
                self.provider as SearchProvider,
                self.base_url,
                self.at,
            )
            .fetch_one(conn)
            .await
        } else {
            sqlx::query_as!(
                SearchBackendEntity,
                r#"INSERT INTO "home_agent"."search_backend"
                       ("provider", "base_url", "api_key_encrypted", "updated_at")
                   VALUES ($1, $2, $3, $4)
                   ON CONFLICT ("id") DO UPDATE SET "provider" = EXCLUDED."provider",
                       "base_url" = EXCLUDED."base_url",
                       "api_key_encrypted" = EXCLUDED."api_key_encrypted",
                       "updated_at" = EXCLUDED."updated_at"
                   RETURNING "provider" AS "provider: SearchProvider", "base_url",
                       "api_key_encrypted" AS "api_key_encrypted: ApiKey", "updated_at""#,
                self.provider as SearchProvider,
                self.base_url,
                self.api_key as Option<ApiKey>,
                self.at,
            )
            .fetch_one(conn)
            .await
        }
    }
}

/// Remove the backend, turning search off; whether one was set.
#[derive(Debug, Clone, Copy)]
pub struct DeleteSearchBackend;

impl Query for DeleteSearchBackend {
    type Effect = Write<SearchBackendEntity>;
}

impl Execute<PgSource> for DeleteSearchBackend {
    type Output = bool;
    type Error = sqlx::Error;

    #[tracing::instrument(name = "SQL:DeleteSearchBackend", skip_all, err)]
    async fn execute(self, conn: &mut PgConnection) -> Result<Self::Output, Self::Error> {
        let done = sqlx::query!(r#"DELETE FROM "home_agent"."search_backend""#)
            .execute(conn)
            .await?;
        Ok(done.rows_affected() > 0)
    }
}
