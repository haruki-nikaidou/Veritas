//! The `ai_agent.memory_backend` table: the Hindsight server memories go
//! to. At most one row; without one, memory is off.

use crate::entities::db::provider::ApiKey;
use sqlx::PgConnection;
use time::PrimitiveDateTime;
use wakuwaku::entity::sqlx::backend::PgSource;
use wakuwaku::entity::{Entity, Execute, Query, Read, Write};

/// Associated data of the backend's encrypted API key.
pub const API_KEY_ASSOCIATED_DATA: &[u8] = b"ai_agent.memory_backend.api_key";

/// The row of `ai_agent.memory_backend`.
#[derive(Debug, Clone)]
pub struct MemoryBackendEntity {
    pub base_url: String,
    /// `None`: a Hindsight without authentication.
    pub api_key_encrypted: Option<ApiKey>,
    /// Each member's bank is `<bank_prefix>-<member ID>`.
    pub bank_prefix: String,
    /// UTC.
    pub updated_at: PrimitiveDateTime,
}

impl Entity for MemoryBackendEntity {}

/// The backend, if one is set.
#[derive(Debug, Clone, Copy)]
pub struct FindMemoryBackend;

impl Query for FindMemoryBackend {
    type Effect = Read<MemoryBackendEntity>;
}

impl Execute<PgSource> for FindMemoryBackend {
    type Output = Option<MemoryBackendEntity>;
    type Error = sqlx::Error;

    #[tracing::instrument(name = "SQL:FindMemoryBackend", skip_all, err)]
    async fn execute(self, conn: &mut PgConnection) -> Result<Self::Output, Self::Error> {
        sqlx::query_as!(
            MemoryBackendEntity,
            r#"SELECT "base_url", "api_key_encrypted" AS "api_key_encrypted: ApiKey",
                   "bank_prefix", "updated_at"
               FROM "ai_agent"."memory_backend""#,
        )
        .fetch_optional(conn)
        .await
    }
}

/// Set the backend at `at`. With `keep_key`, a stored key stays and
/// `api_key` is ignored; otherwise `api_key` replaces it.
#[derive(Debug)]
pub struct UpsertMemoryBackend {
    pub base_url: String,
    pub api_key: Option<ApiKey>,
    pub keep_key: bool,
    pub bank_prefix: String,
    /// UTC.
    pub at: PrimitiveDateTime,
}

impl Query for UpsertMemoryBackend {
    type Effect = Write<MemoryBackendEntity>;
}

impl Execute<PgSource> for UpsertMemoryBackend {
    type Output = MemoryBackendEntity;
    type Error = sqlx::Error;

    #[tracing::instrument(name = "SQL:UpsertMemoryBackend", skip_all, err)]
    async fn execute(self, conn: &mut PgConnection) -> Result<Self::Output, Self::Error> {
        if self.keep_key {
            sqlx::query_as!(
                MemoryBackendEntity,
                r#"INSERT INTO "ai_agent"."memory_backend" ("base_url", "bank_prefix", "updated_at")
                   VALUES ($1, $2, $3)
                   ON CONFLICT ("id") DO UPDATE SET "base_url" = EXCLUDED."base_url",
                       "bank_prefix" = EXCLUDED."bank_prefix", "updated_at" = EXCLUDED."updated_at"
                   RETURNING "base_url", "api_key_encrypted" AS "api_key_encrypted: ApiKey",
                       "bank_prefix", "updated_at""#,
                self.base_url,
                self.bank_prefix,
                self.at,
            )
            .fetch_one(conn)
            .await
        } else {
            sqlx::query_as!(
                MemoryBackendEntity,
                r#"INSERT INTO "ai_agent"."memory_backend"
                       ("base_url", "api_key_encrypted", "bank_prefix", "updated_at")
                   VALUES ($1, $2, $3, $4)
                   ON CONFLICT ("id") DO UPDATE SET "base_url" = EXCLUDED."base_url",
                       "api_key_encrypted" = EXCLUDED."api_key_encrypted",
                       "bank_prefix" = EXCLUDED."bank_prefix", "updated_at" = EXCLUDED."updated_at"
                   RETURNING "base_url", "api_key_encrypted" AS "api_key_encrypted: ApiKey",
                       "bank_prefix", "updated_at""#,
                self.base_url,
                self.api_key as Option<ApiKey>,
                self.bank_prefix,
                self.at,
            )
            .fetch_one(conn)
            .await
        }
    }
}

/// Remove the backend, turning memory off; whether one was set.
#[derive(Debug, Clone, Copy)]
pub struct DeleteMemoryBackend;

impl Query for DeleteMemoryBackend {
    type Effect = Write<MemoryBackendEntity>;
}

impl Execute<PgSource> for DeleteMemoryBackend {
    type Output = bool;
    type Error = sqlx::Error;

    #[tracing::instrument(name = "SQL:DeleteMemoryBackend", skip_all, err)]
    async fn execute(self, conn: &mut PgConnection) -> Result<Self::Output, Self::Error> {
        let done = sqlx::query!(r#"DELETE FROM "ai_agent"."memory_backend""#)
            .execute(conn)
            .await?;
        Ok(done.rows_affected() > 0)
    }
}
