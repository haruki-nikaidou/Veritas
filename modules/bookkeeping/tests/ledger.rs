//! Balances, the visibility and paging of transaction listings, and the
//! guarded inserts and deletes of accounts and categories.

mod common;

use bookkeeping::entities::db::account::{DeleteUnusedAccount, ListAccountBalances};
use bookkeeping::entities::db::category::{
    CategoryId, CategoryKind, InsertChildCategory, InsertTopCategory,
};
use bookkeeping::entities::db::transaction::{
    ListTransactions, TransactionFields, TransactionKind,
};
use common::{account, currency, day, entry, insert, member, pg};
use kanau::processor::Processor;
use membership::entities::db::member::MemberId;
use sqlx::PgPool;

fn list(viewer: Option<MemberId>) -> ListTransactions {
    ListTransactions {
        viewer,
        owner: None,
        account: None,
        category: None,
        kind: None,
        from: None,
        to: None,
        public_only: false,
        after: None,
        limit: 100,
    }
}

async fn category(pool: &PgPool, name: &str, parent: Option<CategoryId>) -> Option<CategoryId> {
    let id = CategoryId::generate();
    match parent {
        None => {
            pg(pool)
                .process(InsertTopCategory {
                    id,
                    kind: CategoryKind::Expense,
                    name: name.into(),
                    icon: "tabler:home".into(),
                })
                .await
                .unwrap();
            Some(id)
        }
        Some(parent) => pg(pool)
            .process(InsertChildCategory {
                id,
                parent,
                name: name.into(),
                icon: "tabler:bolt".into(),
            })
            .await
            .unwrap()
            .map(|row| row.id),
    }
}

#[sqlx::test(migrations = "../../migrations")]
async fn balances_count_every_kind_and_both_ends_of_a_transfer(pool: PgPool) {
    let alice = member(&pool, "alice").await;
    currency(&pool, "JPY", 0, "1").await;
    currency(&pool, "USD", 2, "150").await;
    let bank = account(&pool, alice, "Bank", "JPY", 100_000).await;
    let dollars = account(&pool, alice, "Dollars", "USD", 0).await;
    entry(
        &pool,
        alice,
        bank,
        TransactionKind::Income,
        5_000,
        "2026-01-01",
        false,
    )
    .await;
    entry(
        &pool,
        alice,
        bank,
        TransactionKind::Expense,
        8_000,
        "2026-01-02",
        true,
    )
    .await;
    // 15,000 JPY out, 100.00 USD in.
    insert(
        &pool,
        alice,
        TransactionFields {
            account_id: bank,
            kind: TransactionKind::Transfer,
            amount: 15_000,
            transfer_account_id: Some(dollars),
            transfer_amount: Some(10_000),
            category_id: None,
            occurred_on: day("2026-01-03"),
            payee: String::new(),
            note: String::new(),
            public: false,
        },
    )
    .await;

    let rows = pg(&pool)
        .process(ListAccountBalances {
            id: None,
            owner: Some(alice),
            include_archived: false,
        })
        .await
        .unwrap();
    let balance = |id| rows.iter().find(|row| row.id == id).unwrap().balance;
    assert_eq!(balance(bank), 100_000 + 5_000 - 8_000 - 15_000);
    assert_eq!(balance(dollars), 10_000);
    let dollar_row = rows.iter().find(|row| row.id == dollars).unwrap();
    assert_eq!(dollar_row.exponent, 2);
}

#[sqlx::test(migrations = "../../migrations")]
async fn a_viewer_sees_their_own_and_others_public_transactions(pool: PgPool) {
    let alice = member(&pool, "alice").await;
    let bob = member(&pool, "bob").await;
    currency(&pool, "JPY", 0, "1").await;
    let alices = account(&pool, alice, "Bank", "JPY", 0).await;
    let bobs = account(&pool, bob, "Bank", "JPY", 0).await;
    let public = entry(
        &pool,
        alice,
        alices,
        TransactionKind::Expense,
        8_000,
        "2026-01-01",
        true,
    )
    .await;
    let private = entry(
        &pool,
        alice,
        alices,
        TransactionKind::Expense,
        1_200,
        "2026-01-02",
        false,
    )
    .await;
    let own = entry(
        &pool,
        bob,
        bobs,
        TransactionKind::Income,
        300,
        "2026-01-03",
        false,
    )
    .await;

    let ids = |rows: Vec<bookkeeping::entities::db::transaction::TransactionRow>| {
        rows.into_iter().map(|row| row.id).collect::<Vec<_>>()
    };
    let seen = ids(pg(&pool).process(list(Some(bob))).await.unwrap());
    assert_eq!(seen, vec![own, public]);
    let everything = ids(pg(&pool).process(list(None)).await.unwrap());
    assert_eq!(everything, vec![own, private, public]);
    let public_only = ids(pg(&pool)
        .process(ListTransactions {
            public_only: true,
            ..list(None)
        })
        .await
        .unwrap());
    assert_eq!(public_only, vec![public]);
}

