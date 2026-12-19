//! What the integration tests share.
//!
//! Needs PostgreSQL (`DATABASE_URL`; each test gets a fresh database), and
//! for some tests Redis (`REDIS_URL`, default `redis://127.0.0.1:6379`).

#![allow(dead_code)]

use base::entities::redis::RedisDb;
use bookkeeping::entities::db::account::{AccountId, AccountKind, InsertAccount};
use bookkeeping::entities::db::currency::{CurrencyCode, InsertCurrency};
use bookkeeping::entities::db::transaction::{
    InsertTransaction, TransactionFields, TransactionId, TransactionKind,
};
use bookkeeping::utils::date::parse_date;
use kanau::processor::Processor;
use membership::entities::db::member::MemberId;
use membership::entities::db::permission::Scope;
use membership::entities::db::role::{InsertCustomRole, InsertRolePermissions, RoleId};
use membership::services::authz_cache::membership_db;
use membership::services::permission_sync::{PermissionSyncService, SyncPermissions};
use rebac::{AuthMethod, Caller, Subject};
use rust_decimal::Decimal;
use sqlx::PgPool;
use std::str::FromStr;
use std::time::SystemTime;
use time::Date;
use uuid::Uuid;
use wakuwaku::entity::redis::RedisSource;
use wakuwaku::entity::sqlx::backend::PgSource;
use wakuwaku::entity::{Db, ReadOnly, ReadWrite};

pub fn redis_url() -> String {
    std::env::var("REDIS_URL").unwrap_or_else(|_| "redis://127.0.0.1:6379".into())
}

pub fn pg(pool: &PgPool) -> Db<PgSource, ReadWrite> {
    Db::new(PgSource::new(pool.clone()))
}

pub fn read_only(pool: &PgPool) -> Db<PgSource, ReadOnly> {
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

/// Write the permissions of `membership` and this module.
pub async fn sync_permissions(pool: &PgPool, redis: RedisDb<ReadWrite>) {
    PermissionSyncService::new(membership_db(pg(pool), redis))
        .process(SyncPermissions {
            specs: membership::permissions::PERMISSIONS
                .iter()
                .chain(bookkeeping::permissions::PERMISSIONS)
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

/// Give `member` a custom organization role holding `permissions`.
pub async fn grant(pool: &PgPool, member: MemberId, permissions: &[&str]) {
    let role = pg(pool)
        .process(InsertCustomRole {
            id: RoleId::generate(),
            scope: Scope::Organization,
            name: format!("role {}", Uuid::now_v7()),
            description: String::new(),
        })
        .await
        .unwrap();
    pg(pool)
        .process(InsertRolePermissions {
            role: role.id,
            scope: role.scope,
            role_kind: role.kind,
            names: permissions.iter().map(|name| (*name).to_owned()).collect(),
        })
        .await
        .unwrap();
    sqlx::query(
        r#"INSERT INTO "membership"."organization_role_grant"
               ("id", "role_id", "role_kind", "subject_id", "subject_kind")
           SELECT $1, "id", "kind", $3, 'member' FROM "membership"."role" WHERE "id" = $2"#,
    )
    .bind(Uuid::now_v7())
    .bind(role.id.0)
    .bind(member.0)
    .execute(pool)
    .await
    .unwrap();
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

pub fn day(text: &str) -> Date {
    parse_date(text).unwrap()
}

/// Add the currency `code`; the first becomes the base.
pub async fn currency(pool: &PgPool, code: &str, exponent: i16, rate: &str) -> CurrencyCode {
    pg(pool)
        .process(InsertCurrency {
            code: CurrencyCode(code.into()),
            exponent,
            rate: Decimal::from_str(rate).unwrap(),
        })
        .await
        .unwrap()
        .code
}

/// An account of `owner` in `currency`.
pub async fn account(
    pool: &PgPool,
    owner: MemberId,
    name: &str,
    currency: &str,
    opening_balance: i64,
) -> AccountId {
    let id = AccountId::generate();
    pg(pool)
        .process(InsertAccount {
            id,
            owner_id: owner,
            name: name.into(),
            kind: AccountKind::Bank,
            currency: CurrencyCode(currency.into()),
            opening_balance,
            note: String::new(),
            institution_id: None,
        })
        .await
        .unwrap();
    id
}

/// An expense or income of `amount` in `account` on `day`.
pub async fn entry(
    pool: &PgPool,
    owner: MemberId,
    account: AccountId,
    kind: TransactionKind,
    amount: i64,
    on: &str,
    public: bool,
) -> TransactionId {
    insert(
        pool,
        owner,
        TransactionFields {
            account_id: account,
            kind,
            amount,
            transfer_account_id: None,
            transfer_amount: None,
            category_id: None,
            occurred_on: day(on),
            payee: String::new(),
            note: String::new(),
            public,
        },
    )
    .await
}

pub async fn insert(pool: &PgPool, owner: MemberId, fields: TransactionFields) -> TransactionId {
    let id = TransactionId::generate();
    pg(pool)
        .process(InsertTransaction {
            id,
            owner_id: owner,
            fields,
            created_by: Some(owner),
        })
        .await
        .unwrap();
    id
}
