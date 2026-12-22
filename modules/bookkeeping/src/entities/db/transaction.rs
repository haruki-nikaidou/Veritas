//! The `bookkeeping.transaction` table: expenses, incomes and transfers.

use super::account::AccountId;
use super::category::CategoryId;
use super::currency::CurrencyCode;
use super::recurring_payment::RecurringPaymentId;
use membership::entities::db::member::MemberId;
use sqlx::PgConnection;
use time::{Date, PrimitiveDateTime};
use uuid::Uuid;
use wakuwaku::entity::sqlx::backend::PgSource;
use wakuwaku::entity::{Entity, Execute, Query, Read, Write};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, sqlx::Type)]
#[sqlx(transparent)]
pub struct TransactionId(pub Uuid);

impl TransactionId {
    /// A fresh, time-ordered ID.
    pub fn generate() -> Self {
        Self(Uuid::now_v7())
    }
}

text_enum! {
    /// What a transaction does to its account.
    pub enum TransactionKind ("transaction kind") {
        Expense = "expense",
        Income = "income",
        /// Money moved to another account of the same owner.
        Transfer = "transfer",
    }
}

/// A row of `bookkeeping.transaction`.
///
/// `owner_id` is the owner of `account_id` and of `transfer_account_id`.
/// A transfer has `transfer_account_id` (not `account_id`) and a positive
/// `transfer_amount`, no category and is never public; any other kind has
/// neither transfer field. A category's kind is the transaction's.
#[derive(Debug, Clone)]
pub struct TransactionEntity {
    pub id: TransactionId,
    pub owner_id: MemberId,
    pub account_id: AccountId,
    pub kind: TransactionKind,
    /// In the account currency's minor unit; positive.
    pub amount: i64,
    pub transfer_account_id: Option<AccountId>,
    /// In the minor unit of the transfer target's currency.
    pub transfer_amount: Option<i64>,
    pub category_id: Option<CategoryId>,
    pub occurred_on: Date,
    pub payee: String,
    pub note: String,
    pub public: bool,
    pub recurring_payment_id: Option<RecurringPaymentId>,
    /// `None`: recorded automatically, or by a purged member.
    pub created_by: Option<MemberId>,
    /// UTC.
    pub created_at: PrimitiveDateTime,
}

impl Entity for TransactionEntity {}

/// A transaction with the currencies of its accounts.
#[derive(Debug, Clone)]
pub struct TransactionRow {
    pub id: TransactionId,
    pub owner_id: MemberId,
    pub account_id: AccountId,
    pub kind: TransactionKind,
    pub amount: i64,
    pub transfer_account_id: Option<AccountId>,
    pub transfer_amount: Option<i64>,
    pub category_id: Option<CategoryId>,
    pub occurred_on: Date,
    pub payee: String,
    pub note: String,
    pub public: bool,
    pub recurring_payment_id: Option<RecurringPaymentId>,
    pub created_by: Option<MemberId>,
    /// UTC.
    pub created_at: PrimitiveDateTime,
    /// The account's currency.
    pub currency: CurrencyCode,
    /// The transfer target's currency.
    pub transfer_currency: Option<CurrencyCode>,
}

/// What a transaction holds, as it is stored and replaced.
#[derive(Debug, Clone)]
pub struct TransactionFields {
    pub account_id: AccountId,
    pub kind: TransactionKind,
    pub amount: i64,
    pub transfer_account_id: Option<AccountId>,
    pub transfer_amount: Option<i64>,
    pub category_id: Option<CategoryId>,
    pub occurred_on: Date,
    pub payee: String,
    pub note: String,
    pub public: bool,
}

/// Store a transaction of `owner_id`. Accounts of another owner, or a
/// category missing or of another kind, are foreign-key violations.
#[derive(Debug, Clone)]
pub struct InsertTransaction {
    pub id: TransactionId,
    pub owner_id: MemberId,
    pub fields: TransactionFields,
    pub created_by: Option<MemberId>,
}