#[sqlx::test(migrations = "../../migrations")]
async fn a_top_level_category_matches_its_children(pool: PgPool) {
    let alice = member(&pool, "alice").await;
    currency(&pool, "JPY", 0, "1").await;
    let bank = account(&pool, alice, "Bank", "JPY", 0).await;
    let home = category(&pool, "Home", None).await.unwrap();
    let power = category(&pool, "Electricity", Some(home)).await.unwrap();
    let other = category(&pool, "Food", None).await.unwrap();
    let mut ids = Vec::new();
    for (category, on) in [
        (home, "2026-01-01"),
        (power, "2026-01-02"),
        (other, "2026-01-03"),
    ] {
        ids.push(
            insert(
                &pool,
                alice,
                TransactionFields {
                    account_id: bank,
                    kind: TransactionKind::Expense,
                    amount: 100,
                    transfer_account_id: None,
                    transfer_amount: None,
                    category_id: Some(category),
                    occurred_on: day(on),
                    payee: String::new(),
                    note: String::new(),
                    public: false,
                },
            )
            .await,
        );
    }
    let matched: Vec<_> = pg(&pool)
        .process(ListTransactions {
            category: Some(home),
            ..list(None)
        })
        .await
        .unwrap()
        .into_iter()
        .map(|row| row.id)
        .collect();
    assert_eq!(matched, vec![ids[1], ids[0]]);
    let child_only: Vec<_> = pg(&pool)
        .process(ListTransactions {
            category: Some(power),
            ..list(None)
        })
        .await
        .unwrap()
        .into_iter()
        .map(|row| row.id)
        .collect();
    assert_eq!(child_only, vec![ids[1]]);
}

#[sqlx::test(migrations = "../../migrations")]
async fn the_cursor_continues_without_overlap(pool: PgPool) {
    let alice = member(&pool, "alice").await;
    currency(&pool, "JPY", 0, "1").await;
    let bank = account(&pool, alice, "Bank", "JPY", 0).await;
    // Two on one day, so the ID breaks the tie.
    for on in [
        "2026-01-01",
        "2026-01-02",
        "2026-01-02",
        "2026-01-03",
        "2026-01-04",
    ] {
        entry(&pool, alice, bank, TransactionKind::Expense, 1, on, false).await;
    }
    let all: Vec<_> = pg(&pool).process(list(None)).await.unwrap();
    let first = pg(&pool)
        .process(ListTransactions {
            limit: 2,
            ..list(None)
        })
        .await
        .unwrap();
    let last = first.last().unwrap();
    let rest = pg(&pool)
        .process(ListTransactions {
            after: Some((last.occurred_on, last.id)),
            ..list(None)
        })
        .await
        .unwrap();
    let pages: Vec<_> = first.iter().chain(&rest).map(|row| row.id).collect();
    assert_eq!(pages, all.iter().map(|row| row.id).collect::<Vec<_>>());
    assert_eq!(rest.len(), 3);
}

#[sqlx::test(migrations = "../../migrations")]
async fn an_account_only_receiving_a_transfer_is_in_use(pool: PgPool) {
    let alice = member(&pool, "alice").await;
    currency(&pool, "JPY", 0, "1").await;
    let bank = account(&pool, alice, "Bank", "JPY", 0).await;
    let card = account(&pool, alice, "Card", "JPY", 0).await;
    let unused = account(&pool, alice, "Unused", "JPY", 0).await;
    insert(
        &pool,
        alice,
        TransactionFields {
            account_id: bank,
            kind: TransactionKind::Transfer,
            amount: 500,
            transfer_account_id: Some(card),
            transfer_amount: Some(500),
            category_id: None,
            occurred_on: day("2026-01-01"),
            payee: String::new(),
            note: String::new(),
            public: false,
        },
    )
    .await;
    assert!(
        !pg(&pool)
            .process(DeleteUnusedAccount { id: card })
            .await
            .unwrap()
    );
    assert!(
        !pg(&pool)
            .process(DeleteUnusedAccount { id: bank })
            .await
            .unwrap()
    );
    assert!(
        pg(&pool)
            .process(DeleteUnusedAccount { id: unused })
            .await
            .unwrap()
    );
}

#[sqlx::test(migrations = "../../migrations")]
async fn a_child_category_cannot_have_children(pool: PgPool) {
    let home = category(&pool, "Home", None).await.unwrap();
    let power = category(&pool, "Electricity", Some(home)).await.unwrap();
    assert_eq!(category(&pool, "Peak", Some(power)).await, None);
}
