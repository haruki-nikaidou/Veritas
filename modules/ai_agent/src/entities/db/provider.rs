//! The `ai_agent.provider` table: the LLM provider accounts the operator
//! holds, one per vendor.
//!
//! The API key is stored encrypted and bound to the provider's ID
//! ([`ProviderId::api_key_associated_data`]), so a ciphertext copied into
//! another row fails to decrypt.

use sqlx::PgConnection;
use time::PrimitiveDateTime;
use type_safe_data::encryption::{DefaultSymmetricEncryption, EncryptedString};
use uuid::Uuid;
use wakuwaku::entity::sqlx::backend::PgSource;
use wakuwaku::entity::{Entity, Execute, Query, Read, Write};

/// An encrypted API key.
pub type ApiKey = EncryptedString<DefaultSymmetricEncryption>;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, sqlx::Type)]
#[sqlx(transparent)]
pub struct ProviderId(pub Uuid);

impl ProviderId {
    /// A fresh, time-ordered ID. Generate it before encrypting the new
    /// provider's API key.
    pub fn generate() -> Self {
        Self(Uuid::now_v7())
    }

    /// Associated data of this provider's encrypted API key.
    pub fn api_key_associated_data(self) -> Vec<u8> {
        [b"ai_agent.provider.api_key:".as_slice(), self.0.as_bytes()].concat()
    }
}

/// A row of `ai_agent.provider`. `vendor` is rig's vendor name, non-empty
/// and unique.
#[derive(Debug, Clone)]
pub struct ProviderEntity {
    pub id: ProviderId,
    pub vendor: String,
    /// `None`: the vendor's own API URL.
    pub base_url: Option<String>,
    pub api_key_encrypted: ApiKey,
    /// UTC.
    pub created_at: PrimitiveDateTime,
    /// UTC.
    pub updated_at: PrimitiveDateTime,
}

impl Entity for ProviderEntity {}

/// Every provider, ordered by vendor.
#[derive(Debug, Clone, Copy)]
pub struct ListProviders;

impl Query for ListProviders {
    type Effect = Read<ProviderEntity>;
}

impl Execute<PgSource> for ListProviders {
    type Output = Vec<ProviderEntity>;
    type Error = sqlx::Error;

    #[tracing::instrument(name = "SQL:ListProviders", skip_all, err)]
    async fn execute(self, conn: &mut PgConnection) -> Result<Self::Output, Self::Error> {
        sqlx::query_as!(
            ProviderEntity,
            r#"SELECT "id" AS "id: ProviderId", "vendor", "base_url",
                   "api_key_encrypted" AS "api_key_encrypted: ApiKey", "created_at", "updated_at"
               FROM "ai_agent"."provider"
               ORDER BY "vendor""#,
        )
        .fetch_all(conn)
        .await
    }
}

/// Provider `id`.
#[derive(Debug, Clone, Copy)]
pub struct FindProvider {
    pub id: ProviderId,
}

impl Query for FindProvider {
    type Effect = Read<ProviderEntity>;
}

impl Execute<PgSource> for FindProvider {
    type Output = Option<ProviderEntity>;
    type Error = sqlx::Error;

    #[tracing::instrument(name = "SQL:FindProvider", skip_all, err)]
    async fn execute(self, conn: &mut PgConnection) -> Result<Self::Output, Self::Error> {
        sqlx::query_as!(
            ProviderEntity,
            r#"SELECT "id" AS "id: ProviderId", "vendor", "base_url",
                   "api_key_encrypted" AS "api_key_encrypted: ApiKey", "created_at", "updated_at"
               FROM "ai_agent"."provider"
               WHERE "id" = $1"#,
            self.id as ProviderId,
        )
        .fetch_optional(conn)
        .await
    }
}

/// Add a provider. A vendor that has one already is a unique violation.
#[derive(Debug)]
pub struct InsertProvider {
    /// From [`ProviderId::generate`], the ID `api_key` is bound to.
    pub id: ProviderId,
    pub vendor: String,
    pub base_url: Option<String>,
    pub api_key: ApiKey,
}

