//! Monthly sums: grouped by month, kind, category and currency, transfers
//! left out, limited to one owner or not.

mod common;

use bookkeeping::entities::db::currency::CurrencyCode;
use bookkeeping::entities::db::transaction::{
    MonthCategorySum, SumByMonthCategory, TransactionFields, TransactionKind,
};
use common::{account, currency, day, entry, insert, member, pg};
use kanau::processor::Processor;
use sqlx::PgPool;

#[sqlx::test(migrations = "../../migrations")]
async fn sums_group_by_month_kind_and_currency(pool: PgPool) {
    let alice = member(&pool, "alice").await;
    let bob = member(&pool, "bob").await;
    currency(&pool, "JPY", 0, "1").await;
    currency(&pool, "USD", 2, "150").await;
    let yen = account(&pool, alice, "Bank", "JPY", 0).await;
    let card = account(&pool, alice, "Card", "JPY", 0).await;
    let dollars = account(&pool, alice, "Dollars", "USD", 0).await;
    let bobs = account(&pool, bob, "Bank", "JPY", 0).await;
    entry(
        &pool,
        alice,
        yen,
        TransactionKind::Expense,
        100,
        "2026-01-05",
        false,
    )
    .await;
    entry(
        &pool,
        alice,
        yen,
        TransactionKind::Expense,
        200,
        "2026-01-25",
        false,
    )
    .await;
    entry(
        &pool,
        alice,
        yen,
        TransactionKind::Income,
        1_000,
        "2026-01-25",
        false,
    )
    .await;
    entry(
        &pool,
        alice,
        dollars,
        TransactionKind::Expense,
        999,
        "2026-01-26",
        false,
    )
    .await;
    entry(
        &pool,
        alice,
        yen,
        TransactionKind::Expense,
        50,
        "2026-02-01",
        false,
    )
    .await;
    entry(
        &pool,
        bob,
        bobs,
        TransactionKind::Expense,
        7,
        "2026-01-05",
        true,
    )
    .await;
    insert(
        &pool,
        alice,
        TransactionFields {
            account_id: yen,
            kind: TransactionKind::Transfer,
            amount: 5_000,
            transfer_account_id: Some(card),
            transfer_amount: Some(5_000),
            category_id: None,
            occurred_on: day("2026-01-10"),
            payee: String::new(),
            note: String::new(),
            public: false,
        },
    )
    .await;

    let sums = pg(&pool)
        .process(SumByMonthCategory {
            owner: Some(alice),
            from: day("2026-01-01"),
            to: day("2026-02-28"),
        })
        .await
        .unwrap();
    let key = |sum: &MonthCategorySum| (sum.month, sum.kind, sum.currency.0.clone(), sum.total);
    let mut got: Vec<_> = sums.iter().map(key).collect();
    got.sort_by(|a, b| (a.0, a.1.as_str(), &a.2).cmp(&(b.0, b.1.as_str(), &b.2)));
    assert_eq!(
        got,
        vec![
            (
                day("2026-01-01"),
                TransactionKind::Expense,
                "JPY".into(),
                300
            ),
            (
                day("2026-01-01"),
                TransactionKind::Expense,
                "USD".into(),
                999
            ),
            (
                day("2026-01-01"),
                TransactionKind::Income,
                "JPY".into(),
                1_000
            ),
            (
                day("2026-02-01"),
                TransactionKind::Expense,
                "JPY".into(),
                50
            ),
        ]
    );

    let everyone = pg(&pool)
        .process(SumByMonthCategory {
            owner: None,
            from: day("2026-01-01"),
            to: day("2026-01-31"),
        })
        .await
        .unwrap();
    let january_yen_expenses: i64 = everyone
        .iter()
        .filter(|sum| {
            sum.kind == TransactionKind::Expense && sum.currency == CurrencyCode("JPY".into())
        })
        .map(|sum| sum.total)
        .sum();
    assert_eq!(january_yen_expenses, 307);
}