impl Query for InsertTransaction {
    type Effect = Write<TransactionEntity>;
}

impl Execute<PgSource> for InsertTransaction {
    type Output = ();
    type Error = sqlx::Error;

    #[tracing::instrument(name = "SQL:InsertTransaction", skip_all, err)]
    async fn execute(self, conn: &mut PgConnection) -> Result<Self::Output, Self::Error> {
        let fields = self.fields;
        sqlx::query!(
            r#"
            INSERT INTO "bookkeeping"."transaction"
                ("id", "owner_id", "account_id", "kind", "amount", "transfer_account_id",
                 "transfer_amount", "category_id", "occurred_on", "payee", "note", "public",
                 "created_by")
            VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13)
            "#,
            self.id as TransactionId,
            self.owner_id as MemberId,
            fields.account_id as AccountId,
            fields.kind as TransactionKind,
            fields.amount,
            fields.transfer_account_id as Option<AccountId>,
            fields.transfer_amount,
            fields.category_id as Option<CategoryId>,
            fields.occurred_on,
            fields.payee,
            fields.note,
            fields.public,
            self.created_by as Option<MemberId>,
        )
        .execute(conn)
        .await?;
        Ok(())
    }
}

/// Replace the fields of transaction `id` of `owner_id`. Outputs whether
/// there was one; violations as for [`InsertTransaction`].
#[derive(Debug, Clone)]
pub struct UpdateTransaction {
    pub id: TransactionId,
    pub owner_id: MemberId,
    pub fields: TransactionFields,
}

impl Query for UpdateTransaction {
    type Effect = Write<TransactionEntity>;
}

impl Execute<PgSource> for UpdateTransaction {
    type Output = bool;
    type Error = sqlx::Error;

    #[tracing::instrument(name = "SQL:UpdateTransaction", skip_all, err)]
    async fn execute(self, conn: &mut PgConnection) -> Result<Self::Output, Self::Error> {
        let fields = self.fields;
        let updated = sqlx::query!(
            r#"
            UPDATE "bookkeeping"."transaction"
            SET "account_id" = $3, "kind" = $4, "amount" = $5, "transfer_account_id" = $6,
                "transfer_amount" = $7, "category_id" = $8, "occurred_on" = $9, "payee" = $10,
                "note" = $11, "public" = $12
            WHERE "id" = $1 AND "owner_id" = $2
            "#,
            self.id as TransactionId,
            self.owner_id as MemberId,
            fields.account_id as AccountId,
            fields.kind as TransactionKind,
            fields.amount,
            fields.transfer_account_id as Option<AccountId>,
            fields.transfer_amount,
            fields.category_id as Option<CategoryId>,
            fields.occurred_on,
            fields.payee,
            fields.note,
            fields.public,
        )
        .execute(conn)
        .await?;
        Ok(updated.rows_affected() > 0)
    }
}

/// Delete a transaction, with its share links. Outputs whether there was
/// one.
#[derive(Debug, Clone, Copy)]
pub struct DeleteTransaction {
    pub id: TransactionId,
}

impl Query for DeleteTransaction {
    type Effect = (
        Write<TransactionEntity>,
        Write<super::share_link::ShareLinkEntity>,
    );
}

impl Execute<PgSource> for DeleteTransaction {
    type Output = bool;
    type Error = sqlx::Error;

    #[tracing::instrument(name = "SQL:DeleteTransaction", skip_all, err)]
    async fn execute(self, conn: &mut PgConnection) -> Result<Self::Output, Self::Error> {
        let deleted = sqlx::query!(
            r#"DELETE FROM "bookkeeping"."transaction" WHERE "id" = $1"#,
            self.id as TransactionId,
        )
        .execute(conn)
        .await?;
        Ok(deleted.rows_affected() > 0)
    }
}

/// The transaction `id` with its currencies, if any.
#[derive(Debug, Clone, Copy)]
pub struct FindTransaction {
    pub id: TransactionId,
}

