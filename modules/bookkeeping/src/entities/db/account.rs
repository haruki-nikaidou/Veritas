//! The `bookkeeping.account` table: members' accounts.

use super::currency::CurrencyCode;
use membership::entities::db::member::MemberId;
use rust_decimal::Decimal;
use sqlx::PgConnection;
use time::PrimitiveDateTime;
use uuid::Uuid;
use wakuwaku::entity::sqlx::backend::PgSource;
use wakuwaku::entity::{Entity, Execute, Query, Read, Write};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, sqlx::Type)]
#[sqlx(transparent)]
pub struct AccountId(pub Uuid);

impl AccountId {
    /// A fresh, time-ordered ID.
    pub fn generate() -> Self {
        Self(Uuid::now_v7())
    }
}

text_enum! {
    /// What an account is.
    pub enum AccountKind ("account kind") {
        Cash = "cash",
        Bank = "bank",
        CreditCard = "credit_card",
        /// Prepaid cards and wallet apps.
        EMoney = "e_money",
        Investment = "investment",
        Other = "other",
    }
}

/// A row of `bookkeeping.account`. `owner_id` and `currency` never change.
/// `name` is trimmed, 1 to 64 characters, unique among the owner's
/// accounts whatever its case; `note` is at most 2000 characters.
#[derive(Debug, Clone)]
pub struct AccountEntity {
    pub id: AccountId,
    pub owner_id: MemberId,
    pub name: String,
    pub kind: AccountKind,
    pub currency: CurrencyCode,
    /// In the currency's minor unit; may be negative.
    pub opening_balance: i64,
    pub note: String,
    /// UTC. `None`: in use.
    pub archived_at: Option<PrimitiveDateTime>,
    /// UTC.
    pub created_at: PrimitiveDateTime,
}

impl Entity for AccountEntity {}

/// An account with its balance, and its currency's exponent and rate.
#[derive(Debug, Clone)]
pub struct AccountBalance {
    pub id: AccountId,
    pub owner_id: MemberId,
    pub name: String,
    pub kind: AccountKind,
    pub currency: CurrencyCode,
    pub opening_balance: i64,
    pub note: String,
    /// UTC.
    pub archived_at: Option<PrimitiveDateTime>,
    /// UTC.
    pub created_at: PrimitiveDateTime,
    /// The opening balance, plus incomes, less expenses and transfers out,
    /// plus transfers in; in the currency's minor unit.
    pub balance: i64,
    pub exponent: i16,
    pub rate: Decimal,
}

/// Accounts with their balances, by owner, then name: the one `id`, or
/// `owner`'s, or every one; archived ones only with `include_archived`.
#[derive(Debug, Clone, Copy)]
pub struct ListAccountBalances {
    pub id: Option<AccountId>,
    pub owner: Option<MemberId>,
    pub include_archived: bool,
}

impl Query for ListAccountBalances {
    type Effect = (
        Read<AccountEntity>,
        Read<super::transaction::TransactionEntity>,
        Read<super::currency::CurrencyEntity>,
    );
}

impl Execute<PgSource> for ListAccountBalances {
    type Output = Vec<AccountBalance>;
    type Error = sqlx::Error;

    #[tracing::instrument(skip_all, err)]
    async fn execute(self, conn: &mut PgConnection) -> Result<Self::Output, Self::Error> {
        sqlx::query_file_as!(
            AccountBalance,
            "sql/list_account_balances.sql",
            self.id as Option<AccountId>,
            self.owner as Option<MemberId>,
            self.include_archived,
        )
        .fetch_all(conn)
        .await
    }
}

/// The account `id`, if any.
#[derive(Debug, Clone, Copy)]
pub struct FindAccount {
    pub id: AccountId,
}

impl Query for FindAccount {
    type Effect = Read<AccountEntity>;
}

impl Execute<PgSource> for FindAccount {
    type Output = Option<AccountEntity>;
    type Error = sqlx::Error;

