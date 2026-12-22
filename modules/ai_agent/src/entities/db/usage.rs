//! The `ai_agent.usage_hourly` and `ai_agent.usage_receipt` tables: each
//! member's usage by hour, provider and model, and the model calls already
//! counted in it.

use membership::entities::db::member::MemberId;
use sqlx::PgConnection;
use std::collections::HashSet;
use time::PrimitiveDateTime;
use uuid::Uuid;
use wakuwaku::entity::sqlx::backend::PgSource;
use wakuwaku::entity::{Entity, Execute, Query, Read, Write};

/// A row of `ai_agent.usage_hourly`: one member's usage of one model of one
/// provider in one hour. `hour` is on the hour, `requests` is at least 1,
/// and every counter is cumulative.
#[derive(Debug, Clone)]
pub struct UsageHourlyEntity {
    pub member_id: MemberId,
    /// Start of the hour, UTC.
    pub hour: PrimitiveDateTime,
    /// The provider's vendor when called.
    pub provider: String,
    pub model: String,
    pub requests: i64,
    /// Includes cached and cache-creation input.
    pub input_tokens: i64,
    pub cached_input_tokens: i64,
    pub cache_creation_input_tokens: i64,
    /// Includes reasoning.
    pub output_tokens: i64,
    pub reasoning_tokens: i64,
    pub cost_nano_usd: i64,
}

impl Entity for UsageHourlyEntity {}

/// A row of `ai_agent.usage_receipt`: a model call counted in
/// `usage_hourly`.
#[derive(Debug, Clone)]
pub struct UsageReceiptEntity {
    pub call_id: Uuid,
    /// UTC.
    pub recorded_at: PrimitiveDateTime,
}

impl Entity for UsageReceiptEntity {}

/// `member`'s rows from `from` (inclusive) to `to` (exclusive), oldest
/// first.
#[derive(Debug, Clone, Copy)]
pub struct ListHourlyUsage {
    pub member: MemberId,
    /// UTC.
    pub from: PrimitiveDateTime,
    /// UTC.
    pub to: PrimitiveDateTime,
}

impl Query for ListHourlyUsage {
    type Effect = Read<UsageHourlyEntity>;
}

impl Execute<PgSource> for ListHourlyUsage {
    type Output = Vec<UsageHourlyEntity>;
    type Error = sqlx::Error;

    #[tracing::instrument(name = "SQL:ListHourlyUsage", skip_all, err)]
    async fn execute(self, conn: &mut PgConnection) -> Result<Self::Output, Self::Error> {
        sqlx::query_as!(
            UsageHourlyEntity,
            r#"SELECT "member_id" AS "member_id: MemberId", "hour", "provider", "model",
                   "requests", "input_tokens", "cached_input_tokens",
                   "cache_creation_input_tokens", "output_tokens", "reasoning_tokens",
                   "cost_nano_usd"
               FROM "ai_agent"."usage_hourly"
               WHERE "member_id" = $1 AND "hour" >= $2 AND "hour" < $3
               ORDER BY "hour", "provider", "model""#,
            self.member as MemberId,
            self.from,
            self.to,
        )
        .fetch_all(conn)
        .await
    }
}

/// One model call's usage, as [`RecordUsage`] counts it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CallRow {
    pub call_id: Uuid,
    pub input_tokens: i64,
    pub cached_input_tokens: i64,
    pub cache_creation_input_tokens: i64,
    pub output_tokens: i64,
    pub reasoning_tokens: i64,
    pub cost_nano_usd: i64,
}

/// Count `calls` into the row of `member`, `hour`, `provider` and
/// `model`, each call once whatever how often it is recorded: a call
/// already in `usage_receipt` counts nothing. Outputs the rows written
/// (`0` when every call was counted before). An unknown member is a
/// foreign key violation.
#[derive(Debug, Clone)]
pub struct RecordUsage {
    member: MemberId,
    hour: PrimitiveDateTime,
    provider: String,
    model: String,
    calls: Vec<CallRow>,
}

impl RecordUsage {
    /// `hour` is on the hour. A call listed twice in `calls` counts once.
    pub fn new(
        member: MemberId,
        hour: PrimitiveDateTime,
        provider: String,
        model: String,
        calls: Vec<CallRow>,
    ) -> Self {
        Self {
            member,
            hour,
            provider,
            model,
            calls: distinct_calls(calls),
        }
    }
}

/// `calls` without the repeats of a call ID, the first of each kept. The
/// statement joins the calls with the receipts it inserts, so a repeat
/// would count twice.
fn distinct_calls(mut calls: Vec<CallRow>) -> Vec<CallRow> {
    let mut seen = HashSet::with_capacity(calls.len());
    calls.retain(|call| seen.insert(call.call_id));
    calls
}

impl Query for RecordUsage {
    type Effect = (Write<UsageHourlyEntity>, Write<UsageReceiptEntity>);
}

impl Execute<PgSource> for RecordUsage {
    type Output = u64;
    type Error = sqlx::Error;

    #[tracing::instrument(name = "SQL:RecordUsage", skip_all, err)]
    async fn execute(self, conn: &mut PgConnection) -> Result<Self::Output, Self::Error> {
        let column = |field: fn(&CallRow) -> i64| self.calls.iter().map(field).collect::<Vec<_>>();
        let ids: Vec<Uuid> = self.calls.iter().map(|call| call.call_id).collect();
        let done = sqlx::query_file!(
            "sql/record_usage.sql",
            self.member as MemberId,
            self.hour,
            self.provider,
            self.model,
            &ids,
            &column(|call| call.input_tokens),
            &column(|call| call.cached_input_tokens),
            &column(|call| call.cache_creation_input_tokens),
            &column(|call| call.output_tokens),
            &column(|call| call.reasoning_tokens),
            &column(|call| call.cost_nano_usd),
        )
        .execute(conn)
        .await?;
        Ok(done.rows_affected())
    }
}