impl Query for FindTransaction {
    type Effect = (Read<TransactionEntity>, Read<super::account::AccountEntity>);
}

impl Execute<PgSource> for FindTransaction {
    type Output = Option<TransactionRow>;
    type Error = sqlx::Error;

    #[tracing::instrument(name = "SQL:FindTransaction", skip_all, err)]
    async fn execute(self, conn: &mut PgConnection) -> Result<Self::Output, Self::Error> {
        sqlx::query_file_as!(
            TransactionRow,
            "sql/find_transaction.sql",
            self.id as TransactionId,
        )
        .fetch_optional(conn)
        .await
    }
}

/// A page of transactions, newest first (day, then ID), with their
/// currencies. Every filter that is `None` (or `false`) matches all.
#[derive(Debug, Clone, Copy)]
pub struct ListTransactions {
    /// `Some`: only this member's and everyone's public ones. `None`: all.
    pub viewer: Option<MemberId>,
    pub owner: Option<MemberId>,
    /// Its own transactions and the transfers into it.
    pub account: Option<AccountId>,
    /// The category, or any of its children.
    pub category: Option<CategoryId>,
    pub kind: Option<TransactionKind>,
    /// Inclusive.
    pub from: Option<Date>,
    /// Inclusive.
    pub to: Option<Date>,
    pub public_only: bool,
    /// Only rows before this `(day, id)`.
    pub after: Option<(Date, TransactionId)>,
    pub limit: i64,
}

impl Query for ListTransactions {
    type Effect = (
        Read<TransactionEntity>,
        Read<super::account::AccountEntity>,
        Read<super::category::CategoryEntity>,
    );
}

impl Execute<PgSource> for ListTransactions {
    type Output = Vec<TransactionRow>;
    type Error = sqlx::Error;

    #[tracing::instrument(name = "SQL:ListTransactions", skip_all, err)]
    async fn execute(self, conn: &mut PgConnection) -> Result<Self::Output, Self::Error> {
        let (after_day, after_id) = self.after.unzip();
        sqlx::query_file_as!(
            TransactionRow,
            "sql/list_transactions.sql",
            self.viewer as Option<MemberId>,
            self.owner as Option<MemberId>,
            self.account as Option<AccountId>,
            self.category as Option<CategoryId>,
            self.kind as Option<TransactionKind>,
            self.from,
            self.to,
            self.public_only,
            after_day,
            after_id as Option<TransactionId>,
            self.limit,
        )
        .fetch_all(conn)
        .await
    }
}

/// A sum of expenses or incomes in one month, category and currency.
#[derive(Debug, Clone)]
pub struct MonthCategorySum {
    /// The first day of the month.
    pub month: Date,
    /// `Expense` or `Income`.
    pub kind: TransactionKind,
    pub category_id: Option<CategoryId>,
    pub currency: CurrencyCode,
    pub total: i64,
}

/// Expense and income sums by month, kind, category and currency from
/// `from` to `to` (inclusive), transfers left out: `owner`'s, or everyone's.
/// By month, then kind.
#[derive(Debug, Clone, Copy)]
pub struct SumByMonthCategory {
    pub owner: Option<MemberId>,
    pub from: Date,
    pub to: Date,
}

impl Query for SumByMonthCategory {
    type Effect = (Read<TransactionEntity>, Read<super::account::AccountEntity>);
}

impl Execute<PgSource> for SumByMonthCategory {
    type Output = Vec<MonthCategorySum>;
    type Error = sqlx::Error;

    #[tracing::instrument(name = "SQL:SumByMonthCategory", skip_all, err)]
    async fn execute(self, conn: &mut PgConnection) -> Result<Self::Output, Self::Error> {
        sqlx::query_file_as!(
            MonthCategorySum,
            "sql/sum_by_month_category.sql",
            self.owner as Option<MemberId>,
            self.from,
            self.to,
        )
        .fetch_all(conn)
        .await
    }
}
