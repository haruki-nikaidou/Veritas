//! The usage queries: a call counts once, rows are per member, hour,
//! provider and model, and the month's sums.

mod common;

use ai_agent::entities::db::budget::UpsertMemberBudget;
use ai_agent::entities::db::usage::{
    CallRow, ListMemberSpend, MemberSpendRow, ModelUsageRow, RecordUsage, SumMonthSpend,
    SumUsageByModel,
};
use common::{member, pg};
use kanau::processor::Processor;
use membership::entities::db::member::MemberId;
use sqlx::PgPool;
use time::PrimitiveDateTime;
use time::macros::datetime;
use uuid::Uuid;

fn call(id: u128, input: i64, cost: i64) -> CallRow {
    CallRow {
        call_id: Uuid::from_u128(id),
        cached_input_tokens: 0,
        cache_write_tokens: 0,
        input_tokens: input,
        output_tokens: 1,
        cost_nano_usd: cost,
    }
}

fn record(
    member: MemberId,
    hour: PrimitiveDateTime,
    provider: &str,
    calls: Vec<CallRow>,
) -> RecordUsage {
    RecordUsage::new(member, hour, provider.into(), "model-a".into(), calls)
}

/// `(provider, requests, input_tokens, cost)` of `member`'s rows.
async fn rows(pool: &PgPool, member: MemberId) -> Vec<(String, i64, i64, i64)> {
    sqlx::query_as(
        r#"SELECT "provider", "requests", "input_tokens", "cost_nano_usd"
           FROM "ai_agent"."usage_hourly" WHERE "member_id" = $1 ORDER BY "provider""#,
    )
    .bind(member.0)
    .fetch_all(pool)
    .await
    .unwrap()
}

const HOUR: PrimitiveDateTime = datetime!(2026-05-17 14:00);

#[sqlx::test(migrations = "../../migrations")]
async fn record_usage_counts_a_call_once(pool: PgPool) {
    let db = pg(&pool);
    let alice = member(&pool, "alice").await;
    assert_eq!(
        db.process(record(alice, HOUR, "anthropic", vec![call(1, 10, 100)]))
            .await
            .unwrap(),
        1
    );
    // Redelivered, alone and beside a new call.
    db.process(record(alice, HOUR, "anthropic", vec![call(1, 10, 100)]))
        .await
        .unwrap();
    db.process(record(
        alice,
        HOUR,
        "anthropic",
        vec![call(1, 10, 100), call(2, 5, 50), call(2, 5, 50)],
    ))
    .await
    .unwrap();
    assert_eq!(rows(&pool, alice).await, [("anthropic".into(), 2, 15, 150)]);
}

#[sqlx::test(migrations = "../../migrations")]
async fn record_usage_adds_to_the_hour_row(pool: PgPool) {
    let db = pg(&pool);
    let alice = member(&pool, "alice").await;
    db.process(record(alice, HOUR, "anthropic", vec![call(1, 10, 100)]))
        .await
        .unwrap();
    db.process(record(alice, HOUR, "anthropic", vec![call(2, 20, 200)]))
        .await
        .unwrap();
    assert_eq!(rows(&pool, alice).await, [("anthropic".into(), 2, 30, 300)]);
}

#[sqlx::test(migrations = "../../migrations")]
async fn record_usage_keeps_providers_apart(pool: PgPool) {
    let db = pg(&pool);
    let alice = member(&pool, "alice").await;
    db.process(record(alice, HOUR, "anthropic", vec![call(1, 10, 100)]))
        .await
        .unwrap();
    db.process(record(alice, HOUR, "openrouter", vec![call(2, 20, 200)]))
        .await
        .unwrap();
    assert_eq!(
        rows(&pool, alice).await,
        [
            ("anthropic".into(), 1, 10, 100),
            ("openrouter".into(), 1, 20, 200)
        ]
    );
}

