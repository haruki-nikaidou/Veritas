//! The non-simple SQL: reserving and releasing objects, listing members by
//! usage, summing by scope, and listing objects by key prefix.

mod common;

use common::{member, pg};
use kanau::processor::Processor;
use membership::entities::db::member::MemberId;
use service_storage::entities::db::object::{
    ConfirmObject, ListObjects, ReleaseObject, ReserveObject,
};
use service_storage::entities::db::quota::UpsertMemberQuota;
use service_storage::entities::db::usage::{
    FindMemberUsage, ListMemberUsage, MemberUsageRow, ScopeUsageRow, SumUsageByScope,
};
use sqlx::PgPool;
use time::PrimitiveDateTime;
use time::macros::datetime;
use uuid::Uuid;

const AT: PrimitiveDateTime = datetime!(2026-12-01 12:00);

fn reserve(member: MemberId, scope: &str, key: &str, size: i64, limit: i64) -> ReserveObject {
    ReserveObject {
        member,
        scope: scope.to_owned(),
        key: key.to_owned(),
        size_bytes: size,
        limit_bytes: limit,
        at: AT,
    }
}

async fn object_count(pool: &PgPool, member: MemberId) -> i64 {
    sqlx::query_scalar(r#"SELECT count(*) FROM "service_storage"."object" WHERE "member_id" = $1"#)
        .bind(member.0)
        .fetch_one(pool)
        .await
        .unwrap()
}

#[sqlx::test(migrations = "../../migrations")]
async fn a_reservation_charges_within_the_limit(pool: PgPool) {
    let db = pg(&pool);
    let alice = member(&pool, "alice").await;

    assert!(
        db.process(reserve(alice, "notes", "a", 60, 100))
            .await
            .unwrap()
    );
    assert_eq!(
        db.process(FindMemberUsage { member: alice }).await.unwrap(),
        60
    );

    assert!(
        !db.process(reserve(alice, "media", "b", 50, 100))
            .await
            .unwrap()
    );
    assert_eq!(
        db.process(FindMemberUsage { member: alice }).await.unwrap(),
        60
    );
    assert_eq!(object_count(&pool, alice).await, 1);

    assert!(
        db.process(reserve(alice, "notes", "c", 40, 100))
            .await
            .unwrap()
    );
    assert_eq!(
        db.process(FindMemberUsage { member: alice }).await.unwrap(),
        100
    );
}

#[sqlx::test(migrations = "../../migrations")]
async fn a_taken_key_charges_nothing(pool: PgPool) {
    let db = pg(&pool);
    let alice = member(&pool, "alice").await;
    assert!(
        db.process(reserve(alice, "notes", "a", 10, 100))
            .await
            .unwrap()
    );

    let error = db
        .process(reserve(alice, "notes", "a", 10, 100))
        .await
        .unwrap_err();
    assert!(matches!(&error, sqlx::Error::Database(db) if db.is_unique_violation()));
    assert_eq!(
        db.process(FindMemberUsage { member: alice }).await.unwrap(),
        10
    );
}

#[sqlx::test(migrations = "../../migrations")]
async fn an_unknown_member_is_a_foreign_key_violation(pool: PgPool) {
    let error = pg(&pool)
        .process(reserve(MemberId(Uuid::now_v7()), "notes", "a", 10, 100))
        .await
        .unwrap_err();
    assert!(matches!(&error, sqlx::Error::Database(db) if db.is_foreign_key_violation()));
}

#[sqlx::test(migrations = "../../migrations")]
async fn a_release_gives_the_bytes_back(pool: PgPool) {
    let db = pg(&pool);
    let alice = member(&pool, "alice").await;
    assert!(
        db.process(reserve(alice, "notes", "a", 60, 100))
            .await
            .unwrap()
    );
    let release = || ReleaseObject {
        member: alice,
        scope: "notes".to_owned(),
        key: "a".to_owned(),
    };

    assert!(db.process(release()).await.unwrap());
    assert_eq!(
        db.process(FindMemberUsage { member: alice }).await.unwrap(),
        0
    );
    assert_eq!(object_count(&pool, alice).await, 0);

    assert!(!db.process(release()).await.unwrap());
    assert_eq!(
        db.process(FindMemberUsage { member: alice }).await.unwrap(),
        0
    );
}

#[sqlx::test(migrations = "../../migrations")]
async fn members_are_listed_by_usage(pool: PgPool) {
    let db = pg(&pool);
    let alice = member(&pool, "alice").await;
    let bob = member(&pool, "bob").await;
    let carol = member(&pool, "carol").await;
    db.process(UpsertMemberQuota {
        member: alice,
        limit_bytes: 1000,
        at: AT,
    })
    .await
    .unwrap();
    assert!(
        db.process(reserve(bob, "notes", "a", 70, 100))
            .await
            .unwrap()
    );
    assert!(
        db.process(reserve(carol, "notes", "a", 30, 100))
            .await
            .unwrap()
    );
    db.process(ReleaseObject {
        member: carol,
        scope: "notes".to_owned(),
        key: "a".to_owned(),
    })
    .await
    .unwrap();

    assert_eq!(
        db.process(ListMemberUsage).await.unwrap(),
        vec![
            MemberUsageRow {
                member_id: bob,
                limit_bytes: None,
                used_bytes: 70,
            },
            MemberUsageRow {
                member_id: alice,
                limit_bytes: Some(1000),
                used_bytes: 0,
            },
        ]
    );
}

#[sqlx::test(migrations = "../../migrations")]
async fn usage_is_summed_by_scope(pool: PgPool) {
    let db = pg(&pool);
    let alice = member(&pool, "alice").await;
    let bob = member(&pool, "bob").await;
    for (scope, key, size) in [("notes", "a", 10), ("notes", "b", 15), ("media", "a", 40)] {
        assert!(
            db.process(reserve(alice, scope, key, size, 1000))
                .await
                .unwrap()
        );
    }
    assert!(
        db.process(reserve(bob, "notes", "a", 500, 1000))
            .await
            .unwrap()
    );

    assert_eq!(
        db.process(SumUsageByScope { member: alice }).await.unwrap(),
        vec![
            ScopeUsageRow {
                scope: "media".to_owned(),
                bytes: 40,
                objects: 1,
            },
            ScopeUsageRow {
                scope: "notes".to_owned(),
                bytes: 25,
                objects: 2,
            },
        ]
    );
}

#[sqlx::test(migrations = "../../migrations")]
async fn objects_are_listed_by_prefix(pool: PgPool) {
    let db = pg(&pool);
    let alice = member(&pool, "alice").await;
    let bob = member(&pool, "bob").await;
    for key in ["a_b/1", "a_b/2", "axb/1", "b/1", "a_b/0"] {
        assert!(
            db.process(reserve(alice, "notes", key, 1, 1000))
                .await
                .unwrap()
        );
        if key != "a_b/0" {
            assert!(
                db.process(ConfirmObject {
                    member: alice,
                    scope: "notes".to_owned(),
                    key: key.to_owned(),
                    at: AT,
                })
                .await
                .unwrap()
            );
        }
    }
    let list = |member, scope: &str, prefix: &str, after: Option<&str>, limit| ListObjects {
        member,
        scope: scope.to_owned(),
        prefix: prefix.to_owned(),
        after: after.map(str::to_owned),
        limit,
    };
    let keys = |rows: Vec<service_storage::entities::db::object::ObjectEntity>| {
        rows.into_iter().map(|row| row.key).collect::<Vec<_>>()
    };

    assert_eq!(
        keys(
            db.process(list(alice, "notes", "a_", None, 100))
                .await
                .unwrap()
        ),
        ["a_b/1", "a_b/2"]
    );
    assert_eq!(
        keys(
            db.process(list(alice, "notes", "a_", Some("a_b/1"), 100))
                .await
                .unwrap()
        ),
        ["a_b/2"]
    );
    assert_eq!(
        keys(db.process(list(alice, "notes", "", None, 2)).await.unwrap()),
        ["a_b/1", "a_b/2"]
    );
    assert!(
        db.process(list(alice, "media", "", None, 100))
            .await
            .unwrap()
            .is_empty()
    );
    assert!(
        db.process(list(bob, "notes", "", None, 100))
            .await
            .unwrap()
            .is_empty()
    );
}
