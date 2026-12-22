//! The `ai_agent.model` table: the models members may use through a
//! provider, with their prices.

use crate::entities::db::provider::ProviderId;
use crate::utils::cost::Prices;
use sqlx::PgConnection;
use time::PrimitiveDateTime;
use uuid::Uuid;
use wakuwaku::entity::sqlx::backend::PgSource;
use wakuwaku::entity::{Entity, Execute, Query, Read, Write};

/// A row of `ai_agent.model`. `model` is non-empty and unique per
/// provider; the prices, in micro-USD per million tokens, are never
/// negative.
#[derive(Debug, Clone)]
pub struct ModelEntity {
    pub id: Uuid,
    pub provider_id: ProviderId,
    /// The vendor's model ID.
    pub model: String,
    pub display_name: String,
    pub enabled: bool,
    pub input_price: i64,
    pub output_price: i64,
    pub cached_input_price: i64,
    pub cache_write_price: i64,
    /// UTC.
    pub created_at: PrimitiveDateTime,
    /// UTC.
    pub updated_at: PrimitiveDateTime,
}

impl Entity for ModelEntity {}

impl ModelEntity {
    /// The prices, which the table keeps non-negative.
    pub fn prices(&self) -> Prices {
        let price = |value: i64| u64::try_from(value).unwrap_or(0);
        Prices {
            input: price(self.input_price),
            output: price(self.output_price),
            cached_input: price(self.cached_input_price),
            cache_write: price(self.cache_write_price),
        }
    }
}

/// A price as the table stores it; prices over `i64::MAX` don't occur.
fn column(price: u64) -> i64 {
    i64::try_from(price).unwrap_or(i64::MAX)
}

/// Every model, ordered by display name.
#[derive(Debug, Clone, Copy)]
pub struct ListModels;

impl Query for ListModels {
    type Effect = Read<ModelEntity>;
}

impl Execute<PgSource> for ListModels {
    type Output = Vec<ModelEntity>;
    type Error = sqlx::Error;

    #[tracing::instrument(name = "SQL:ListModels", skip_all, err)]
    async fn execute(self, conn: &mut PgConnection) -> Result<Self::Output, Self::Error> {
        sqlx::query_as!(
            ModelEntity,
            r#"SELECT "id", "provider_id" AS "provider_id: ProviderId", "model", "display_name",
                   "enabled", "input_price", "output_price", "cached_input_price",
                   "cache_write_price", "created_at", "updated_at"
               FROM "ai_agent"."model"
               ORDER BY "display_name", "id""#,
        )
        .fetch_all(conn)
        .await
    }
}

/// Model `id`.
#[derive(Debug, Clone, Copy)]
pub struct FindModel {
    pub id: Uuid,
}

impl Query for FindModel {
    type Effect = Read<ModelEntity>;
}

impl Execute<PgSource> for FindModel {
    type Output = Option<ModelEntity>;
    type Error = sqlx::Error;

    #[tracing::instrument(name = "SQL:FindModel", skip_all, err)]
    async fn execute(self, conn: &mut PgConnection) -> Result<Self::Output, Self::Error> {
        sqlx::query_as!(
            ModelEntity,
            r#"SELECT "id", "provider_id" AS "provider_id: ProviderId", "model", "display_name",
                   "enabled", "input_price", "output_price", "cached_input_price",
                   "cache_write_price", "created_at", "updated_at"
               FROM "ai_agent"."model"
               WHERE "id" = $1"#,
            self.id,
        )
        .fetch_optional(conn)
        .await
    }
}

/// Add a model. A model the provider has already is a unique violation, an
/// unknown provider a foreign key violation.
#[derive(Debug, Clone)]
pub struct InsertModel {
    pub id: Uuid,
    pub provider_id: ProviderId,
    pub model: String,
    pub display_name: String,
    pub enabled: bool,
    pub prices: Prices,
}

impl Query for InsertModel {
    type Effect = Write<ModelEntity>;
}

impl Execute<PgSource> for InsertModel {
    type Output = ModelEntity;
    type Error = sqlx::Error;

    #[tracing::instrument(name = "SQL:InsertModel", skip_all, err)]
    async fn execute(self, conn: &mut PgConnection) -> Result<Self::Output, Self::Error> {
        sqlx::query_as!(
            ModelEntity,
            r#"INSERT INTO "ai_agent"."model"
                   ("id", "provider_id", "model", "display_name", "enabled", "input_price",
                    "output_price", "cached_input_price", "cache_write_price")
               VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9)
               RETURNING "id", "provider_id" AS "provider_id: ProviderId", "model",
                   "display_name", "enabled", "input_price", "output_price",
                   "cached_input_price", "cache_write_price", "created_at", "updated_at""#,
            self.id,
            self.provider_id as ProviderId,
            self.model,
            self.display_name,
            self.enabled,
            column(self.prices.input),
            column(self.prices.output),
            column(self.prices.cached_input),
            column(self.prices.cache_write),
        )
        .fetch_one(conn)
        .await
    }
}

/// Change model `id` at `at`; its provider and model ID stay. The changed
/// row, or `None` if there is none.
#[derive(Debug, Clone)]
pub struct UpdateModel {
    pub id: Uuid,
    pub display_name: String,
    pub enabled: bool,
    pub prices: Prices,
    /// UTC.
    pub at: PrimitiveDateTime,
}

impl Query for UpdateModel {
    type Effect = Write<ModelEntity>;
}

impl Execute<PgSource> for UpdateModel {
    type Output = Option<ModelEntity>;
    type Error = sqlx::Error;

    #[tracing::instrument(name = "SQL:UpdateModel", skip_all, err)]
    async fn execute(self, conn: &mut PgConnection) -> Result<Self::Output, Self::Error> {
        sqlx::query_as!(
            ModelEntity,
            r#"UPDATE "ai_agent"."model"
               SET "display_name" = $2, "enabled" = $3, "input_price" = $4, "output_price" = $5,
                   "cached_input_price" = $6, "cache_write_price" = $7, "updated_at" = $8
               WHERE "id" = $1
               RETURNING "id", "provider_id" AS "provider_id: ProviderId", "model",
                   "display_name", "enabled", "input_price", "output_price",
                   "cached_input_price", "cache_write_price", "created_at", "updated_at""#,
            self.id,
            self.display_name,
            self.enabled,
            column(self.prices.input),
            column(self.prices.output),
            column(self.prices.cached_input),
            column(self.prices.cache_write),
            self.at,
        )
        .fetch_optional(conn)
        .await
    }
}

/// Delete model `id`; whether it existed.
#[derive(Debug, Clone, Copy)]
pub struct DeleteModel {
    pub id: Uuid,
}

impl Query for DeleteModel {
    type Effect = Write<ModelEntity>;
}

impl Execute<PgSource> for DeleteModel {
    type Output = bool;
    type Error = sqlx::Error;

    #[tracing::instrument(name = "SQL:DeleteModel", skip_all, err)]
    async fn execute(self, conn: &mut PgConnection) -> Result<Self::Output, Self::Error> {
        let done = sqlx::query!(r#"DELETE FROM "ai_agent"."model" WHERE "id" = $1"#, self.id)
            .execute(conn)
            .await?;
        Ok(done.rows_affected() > 0)
    }
}
