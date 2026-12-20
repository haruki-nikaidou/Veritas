//! What the integration tests share.
//!
//! Needs PostgreSQL (`DATABASE_URL`; each test gets a fresh database) and,
//! for `storage.rs`, Redis (`REDIS_URL`, default `redis://127.0.0.1:6379`).

#![allow(dead_code)]

use base::entities::redis::RedisDb;
use base::services::config::{ConfigLoader, ConfigUpdater};
use membership::entities::db::member::MemberId;
use membership::services::query::MembershipQueryService;
use service_storage::services::quota::QuotaService;
use sqlx::PgPool;
use std::sync::Arc;
use uuid::Uuid;
use wakuwaku::deps::iggy::prelude::{Client, IggyClient};
use wakuwaku::entity::redis::RedisSource;
use wakuwaku::entity::sqlx::backend::PgSource;
use wakuwaku::entity::{Db, ReadWrite};
use wakuwaku::iggy::Publisher;

pub fn redis_url() -> String {
    std::env::var("REDIS_URL").unwrap_or_else(|_| "redis://127.0.0.1:6379".into())
}

pub fn pg(pool: &PgPool) -> Db<PgSource, ReadWrite> {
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

/// A publisher to Iggy (`IGGY_URL`, default `iggy://iggy:iggy@127.0.0.1:8090`;
/// stream `IGGY_STREAM`, default `airi`).
pub async fn publisher() -> Publisher {
    let iggy = IggyClient::from_connection_string(
        &std::env::var("IGGY_URL").unwrap_or_else(|_| "iggy://iggy:iggy@127.0.0.1:8090".into()),
    )
    .unwrap();
    iggy.connect().await.unwrap();
    Publisher::new(
        Arc::new(iggy),
        &std::env::var("IGGY_STREAM").unwrap_or_else(|_| "airi".into()),
    )
    .unwrap()
}

/// The quota service over `pool`, with the default limit as configured.
pub async fn quota(pool: &PgPool) -> QuotaService {
    QuotaService::new(
        pg(pool),
        ConfigLoader::new(Db::new(PgSource::new(pool.clone())), redis().await),
        ConfigUpdater::new(pg(pool), redis().await),
        MembershipQueryService::new(Db::new(PgSource::new(pool.clone()))),
    )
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
