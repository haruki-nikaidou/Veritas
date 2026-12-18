//! Recording occurrences of recurring payments: once each, as the right
//! kind, catching up after downtime; and which payments a listing shows.

mod common;

use bookkeeping::entities::db::account::AccountId;
use bookkeeping::entities::db::recurring_payment::{
    InsertRecurringPayment, IntervalUnit, ListRecurringPayments, RecordOccurrence, RecurringKind,
    RecurringPaymentFields, RecurringPaymentId,
};
use bookkeeping::entities::db::transaction::{
    FindTransaction, ListTransactions, TransactionId, TransactionKind,
};
use bookkeeping::services::recurring::{RecordDue, RecurringService};
use bookkeeping::services::transaction::TransactionService;
use common::{account, currency, day, member, pg, read_only};
use kanau::processor::Processor;
use membership::entities::db::member::MemberId;
use membership::services::query::MembershipQueryService;
use sqlx::PgPool;

fn fields(account: AccountId, start: &str) -> RecurringPaymentFields {
    RecurringPaymentFields {
        account_id: account,
        kind: RecurringKind::Bill,
        name: "Rent".into(),
        platform: None,
        amount: Some(1_000),
        transfer_account_id: None,
        category_id: None,
        public: false,
        auto_record: false,
        interval_unit: IntervalUnit::Month,
        interval_count: 1,
        start_on: day(start),
        end_on: None,
        next_due_on: Some(day(start)),
        note: String::new(),
    }
}

async fn payment(
    pool: &PgPool,
    owner: MemberId,
    fields: RecurringPaymentFields,
) -> RecurringPaymentId {
    let id = RecurringPaymentId::generate();
    pg(pool)
        .process(InsertRecurringPayment {
            id,
            owner_id: owner,
            fields,
        })
        .await
        .unwrap();
    id
}

fn occurrence(id: RecurringPaymentId, due: &str, next: &str) -> RecordOccurrence {
    RecordOccurrence {
        id,
        expected_due: day(due),
        next_due: Some(day(next)),
        transaction_id: TransactionId::generate(),
        amount: 1_000,
        occurred_on: day(due),
        created_by: None,
    }
}

async fn count(pool: &PgPool) -> usize {
    pg(pool)
        .process(ListTransactions {
            viewer: None,
            owner: None,
            account: None,
            category: None,
            kind: None,
            from: None,
            to: None,
            public_only: false,
            after: None,
            limit: 1_000,
        })
        .await
        .unwrap()
        .len()
}

fn service(pool: &PgPool) -> RecurringService {
    let directory = MembershipQueryService::new(read_only(pool));
    RecurringService::new(
        pg(pool),
        directory.clone(),
        TransactionService::new(pg(pool), directory),
    )
}

#[sqlx::test(migrations = "../../migrations")]
async fn an_occurrence_is_recorded_once(pool: PgPool) {
    let alice = member(&pool, "alice").await;
    currency(&pool, "JPY", 0, "1").await;
    let bank = account(&pool, alice, "Bank", "JPY", 0).await;
    let rent = payment(&pool, alice, fields(bank, "2026-01-31")).await;

    let recorded = pg(&pool)
        .process(occurrence(rent, "2026-01-31", "2026-02-28"))
        .await
        .unwrap()
        .unwrap();
    let row = pg(&pool)
        .process(FindTransaction { id: recorded })
        .await
        .unwrap()
        .unwrap();
    assert_eq!(row.kind, TransactionKind::Expense);
    assert_eq!(row.amount, 1_000);
    assert_eq!(row.payee, "Rent");
    assert_eq!(row.recurring_payment_id, Some(rent));

    let again = pg(&pool)
        .process(occurrence(rent, "2026-01-31", "2026-02-28"))
        .await
        .unwrap();
    assert_eq!(again, None);
    assert_eq!(count(&pool).await, 1);
}