/// What `member` spent from hour `from` on, in nano-USD.
#[derive(Debug, Clone, Copy)]
pub struct SumMonthSpend {
    pub member: MemberId,
    /// UTC.
    pub from: PrimitiveDateTime,
}

impl Query for SumMonthSpend {
    type Effect = Read<UsageHourlyEntity>;
}

impl Execute<PgSource> for SumMonthSpend {
    type Output = i64;
    type Error = sqlx::Error;

    #[tracing::instrument(name = "SQL:SumMonthSpend", skip_all, err)]
    async fn execute(self, conn: &mut PgConnection) -> Result<Self::Output, Self::Error> {
        sqlx::query_file_scalar!(
            "sql/sum_month_spend.sql",
            self.member as MemberId,
            self.from
        )
        .fetch_one(conn)
        .await
    }
}

/// A member's usage of one model of one provider over a period.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ModelUsageRow {
    pub provider: String,
    pub model: String,
    pub requests: i64,
    pub input_tokens: i64,
    pub cached_input_tokens: i64,
    pub cache_creation_input_tokens: i64,
    pub output_tokens: i64,
    pub reasoning_tokens: i64,
    pub cost_nano_usd: i64,
}

/// `member`'s usage from hour `from` on, by provider and model, the
/// costliest first.
#[derive(Debug, Clone, Copy)]
pub struct SumUsageByModel {
    pub member: MemberId,
    /// UTC.
    pub from: PrimitiveDateTime,
}

impl Query for SumUsageByModel {
    type Effect = Read<UsageHourlyEntity>;
}

impl Execute<PgSource> for SumUsageByModel {
    type Output = Vec<ModelUsageRow>;
    type Error = sqlx::Error;

    #[tracing::instrument(name = "SQL:SumUsageByModel", skip_all, err)]
    async fn execute(self, conn: &mut PgConnection) -> Result<Self::Output, Self::Error> {
        sqlx::query_file_as!(
            ModelUsageRow,
            "sql/sum_usage_by_model.sql",
            self.member as MemberId,
            self.from
        )
        .fetch_all(conn)
        .await
    }
}

/// A member with a budget of its own, or with usage in the period.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MemberSpendRow {
    pub member_id: MemberId,
    /// `None`: the default budget applies.
    pub monthly_micro_usd: Option<i64>,
    pub spent_nano_usd: i64,
}

/// The members with a budget of their own or usage from hour `from` on,
/// the biggest spenders first; at most 500.
#[derive(Debug, Clone, Copy)]
pub struct ListMemberSpend {
    /// UTC.
    pub from: PrimitiveDateTime,
}

impl Query for ListMemberSpend {
    type Effect = (
        Read<UsageHourlyEntity>,
        Read<crate::entities::db::budget::MemberBudgetEntity>,
    );
}

impl Execute<PgSource> for ListMemberSpend {
    type Output = Vec<MemberSpendRow>;
    type Error = sqlx::Error;

    #[tracing::instrument(name = "SQL:ListMemberSpend", skip_all, err)]
    async fn execute(self, conn: &mut PgConnection) -> Result<Self::Output, Self::Error> {
        let rows = sqlx::query_file!("sql/list_member_spend.sql", self.from)
            .fetch_all(conn)
            .await?;
        Ok(rows
            .into_iter()
            .map(|row| MemberSpendRow {
                member_id: MemberId(row.member_id),
                monthly_micro_usd: row.monthly_micro_usd,
                spent_nano_usd: row.spent_nano_usd,
            })
            .collect())
    }
}

/// Forget the receipts recorded before `before`; rows deleted.
#[derive(Debug, Clone, Copy)]
pub struct DeleteUsageReceiptsBefore {
    /// UTC.
    pub before: PrimitiveDateTime,
}

impl Query for DeleteUsageReceiptsBefore {
    type Effect = Write<UsageReceiptEntity>;
}

impl Execute<PgSource> for DeleteUsageReceiptsBefore {
    type Output = u64;
    type Error = sqlx::Error;

    #[tracing::instrument(name = "SQL:DeleteUsageReceiptsBefore", skip_all, err)]
    async fn execute(self, conn: &mut PgConnection) -> Result<Self::Output, Self::Error> {
        let done = sqlx::query!(
            r#"DELETE FROM "ai_agent"."usage_receipt" WHERE "recorded_at" < $1"#,
            self.before,
        )
        .execute(conn)
        .await?;
        Ok(done.rows_affected())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn call(id: u128, tokens: i64) -> CallRow {
        CallRow {
            call_id: Uuid::from_u128(id),
            input_tokens: tokens,
            cached_input_tokens: 0,
            cache_creation_input_tokens: 0,
            output_tokens: 0,
            reasoning_tokens: 0,
            cost_nano_usd: 0,
        }
    }

    #[test]
    fn a_call_listed_twice_is_kept_once() {
        let calls = distinct_calls(vec![call(1, 10), call(2, 20), call(1, 30)]);
        assert_eq!(calls, vec![call(1, 10), call(2, 20)]);
    }
}