#[sqlx::test(migrations = "../../migrations")]
async fn record_usage_writes_no_zero_row(pool: PgPool) {
    let db = pg(&pool);
    let alice = member(&pool, "alice").await;
    db.process(record(alice, HOUR, "anthropic", vec![call(1, 10, 100)]))
        .await
        .unwrap();
    // Every call was counted, in another hour's row.
    let later = datetime!(2026-05-17 15:00);
    assert_eq!(
        db.process(record(alice, later, "anthropic", vec![call(1, 10, 100)]))
            .await
            .unwrap(),
        0
    );
    assert_eq!(rows(&pool, alice).await.len(), 1);
}

#[sqlx::test(migrations = "../../migrations")]
async fn each_kind_of_token_is_counted_apart(pool: PgPool) {
    let db = pg(&pool);
    let alice = member(&pool, "alice").await;
    for (id, times) in [(1, 1), (2, 2)] {
        let call = CallRow {
            call_id: Uuid::from_u128(id),
            cached_input_tokens: 1000 * times,
            cache_write_tokens: 100 * times,
            input_tokens: 10 * times,
            output_tokens: times,
            cost_nano_usd: 7 * times,
        };
        db.process(record(alice, HOUR, "anthropic", vec![call]))
            .await
            .unwrap();
    }
    let by_model = db
        .process(SumUsageByModel {
            member: alice,
            from: HOUR,
        })
        .await
        .unwrap();
    assert_eq!(
        by_model,
        [ModelUsageRow {
            provider: "anthropic".into(),
            model: "model-a".into(),
            requests: 2,
            cached_input_tokens: 3000,
            cache_write_tokens: 300,
            input_tokens: 30,
            output_tokens: 3,
            cost_nano_usd: 21,
        }]
    );
}

#[sqlx::test(migrations = "../../migrations")]
async fn month_spend_ignores_earlier_months(pool: PgPool) {
    let db = pg(&pool);
    let alice = member(&pool, "alice").await;
    db.process(record(
        alice,
        datetime!(2026-04-30 23:00),
        "anthropic",
        vec![call(1, 10, 1000)],
    ))
    .await
    .unwrap();
    db.process(record(alice, HOUR, "anthropic", vec![call(2, 10, 30)]))
        .await
        .unwrap();
    db.process(record(alice, HOUR, "openrouter", vec![call(3, 10, 70)]))
        .await
        .unwrap();
    let from = datetime!(2026-05-01 00:00);
    let spent = db
        .process(SumMonthSpend {
            member: alice,
            from,
        })
        .await
        .unwrap();
    assert_eq!(spent, 100);
    let by_model = db
        .process(SumUsageByModel {
            member: alice,
            from,
        })
        .await
        .unwrap();
    let costs: Vec<_> = by_model
        .iter()
        .map(|row| (row.provider.as_str(), row.cost_nano_usd))
        .collect();
    assert_eq!(costs, [("openrouter", 70), ("anthropic", 30)]);
}

#[sqlx::test(migrations = "../../migrations")]
async fn member_spend_lists_overrides_and_spenders(pool: PgPool) {
    let db = pg(&pool);
    let budgeted = member(&pool, "budgeted").await;
    let spender = member(&pool, "spender").await;
    let idle = member(&pool, "idle").await;
    db.process(UpsertMemberBudget {
        member: budgeted,
        monthly_micro_usd: 5_000_000,
        at: HOUR,
    })
    .await
    .unwrap();
    db.process(record(spender, HOUR, "anthropic", vec![call(1, 10, 900)]))
        .await
        .unwrap();
    let listed = db
        .process(ListMemberSpend {
            from: datetime!(2026-05-01 00:00),
        })
        .await
        .unwrap();
    assert_eq!(
        listed,
        [
            MemberSpendRow {
                member_id: spender,
                monthly_micro_usd: None,
                spent_nano_usd: 900,
            },
            MemberSpendRow {
                member_id: budgeted,
                monthly_micro_usd: Some(5_000_000),
                spent_nano_usd: 0,
            },
        ]
    );
    assert!(listed.iter().all(|row| row.member_id != idle));
}