#[sqlx::test(migrations = "../../migrations")]
async fn paying_off_a_card_is_a_transfer(pool: PgPool) {
    let alice = member(&pool, "alice").await;
    currency(&pool, "JPY", 0, "1").await;
    let bank = account(&pool, alice, "Bank", "JPY", 0).await;
    let card = account(&pool, alice, "Card", "JPY", 0).await;
    let bill = payment(
        &pool,
        alice,
        RecurringPaymentFields {
            transfer_account_id: Some(card),
            amount: None,
            ..fields(bank, "2026-01-10")
        },
    )
    .await;
    let recorded = pg(&pool)
        .process(RecordOccurrence {
            amount: 30_000,
            ..occurrence(bill, "2026-01-10", "2026-02-10")
        })
        .await
        .unwrap()
        .unwrap();
    let row = pg(&pool)
        .process(FindTransaction { id: recorded })
        .await
        .unwrap()
        .unwrap();
    assert_eq!(row.kind, TransactionKind::Transfer);
    assert_eq!(row.transfer_account_id, Some(card));
    assert_eq!(row.transfer_amount, Some(30_000));
}

#[sqlx::test(migrations = "../../migrations")]
async fn listings_show_others_public_payments_only(pool: PgPool) {
    let alice = member(&pool, "alice").await;
    let bob = member(&pool, "bob").await;
    currency(&pool, "JPY", 0, "1").await;
    let alices = account(&pool, alice, "Bank", "JPY", 0).await;
    let bobs = account(&pool, bob, "Bank", "JPY", 0).await;
    let public = payment(
        &pool,
        alice,
        RecurringPaymentFields {
            public: true,
            name: "Electricity".into(),
            ..fields(alices, "2026-01-05")
        },
    )
    .await;
    payment(&pool, alice, fields(alices, "2026-01-06")).await;
    let own = payment(&pool, bob, fields(bobs, "2026-01-07")).await;

    let list = |include_public, due_until| ListRecurringPayments {
        viewer: Some(bob),
        include_public,
        due_until,
    };
    let ids = |rows: Vec<bookkeeping::entities::db::recurring_payment::RecurringPaymentRow>| {
        rows.into_iter().map(|row| row.id).collect::<Vec<_>>()
    };
    assert_eq!(
        ids(pg(&pool).process(list(true, None)).await.unwrap()),
        vec![public, own]
    );
    assert_eq!(
        ids(pg(&pool).process(list(false, None)).await.unwrap()),
        vec![own]
    );
    assert_eq!(
        ids(pg(&pool)
            .process(list(true, Some(day("2026-01-06"))))
            .await
            .unwrap()),
        vec![public]
    );
}

#[sqlx::test(migrations = "../../migrations")]
async fn due_payments_catch_up_after_downtime(pool: PgPool) {
    let alice = member(&pool, "alice").await;
    currency(&pool, "JPY", 0, "1").await;
    let bank = account(&pool, alice, "Bank", "JPY", 0).await;
    let netflix = payment(
        &pool,
        alice,
        RecurringPaymentFields {
            auto_record: true,
            kind: RecurringKind::Subscription,
            platform: Some("netflix".into()),
            ..fields(bank, "2026-01-31")
        },
    )
    .await;
    // Varying: never recorded automatically.
    payment(
        &pool,
        alice,
        RecurringPaymentFields {
            amount: None,
            ..fields(bank, "2026-01-01")
        },
    )
    .await;

    let recorded = service(&pool)
        .process(RecordDue {
            today: day("2026-03-01"),
        })
        .await
        .unwrap();
    assert_eq!(recorded, 2);
    let rows = pg(&pool)
        .process(ListTransactions {
            viewer: None,
            owner: None,
            account: None,
            category: None,
            kind: None,
            from: None,
            to: None,
            public_only: false,
            after: None,
            limit: 10,
        })
        .await
        .unwrap();
    let days: Vec<_> = rows.iter().map(|row| row.occurred_on).collect();
    assert_eq!(days, vec![day("2026-02-28"), day("2026-01-31")]);
    assert!(
        rows.iter()
            .all(|row| row.recurring_payment_id == Some(netflix))
    );
    assert!(rows.iter().all(|row| row.created_by.is_none()));

    let again = service(&pool)
        .process(RecordDue {
            today: day("2026-03-01"),
        })
        .await
        .unwrap();
    assert_eq!(again, 0);
}
