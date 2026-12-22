//! The `home_agent.preference` table: what a member's new sessions start
//! with.

use crate::entities::db::session::ReasoningLevel;
use membership::entities::db::member::MemberId;
use sqlx::PgConnection;
use time::PrimitiveDateTime;
use uuid::Uuid;
use wakuwaku::entity::sqlx::backend::PgSource;
use wakuwaku::entity::{Entity, Execute, Query, Read, Write};

/// A row of `home_agent.preference`: the model and thinking level the
/// member last chose or used.
#[derive(Debug, Clone)]
pub struct PreferenceEntity {
    pub member_id: MemberId,
    /// `None`: the default model.
    pub model_id: Option<Uuid>,
    /// `None`: the model's own.
    pub reasoning: Option<ReasoningLevel>,
    /// UTC.
    pub updated_at: PrimitiveDateTime,
}

impl Entity for PreferenceEntity {}

/// `member`'s preferences, if they have any.
#[derive(Debug, Clone, Copy)]
pub struct FindPreference {
    pub member: MemberId,
}

impl Query for FindPreference {
    type Effect = Read<PreferenceEntity>;
}

impl Execute<PgSource> for FindPreference {
    type Output = Option<PreferenceEntity>;
    type Error = sqlx::Error;

    #[tracing::instrument(name = "SQL:FindPreference", skip_all, err)]
    async fn execute(self, conn: &mut PgConnection) -> Result<Self::Output, Self::Error> {
        sqlx::query_as!(
            PreferenceEntity,
            r#"SELECT "member_id" AS "member_id: MemberId", "model_id",
                   "reasoning" AS "reasoning: ReasoningLevel", "updated_at"
               FROM "home_agent"."preference"
               WHERE "member_id" = $1"#,
            self.member as MemberId,
        )
        .fetch_optional(conn)
        .await
    }
}

/// Set `member`'s preferences to `model` and `reasoning` at `at`.
#[derive(Debug, Clone, Copy)]
pub struct UpsertPreference {
    pub member: MemberId,
    pub model: Option<Uuid>,
    pub reasoning: Option<ReasoningLevel>,
    /// UTC.
    pub at: PrimitiveDateTime,
}

impl Query for UpsertPreference {
    type Effect = Write<PreferenceEntity>;
}

impl Execute<PgSource> for UpsertPreference {
    type Output = PreferenceEntity;
    type Error = sqlx::Error;

    #[tracing::instrument(name = "SQL:UpsertPreference", skip_all, err)]
    async fn execute(self, conn: &mut PgConnection) -> Result<Self::Output, Self::Error> {
        sqlx::query_file_as!(
            PreferenceEntity,
            "sql/upsert_preference.sql",
            self.member as MemberId,
            self.model,
            self.reasoning as Option<ReasoningLevel>,
            self.at,
        )
        .fetch_one(conn)
        .await
    }
}
