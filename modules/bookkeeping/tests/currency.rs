//! The base currency: the first one added, and moving it keeps converted
//! totals meaning the same.

mod common;

use base::rpc::guard;
use bookkeeping::entities::db::currency::{CurrencyCode, ListCurrencies};
use bookkeeping::services::currency::{CurrencyService, SetBaseCurrency};
use bookkeeping::services::{Control, ControlGuard};
use common::{caller, currency, member, pg, read_only, redis, sync_permissions};
use kanau::processor::Processor;
use membership::services::resolver::PermissionResolver;
use rebac::Organization;
use rust_decimal::Decimal;
use sqlx::PgPool;
use std::str::FromStr;

#[sqlx::test(migrations = "../../migrations")]
async fn the_first_currency_is_the_base(pool: PgPool) {
    let first = currency(&pool, "JPY", 0, "150").await;
    currency(&pool, "USD", 2, "150").await;
    let rows = pg(&pool).process(ListCurrencies).await.unwrap();
    assert_eq!(rows[0].code, first);
    assert!(rows[0].is_base);
    assert_eq!(rows[0].rate, Decimal::ONE);
    assert!(!rows[1].is_base);
}

async fn control(pool: &PgPool) -> ControlGuard {
    let redis = redis().await;
    sync_permissions(pool, redis.clone()).await;
    let controller = member(pool, "controller").await;
    common::grant(
        pool,
        controller,
        &["bookkeeping.base", "bookkeeping.spend_control"],
    )
    .await;
    let resolver = PermissionResolver::new(read_only(pool), redis);
    guard::<_, Control>(&resolver, caller(controller), Organization)
        .await
        .unwrap()
}

#[sqlx::test(migrations = "../../migrations")]
async fn a_new_base_divides_every_rate(pool: PgPool) {
    currency(&pool, "JPY", 0, "1").await;
    currency(&pool, "USD", 2, "150").await;
    currency(&pool, "EUR", 2, "160").await;
    let guard = control(&pool).await;
    let rows = CurrencyService::new(pg(&pool))
        .process(SetBaseCurrency {
            guard,
            code: CurrencyCode("USD".into()),
        })
        .await
        .unwrap();
    let rate = |code: &str| {
        rows.iter()
            .find(|row| row.code.0 == code)
            .map(|row| (row.rate, row.is_base))
            .unwrap()
    };
    assert_eq!(rows.iter().filter(|row| row.is_base).count(), 1);
    assert_eq!(rate("USD"), (Decimal::ONE, true));
    // 1/150, to the column's 12 places.
    assert_eq!(rate("JPY").0, Decimal::from_str("0.006666666667").unwrap());
    assert!(!rate("JPY").1);
    // 160/150.
    assert_eq!(rate("EUR").0, Decimal::from_str("1.066666666667").unwrap());
}
