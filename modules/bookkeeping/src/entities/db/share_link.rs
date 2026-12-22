//! The `bookkeeping.share_link` table: links showing one account or one
//! transaction to any member holding `bookkeeping.base`.

use super::account::AccountId;
use super::transaction::TransactionId;
use membership::entities::db::member::MemberId;
use sqlx::PgConnection;
use time::PrimitiveDateTime;
use uuid::Uuid;
use wakuwaku::entity::sqlx::backend::PgSource;
use wakuwaku::entity::{Entity, Execute, Query, Read, Write};

/// A row of `bookkeeping.share_link`. Exactly one of `account_id` and
/// `transaction_id` is set. `token` is 32 lowercase hex digits, unique.
#[derive(Debug, Clone)]
pub struct ShareLinkEntity {
    pub id: Uuid,
    pub token: String,
    pub account_id: Option<AccountId>,
    pub transaction_id: Option<TransactionId>,
    /// `None`: a purged member.
    pub created_by: Option<MemberId>,
    /// UTC. `None`: never expires.
    pub expires_at: Option<PrimitiveDateTime>,
    /// UTC.
    pub created_at: PrimitiveDateTime,
}

impl Entity for ShareLinkEntity {}

/// Store a link to `account_id` or `transaction_id`, exactly one.
#[derive(Debug, Clone)]
pub struct InsertShareLink {
    pub id: Uuid,
    pub token: String,
    pub account_id: Option<AccountId>,
    pub transaction_id: Option<TransactionId>,
    pub created_by: Option<MemberId>,
    /// UTC.
    pub expires_at: Option<PrimitiveDateTime>,
}

impl Query for InsertShareLink {
    type Effect = Write<ShareLinkEntity>;
}

impl Execute<PgSource> for InsertShareLink {
    type Output = ShareLinkEntity;
    type Error = sqlx::Error;

    #[tracing::instrument(name = "SQL:InsertShareLink", skip_all, err)]
    async fn execute(self, conn: &mut PgConnection) -> Result<Self::Output, Self::Error> {
        sqlx::query_as!(
            ShareLinkEntity,
            r#"
            INSERT INTO "bookkeeping"."share_link"
                ("id", "token", "account_id", "transaction_id", "created_by", "expires_at")
            VALUES ($1, $2, $3, $4, $5, $6)
            RETURNING "id", "token", "account_id" AS "account_id: AccountId",
                      "transaction_id" AS "transaction_id: TransactionId",
                      "created_by" AS "created_by: MemberId", "expires_at", "created_at"
            "#,
            self.id,
            self.token,
            self.account_id as Option<AccountId>,
            self.transaction_id as Option<TransactionId>,
            self.created_by as Option<MemberId>,
            self.expires_at,
        )
        .fetch_one(conn)
        .await
    }
}

/// The link `id`, if any.
#[derive(Debug, Clone, Copy)]
pub struct FindShareLink {
    pub id: Uuid,
}

impl Query for FindShareLink {
    type Effect = Read<ShareLinkEntity>;
}

impl Execute<PgSource> for FindShareLink {
    type Output = Option<ShareLinkEntity>;
    type Error = sqlx::Error;

    #[tracing::instrument(name = "SQL:FindShareLink", skip_all, err)]
    async fn execute(self, conn: &mut PgConnection) -> Result<Self::Output, Self::Error> {
        sqlx::query_as!(
            ShareLinkEntity,
            r#"
            SELECT "id", "token", "account_id" AS "account_id: AccountId",
                   "transaction_id" AS "transaction_id: TransactionId",
                   "created_by" AS "created_by: MemberId", "expires_at", "created_at"
            FROM "bookkeeping"."share_link" WHERE "id" = $1
            "#,
            self.id,
        )
        .fetch_optional(conn)
        .await
    }
}

/// The link of `token`, if any, expired or not.
#[derive(Debug, Clone)]
pub struct FindShareLinkByToken {
    pub token: String,
}