impl Query for InsertProvider {
    type Effect = Write<ProviderEntity>;
}

impl Execute<PgSource> for InsertProvider {
    type Output = ProviderEntity;
    type Error = sqlx::Error;

    #[tracing::instrument(name = "SQL:InsertProvider", skip_all, err)]
    async fn execute(self, conn: &mut PgConnection) -> Result<Self::Output, Self::Error> {
        sqlx::query_as!(
            ProviderEntity,
            r#"INSERT INTO "ai_agent"."provider" ("id", "vendor", "base_url", "api_key_encrypted")
               VALUES ($1, $2, $3, $4)
               RETURNING "id" AS "id: ProviderId", "vendor", "base_url",
                   "api_key_encrypted" AS "api_key_encrypted: ApiKey", "created_at", "updated_at""#,
            self.id as ProviderId,
            self.vendor,
            self.base_url,
            self.api_key as ApiKey,
        )
        .fetch_one(conn)
        .await
    }
}

/// Change provider `id`'s base URL at `at`, and its API key unless
/// `api_key` is `None`. The changed row, or `None` if there is none.
#[derive(Debug)]
pub struct UpdateProvider {
    pub id: ProviderId,
    pub base_url: Option<String>,
    pub api_key: Option<ApiKey>,
    /// UTC.
    pub at: PrimitiveDateTime,
}

impl Query for UpdateProvider {
    type Effect = Write<ProviderEntity>;
}

impl Execute<PgSource> for UpdateProvider {
    type Output = Option<ProviderEntity>;
    type Error = sqlx::Error;

    #[tracing::instrument(name = "SQL:UpdateProvider", skip_all, err)]
    async fn execute(self, conn: &mut PgConnection) -> Result<Self::Output, Self::Error> {
        match self.api_key {
            Some(api_key) => {
                sqlx::query_as!(
                    ProviderEntity,
                    r#"UPDATE "ai_agent"."provider"
                       SET "base_url" = $2, "api_key_encrypted" = $3, "updated_at" = $4
                       WHERE "id" = $1
                       RETURNING "id" AS "id: ProviderId", "vendor", "base_url",
                           "api_key_encrypted" AS "api_key_encrypted: ApiKey",
                           "created_at", "updated_at""#,
                    self.id as ProviderId,
                    self.base_url,
                    api_key as ApiKey,
                    self.at,
                )
                .fetch_optional(conn)
                .await
            }
            None => {
                sqlx::query_as!(
                    ProviderEntity,
                    r#"UPDATE "ai_agent"."provider" SET "base_url" = $2, "updated_at" = $3
                       WHERE "id" = $1
                       RETURNING "id" AS "id: ProviderId", "vendor", "base_url",
                           "api_key_encrypted" AS "api_key_encrypted: ApiKey",
                           "created_at", "updated_at""#,
                    self.id as ProviderId,
                    self.base_url,
                    self.at,
                )
                .fetch_optional(conn)
                .await
            }
        }
    }
}

/// Delete provider `id` and its models; whether it existed.
#[derive(Debug, Clone, Copy)]
pub struct DeleteProvider {
    pub id: ProviderId,
}

impl Query for DeleteProvider {
    type Effect = Write<ProviderEntity>;
}

impl Execute<PgSource> for DeleteProvider {
    type Output = bool;
    type Error = sqlx::Error;

    #[tracing::instrument(name = "SQL:DeleteProvider", skip_all, err)]
    async fn execute(self, conn: &mut PgConnection) -> Result<Self::Output, Self::Error> {
        let done = sqlx::query!(
            r#"DELETE FROM "ai_agent"."provider" WHERE "id" = $1"#,
            self.id as ProviderId,
        )
        .execute(conn)
        .await?;
        Ok(done.rows_affected() > 0)
    }
}