    #[tracing::instrument(skip_all, err)]
    async fn execute(self, conn: &mut PgConnection) -> Result<Self::Output, Self::Error> {
        sqlx::query_as!(
            AccountEntity,
            r#"
            SELECT "id" AS "id: AccountId", "owner_id" AS "owner_id: MemberId", "name",
                   "kind" AS "kind: AccountKind", "currency" AS "currency: CurrencyCode",
                   "opening_balance", "note", "archived_at", "created_at"
            FROM "bookkeeping"."account" WHERE "id" = $1
            "#,
            self.id as AccountId,
        )
        .fetch_optional(conn)
        .await
    }
}

/// Store an account. A name the owner has is a unique violation; an unknown
/// currency or owner a foreign-key violation.
#[derive(Debug, Clone)]
pub struct InsertAccount {
    pub id: AccountId,
    pub owner_id: MemberId,
    pub name: String,
    pub kind: AccountKind,
    pub currency: CurrencyCode,
    pub opening_balance: i64,
    pub note: String,
}

impl Query for InsertAccount {
    type Effect = Write<AccountEntity>;
}

impl Execute<PgSource> for InsertAccount {
    type Output = ();
    type Error = sqlx::Error;

    #[tracing::instrument(skip_all, err)]
    async fn execute(self, conn: &mut PgConnection) -> Result<Self::Output, Self::Error> {
        sqlx::query!(
            r#"
            INSERT INTO "bookkeeping"."account"
                ("id", "owner_id", "name", "kind", "currency", "opening_balance", "note")
            VALUES ($1, $2, $3, $4, $5, $6, $7)
            "#,
            self.id as AccountId,
            self.owner_id as MemberId,
            self.name,
            self.kind as AccountKind,
            self.currency as CurrencyCode,
            self.opening_balance,
            self.note,
        )
        .execute(conn)
        .await?;
        Ok(())
    }
}

/// Change what can change of an account; `None` when there is none. A name
/// the owner has is a unique violation.
#[derive(Debug, Clone)]
pub struct UpdateAccount {
    pub id: AccountId,
    pub name: String,
    pub kind: AccountKind,
    pub opening_balance: i64,
    pub note: String,
    /// UTC.
    pub archived_at: Option<PrimitiveDateTime>,
}

impl Query for UpdateAccount {
    type Effect = Write<AccountEntity>;
}

impl Execute<PgSource> for UpdateAccount {
    type Output = bool;
    type Error = sqlx::Error;

    #[tracing::instrument(skip_all, err)]
    async fn execute(self, conn: &mut PgConnection) -> Result<Self::Output, Self::Error> {
        let updated = sqlx::query!(
            r#"
            UPDATE "bookkeeping"."account"
            SET "name" = $2, "kind" = $3, "opening_balance" = $4, "note" = $5, "archived_at" = $6
            WHERE "id" = $1
            "#,
            self.id as AccountId,
            self.name,
            self.kind as AccountKind,
            self.opening_balance,
            self.note,
            self.archived_at,
        )
        .execute(conn)
        .await?;
        Ok(updated.rows_affected() > 0)
    }
}

/// Delete an account no transaction names, as its account or its transfer
/// target; its recurring payments and share links go with it. Outputs
/// whether it was deleted.
#[derive(Debug, Clone, Copy)]
pub struct DeleteUnusedAccount {
    pub id: AccountId,
}

impl Query for DeleteUnusedAccount {
    type Effect = (
        Write<AccountEntity>,
        Read<super::transaction::TransactionEntity>,
        Write<super::recurring_payment::RecurringPaymentEntity>,
        Write<super::share_link::ShareLinkEntity>,
    );
}

impl Execute<PgSource> for DeleteUnusedAccount {
    type Output = bool;
    type Error = sqlx::Error;

    #[tracing::instrument(skip_all, err)]
    async fn execute(self, conn: &mut PgConnection) -> Result<Self::Output, Self::Error> {
        let deleted = sqlx::query_file!("sql/delete_unused_account.sql", self.id as AccountId)
            .execute(conn)
            .await?;
        Ok(deleted.rows_affected() > 0)
    }
}