impl Query for FindShareLinkByToken {
    type Effect = Read<ShareLinkEntity>;
}

impl Execute<PgSource> for FindShareLinkByToken {
    type Output = Option<ShareLinkEntity>;
    type Error = sqlx::Error;

    #[tracing::instrument(name = "SQL:FindShareLinkByToken", skip_all, err)]
    async fn execute(self, conn: &mut PgConnection) -> Result<Self::Output, Self::Error> {
        sqlx::query_as!(
            ShareLinkEntity,
            r#"
            SELECT "id", "token", "account_id" AS "account_id: AccountId",
                   "transaction_id" AS "transaction_id: TransactionId",
                   "created_by" AS "created_by: MemberId", "expires_at", "created_at"
            FROM "bookkeeping"."share_link" WHERE "token" = $1
            "#,
            self.token,
        )
        .fetch_optional(conn)
        .await
    }
}

/// The links to an account, newest first.
#[derive(Debug, Clone, Copy)]
pub struct ListShareLinksOfAccount {
    pub account: AccountId,
}

impl Query for ListShareLinksOfAccount {
    type Effect = Read<ShareLinkEntity>;
}

impl Execute<PgSource> for ListShareLinksOfAccount {
    type Output = Vec<ShareLinkEntity>;
    type Error = sqlx::Error;

    #[tracing::instrument(name = "SQL:ListShareLinksOfAccount", skip_all, err)]
    async fn execute(self, conn: &mut PgConnection) -> Result<Self::Output, Self::Error> {
        sqlx::query_as!(
            ShareLinkEntity,
            r#"
            SELECT "id", "token", "account_id" AS "account_id: AccountId",
                   "transaction_id" AS "transaction_id: TransactionId",
                   "created_by" AS "created_by: MemberId", "expires_at", "created_at"
            FROM "bookkeeping"."share_link" WHERE "account_id" = $1
            ORDER BY "id" DESC
            "#,
            self.account as AccountId,
        )
        .fetch_all(conn)
        .await
    }
}

/// The links to a transaction, newest first.
#[derive(Debug, Clone, Copy)]
pub struct ListShareLinksOfTransaction {
    pub transaction: TransactionId,
}

impl Query for ListShareLinksOfTransaction {
    type Effect = Read<ShareLinkEntity>;
}

impl Execute<PgSource> for ListShareLinksOfTransaction {
    type Output = Vec<ShareLinkEntity>;
    type Error = sqlx::Error;

    #[tracing::instrument(name = "SQL:ListShareLinksOfTransaction", skip_all, err)]
    async fn execute(self, conn: &mut PgConnection) -> Result<Self::Output, Self::Error> {
        sqlx::query_as!(
            ShareLinkEntity,
            r#"
            SELECT "id", "token", "account_id" AS "account_id: AccountId",
                   "transaction_id" AS "transaction_id: TransactionId",
                   "created_by" AS "created_by: MemberId", "expires_at", "created_at"
            FROM "bookkeeping"."share_link" WHERE "transaction_id" = $1
            ORDER BY "id" DESC
            "#,
            self.transaction as TransactionId,
        )
        .fetch_all(conn)
        .await
    }
}

/// Delete (revoke) a link. Outputs whether there was one.
#[derive(Debug, Clone, Copy)]
pub struct DeleteShareLink {
    pub id: Uuid,
}

impl Query for DeleteShareLink {
    type Effect = Write<ShareLinkEntity>;
}

impl Execute<PgSource> for DeleteShareLink {
    type Output = bool;
    type Error = sqlx::Error;

    #[tracing::instrument(name = "SQL:DeleteShareLink", skip_all, err)]
    async fn execute(self, conn: &mut PgConnection) -> Result<Self::Output, Self::Error> {
        let deleted = sqlx::query!(
            r#"DELETE FROM "bookkeeping"."share_link" WHERE "id" = $1"#,
            self.id,
        )
        .execute(conn)
        .await?;
        Ok(deleted.rows_affected() > 0)
    }
}
