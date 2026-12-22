//! The `ai_agent.member_budget` table: the members with a monthly budget
//! of their own. Any other member has the default budget
//! (`@ai_agent/budget`).

use membership::entities::db::member::MemberId;
use sqlx::PgConnection;
use time::PrimitiveDateTime;
use wakuwaku::entity::sqlx::backend::PgSource;
use wakuwaku::entity::{Entity, Execute, Query, Read, Write};

/// A row of `ai_agent.member_budget`. `monthly_micro_usd` is never
/// negative.
#[derive(Debug, Clone)]
pub struct MemberBudgetEntity {
    pub member_id: MemberId,
    pub monthly_micro_usd: i64,
    /// UTC.
    pub updated_at: PrimitiveDateTime,
}

impl Entity for MemberBudgetEntity {}

/// The budget of `member`, if it has one of its own.
#[derive(Debug, Clone, Copy)]
pub struct FindMemberBudget {
    pub member: MemberId,
}

impl Query for FindMemberBudget {
    type Effect = Read<MemberBudgetEntity>;
}

impl Execute<PgSource> for FindMemberBudget {
    type Output = Option<MemberBudgetEntity>;
    type Error = sqlx::Error;

    #[tracing::instrument(name = "SQL:FindMemberBudget", skip_all, err)]
    async fn execute(self, conn: &mut PgConnection) -> Result<Self::Output, Self::Error> {
        sqlx::query_as!(
            MemberBudgetEntity,
            r#"SELECT "member_id" AS "member_id: MemberId", "monthly_micro_usd", "updated_at"
               FROM "ai_agent"."member_budget"
               WHERE "member_id" = $1"#,
            self.member as MemberId,
        )
        .fetch_optional(conn)
        .await
    }
}

/// Give `member` a budget of its own at `at`, replacing any. An unknown
/// member is a foreign key violation.
#[derive(Debug, Clone, Copy)]
pub struct UpsertMemberBudget {
    pub member: MemberId,
    pub monthly_micro_usd: i64,
    /// UTC.
    pub at: PrimitiveDateTime,
}

impl Query for UpsertMemberBudget {
    type Effect = Write<MemberBudgetEntity>;
}

impl Execute<PgSource> for UpsertMemberBudget {
    type Output = MemberBudgetEntity;
    type Error = sqlx::Error;

    #[tracing::instrument(name = "SQL:UpsertMemberBudget", skip_all, err)]
    async fn execute(self, conn: &mut PgConnection) -> Result<Self::Output, Self::Error> {
        sqlx::query_as!(
            MemberBudgetEntity,
            r#"INSERT INTO "ai_agent"."member_budget" ("member_id", "monthly_micro_usd", "updated_at")
               VALUES ($1, $2, $3)
               ON CONFLICT ("member_id") DO UPDATE
               SET "monthly_micro_usd" = EXCLUDED."monthly_micro_usd",
                   "updated_at" = EXCLUDED."updated_at"
               RETURNING "member_id" AS "member_id: MemberId", "monthly_micro_usd", "updated_at""#,
            self.member as MemberId,
            self.monthly_micro_usd,
            self.at,
        )
        .fetch_one(conn)
        .await
    }
}

/// Drop `member`'s own budget; whether it had one.
#[derive(Debug, Clone, Copy)]
pub struct DeleteMemberBudget {
    pub member: MemberId,
}

impl Query for DeleteMemberBudget {
    type Effect = Write<MemberBudgetEntity>;
}

impl Execute<PgSource> for DeleteMemberBudget {
    type Output = bool;
    type Error = sqlx::Error;

    #[tracing::instrument(name = "SQL:DeleteMemberBudget", skip_all, err)]
    async fn execute(self, conn: &mut PgConnection) -> Result<Self::Output, Self::Error> {
        let done = sqlx::query!(
            r#"DELETE FROM "ai_agent"."member_budget" WHERE "member_id" = $1"#,
            self.member as MemberId,
        )
        .execute(conn)
        .await?;
        Ok(done.rows_affected() > 0)
    }
}
