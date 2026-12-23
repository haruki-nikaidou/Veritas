//! What the integration tests share.
//!
//! Needs PostgreSQL with pgvector (`DATABASE_URL`; each test gets a fresh
//! database), and for some tests Redis (`REDIS_URL`, default
//! `redis://127.0.0.1:6379`) and Iggy (`IGGY_URL`, default
//! `iggy://iggy:iggy@127.0.0.1:8090`, with the stream `IGGY_STREAM`,
//! default `airi`, and the `ai_agent_usage` and `home_agent_turn` topics
//! provisioned).

#![allow(dead_code)]

/// Script sessions refuse to start without it.
#[global_allocator]
static ALLOCATOR: automation_script::Allocator = automation_script::Allocator;

pub mod env;

use base::entities::redis::RedisDb;
use base::events::Publisher;
use home_agent::entities::db::session::{InsertSession, SessionEntity, SessionId};
use kanau::processor::Processor;
use membership::entities::db::member::MemberId;
use membership::services::authz_cache::membership_db;
use membership::services::permission_sync::{PermissionSyncService, SyncPermissions};
use rebac::{AuthMethod, Caller, Subject};
use sqlx::PgPool;
use std::sync::Arc;
use std::time::SystemTime;
use uuid::Uuid;
use wakuwaku::deps::iggy::prelude::{Client, IggyClient};
use wakuwaku::entity::redis::RedisSource;
use wakuwaku::entity::sqlx::backend::PgSource;
use wakuwaku::entity::{Db, ReadOnly, ReadWrite};

const ROOT_ROLE: &str = "00000000-0000-7000-8000-000000000001";

pub fn redis_url() -> String {
    std::env::var("REDIS_URL").unwrap_or_else(|_| "redis://127.0.0.1:6379".into())
}

pub fn pg(pool: &PgPool) -> Db<PgSource, ReadWrite> {
    Db::new(PgSource::new(pool.clone()))
}

pub fn pg_read(pool: &PgPool) -> Db<PgSource, ReadOnly> {
    Db::new(PgSource::new(pool.clone()))
}

pub async fn redis() -> RedisDb<ReadWrite> {
    let connection = redis::Client::open(redis_url())
        .unwrap()
        .get_connection_manager()
        .await
        .unwrap();
    Db::new(RedisSource::new(connection))
}

/// The Iggy stream the topics are in.
pub fn iggy_stream() -> String {
    std::env::var("IGGY_STREAM").unwrap_or_else(|_| "airi".into())
}

pub async fn iggy() -> IggyClient {
    let iggy = IggyClient::from_connection_string(
        &std::env::var("IGGY_URL").unwrap_or_else(|_| "iggy://iggy:iggy@127.0.0.1:8090".into()),
    )
    .unwrap();
    iggy.connect().await.unwrap();
    iggy
}

pub async fn publisher() -> Publisher {
    Publisher::new(Arc::new(iggy().await), &iggy_stream()).unwrap()
}

/// Write the permissions of `membership` and `ai_agent`.
pub async fn sync_permissions(pool: &PgPool, redis: RedisDb<ReadWrite>) {
    PermissionSyncService::new(membership_db(pg(pool), redis))
        .process(SyncPermissions {
            specs: membership::permissions::PERMISSIONS
                .iter()
                .chain(ai_agent::permissions::PERMISSIONS)
                .copied()
                .collect(),
        })
        .await
        .unwrap();
}

/// An active member named `username`.
pub async fn member(pool: &PgPool, username: &str) -> MemberId {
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
    MemberId(id)
}

/// Make `member` root.
pub async fn make_root(pool: &PgPool, member: MemberId) {
    sqlx::query(
        r#"INSERT INTO "membership"."organization_role_grant"
               ("id", "role_id", "role_kind", "subject_id", "subject_kind")
           SELECT $1, "id", "kind", $3, 'member' FROM "membership"."role" WHERE "id" = $2::uuid"#,
    )
    .bind(Uuid::now_v7())
    .bind(ROOT_ROLE)
    .bind(member.0)
    .execute(pool)
    .await
    .unwrap();
}

/// A session of `member` without toolsets or internet.
pub async fn session(pool: &PgPool, member: MemberId) -> SessionEntity {
    pg(pool)
        .process(InsertSession {
            id: SessionId::generate(),
            member,
            model: None,
            reasoning: None,
            toolsets: vec![],
            internet: false,
        })
        .await
        .unwrap()
}

#[allow(clippy::disallowed_methods)]
pub fn caller(member: MemberId) -> Caller {
    Caller::new(
        Subject::Member(member.0),
        Uuid::now_v7(),
        SystemTime::now(),
        vec![AuthMethod::Passkey],
    )
}
