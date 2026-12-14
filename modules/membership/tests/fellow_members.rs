//! `IsGroupMember`: who counts as a member of a group now. A direct
//! membership admits, one of a child group admits for the parent, and a
//! member of another group or one whose window has closed is denied.
//!
//! Needs PostgreSQL (`DATABASE_URL`; each test gets a fresh database) and
//! Redis (`REDIS_URL`, default `redis://127.0.0.1:6379`).

use base::Error;
use base::entities::redis::RedisDb;
use membership::entities::db::group::GroupId;
use membership::services::access::{GroupObject, IsGroupMember, NOT_GROUP_MEMBER};
use membership::services::resolver::PermissionResolver;
use membership::services::window::Window;
use membership::utils::time::utc;
use rebac::{Action, AuthMethod, Caller, Subject};
use sqlx::PgPool;
use std::time::SystemTime;
use time::PrimitiveDateTime;
use uuid::Uuid;
use wakuwaku::entity::redis::RedisSource;
use wakuwaku::entity::sqlx::backend::PgSource;
use wakuwaku::entity::{Db, ReadWrite};
use wakuwaku::proof::{CheckOrder, ValidateError, prove};

async fn resolver(pool: &PgPool) -> PermissionResolver {
    let connection = redis::Client::open(
        std::env::var("REDIS_URL").unwrap_or_else(|_| "redis://127.0.0.1:6379".into()),
    )
    .unwrap()
    .get_connection_manager()
    .await
    .unwrap();
    let redis: RedisDb<ReadWrite> = Db::new(RedisSource::new(connection));
    PermissionResolver::new(Db::new(PgSource::new(pool.clone())), redis)
}

/// An active member named `username`. Its ID is new, so the resolver has
/// nothing cached for it.
async fn member(pool: &PgPool, username: &str) -> Uuid {
    let id = Uuid::now_v7();
    sqlx::query(r#"INSERT INTO "membership"."subject" ("id", "kind") VALUES ($1, 'member')"#)
        .bind(id)
        .execute(pool)
        .await
        .unwrap();
    sqlx::query(
        r#"INSERT INTO "membership"."member" ("id", "state", "username", "display_name")
           VALUES ($1, 'active', $2, $2)"#,
    )
    .bind(id)
    .bind(username)
    .execute(pool)
    .await
    .unwrap();
    id
}

/// A group under `parent`, or a top-level one.
async fn group(pool: &PgPool, slug: &str, parent: Option<GroupId>) -> GroupId {
    let id = Uuid::now_v7();
    sqlx::query(
        r#"INSERT INTO "membership"."group" ("id", "slug", "name", "parent_id")
           VALUES ($1, $2, $2, $3)"#,
    )
    .bind(id)
    .bind(slug)
    .bind(parent.map(|parent| parent.0))
    .execute(pool)
    .await
    .unwrap();
    GroupId(id)
}

/// `member` becomes a direct member of `group` for `window`.
async fn join(pool: &PgPool, group: GroupId, member: Uuid, window: Window) {
    sqlx::query(
        r#"INSERT INTO "membership"."group_membership"
           ("group_id", "subject_id", "valid_from", "valid_until")
           VALUES ($1, $2, $3, $4)"#,
    )
    .bind(group.0)
    .bind(member)
    .bind(window.from)
    .bind(window.until)
    .execute(pool)
    .await
    .unwrap();
}

/// `SystemTime::now()` moved by `offset_secs`, in UTC, whole seconds.
fn at(offset_secs: i64) -> PrimitiveDateTime {
    let now = utc(SystemTime::now()).unwrap();
    let at = now + time::Duration::seconds(offset_secs);
    at.replace_nanosecond(0).unwrap()
}

#[allow(clippy::disallowed_methods)]
fn caller(member: Uuid) -> Caller {
    Caller::new(
        Subject::Member(member),
        Uuid::now_v7(),
        SystemTime::now(),
        vec![AuthMethod::Passkey],
    )
}

/// Whether `member` is proven a member of `group`.
async fn is_group_member(
    resolver: &PermissionResolver,
    member: Uuid,
    group: GroupId,
) -> Result<(), ValidateError<Error>> {
    prove::<_, IsGroupMember>(
        Action::new(caller(member), GroupObject(group)),
        resolver,
        CheckOrder::Sequential,
    )
    .await
    .map(|_| ())
}

#[sqlx::test(migrations = "../../migrations")]
async fn a_direct_member_is_admitted(pool: PgPool) {
    let resolver = resolver(&pool).await;
    let team = group(&pool, "team", None).await;
    let alice = member(&pool, "alice").await;
    join(&pool, team, alice, Window::default()).await;

    is_group_member(&resolver, alice, team).await.unwrap();
}

#[sqlx::test(migrations = "../../migrations")]
async fn a_member_of_a_child_group_is_admitted_for_the_parent(pool: PgPool) {
    let resolver = resolver(&pool).await;
    let parent = group(&pool, "parent", None).await;
    let child = group(&pool, "child", Some(parent)).await;
    let alice = member(&pool, "alice").await;
    join(&pool, child, alice, Window::default()).await;

    is_group_member(&resolver, alice, parent).await.unwrap();
}

#[sqlx::test(migrations = "../../migrations")]
async fn a_member_of_another_group_is_denied(pool: PgPool) {
    let resolver = resolver(&pool).await;
    let team = group(&pool, "team", None).await;
    let other = group(&pool, "other", None).await;
    let alice = member(&pool, "alice").await;
    join(&pool, other, alice, Window::default()).await;

    let result = is_group_member(&resolver, alice, team).await;
    assert!(
        matches!(result, Err(ValidateError::Deny(reason)) if reason == NOT_GROUP_MEMBER),
        "{result:?}"
    );
}

#[sqlx::test(migrations = "../../migrations")]
async fn a_member_whose_window_has_closed_is_denied(pool: PgPool) {
    let resolver = resolver(&pool).await;
    let team = group(&pool, "team", None).await;
    let alice = member(&pool, "alice").await;
    join(
        &pool,
        team,
        alice,
        Window {
            from: Some(at(-7200)),
            until: Some(at(-3600)),
        },
    )
    .await;

    let result = is_group_member(&resolver, alice, team).await;
    assert!(
        matches!(result, Err(ValidateError::Deny(reason)) if reason == NOT_GROUP_MEMBER),
        "{result:?}"
    );
}
