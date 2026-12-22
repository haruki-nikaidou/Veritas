//! The `bookkeeping.recurring_payment` table: bills and subscriptions that
//! come due on a schedule.

use super::account::AccountId;
use super::category::CategoryId;
use super::currency::CurrencyCode;
use super::transaction::{TransactionEntity, TransactionId};
use membership::entities::db::member::MemberId;
use sqlx::PgConnection;
use time::{Date, PrimitiveDateTime};
use uuid::Uuid;
use wakuwaku::entity::sqlx::backend::PgSource;
use wakuwaku::entity::{Entity, Execute, Query, Read, Write};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, sqlx::Type)]
#[sqlx(transparent)]
pub struct RecurringPaymentId(pub Uuid);

impl RecurringPaymentId {
    /// A fresh, time-ordered ID.
    pub fn generate() -> Self {
        Self(Uuid::now_v7())
    }
}

text_enum! {
    /// What a recurring payment is.
    pub enum RecurringKind ("recurring payment kind") {
        Bill = "bill",
        Subscription = "subscription",
    }
}

text_enum! {
    /// The unit a recurring payment's interval counts.
    pub enum IntervalUnit ("interval unit") {
        Day = "day",
        Week = "week",
        Month = "month",
        Year = "year",
    }
}

/// A row of `bookkeeping.recurring_payment`.
///
/// `owner_id` owns `account_id` and `transfer_account_id`. `platform` is set
/// only on subscriptions. `auto_record` needs a fixed `amount`. With a
/// `transfer_account_id` (another account), there is no category and the
/// payment is not public; a category is an expense one. `interval_count`
/// is 1 to 366. `start_on <= next_due_on <= end_on` where set.
#[derive(Debug, Clone)]
pub struct RecurringPaymentEntity {
    pub id: RecurringPaymentId,
    pub owner_id: MemberId,
    pub account_id: AccountId,
    pub kind: RecurringKind,
    pub name: String,
    pub platform: Option<String>,
    /// `None`: it varies.
    pub amount: Option<i64>,
    pub transfer_account_id: Option<AccountId>,
    pub category_id: Option<CategoryId>,
    pub public: bool,
    pub auto_record: bool,
    pub interval_unit: IntervalUnit,
    pub interval_count: i16,
    pub start_on: Date,
    pub end_on: Option<Date>,
    /// `None`: ended.
    pub next_due_on: Option<Date>,
    pub note: String,
    /// UTC.
    pub created_at: PrimitiveDateTime,
}

impl Entity for RecurringPaymentEntity {}

/// A recurring payment with its account's currency.
#[derive(Debug, Clone)]
pub struct RecurringPaymentRow {
    pub id: RecurringPaymentId,
    pub owner_id: MemberId,
    pub account_id: AccountId,
    pub kind: RecurringKind,
    pub name: String,
    pub platform: Option<String>,
    pub amount: Option<i64>,
    pub transfer_account_id: Option<AccountId>,
    pub category_id: Option<CategoryId>,
    pub public: bool,
    pub auto_record: bool,
    pub interval_unit: IntervalUnit,
    pub interval_count: i16,
    pub start_on: Date,
    pub end_on: Option<Date>,
    pub next_due_on: Option<Date>,
    pub note: String,
    /// UTC.
    pub created_at: PrimitiveDateTime,
    pub currency: CurrencyCode,
}

/// What a recurring payment holds, as it is stored and replaced.
#[derive(Debug, Clone)]
pub struct RecurringPaymentFields {
    pub account_id: AccountId,
    pub kind: RecurringKind,
    pub name: String,
    pub platform: Option<String>,
    pub amount: Option<i64>,
    pub transfer_account_id: Option<AccountId>,
    pub category_id: Option<CategoryId>,
    pub public: bool,
    pub auto_record: bool,
    pub interval_unit: IntervalUnit,
    pub interval_count: i16,
    pub start_on: Date,
    pub end_on: Option<Date>,
    pub next_due_on: Option<Date>,
    pub note: String,
}

/// Store a recurring payment of `owner_id`. Accounts of another owner, or a
/// category missing or not an expense one, are foreign-key violations.
#[derive(Debug, Clone)]
pub struct InsertRecurringPayment {
    pub id: RecurringPaymentId,
    pub owner_id: MemberId,
    pub fields: RecurringPaymentFields,
}

impl Query for InsertRecurringPayment {
    type Effect = Write<RecurringPaymentEntity>;
}

impl Execute<PgSource> for InsertRecurringPayment {
    type Output = ();
    type Error = sqlx::Error;

    #[tracing::instrument(name = "SQL:InsertRecurringPayment", skip_all, err)]
    async fn execute(self, conn: &mut PgConnection) -> Result<Self::Output, Self::Error> {
        let fields = self.fields;
        sqlx::query!(
            r#"
            INSERT INTO "bookkeeping"."recurring_payment"
                ("id", "owner_id", "account_id", "kind", "name", "platform", "amount",
                 "transfer_account_id", "category_id", "public", "auto_record", "interval_unit",
                 "interval_count", "start_on", "end_on", "next_due_on", "note")
            VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14, $15, $16, $17)
            "#,
            self.id as RecurringPaymentId,
            self.owner_id as MemberId,
            fields.account_id as AccountId,
            fields.kind as RecurringKind,
            fields.name,
            fields.platform,
            fields.amount,
            fields.transfer_account_id as Option<AccountId>,
            fields.category_id as Option<CategoryId>,
            fields.public,
            fields.auto_record,
            fields.interval_unit as IntervalUnit,
            fields.interval_count,
            fields.start_on,
            fields.end_on,
            fields.next_due_on,
            fields.note,
        )
        .execute(conn)
        .await?;
        Ok(())
    }
}

/// Replace the fields of recurring payment `id` of `owner_id`. Outputs
/// whether there was one; violations as for [`InsertRecurringPayment`].
#[derive(Debug, Clone)]
pub struct UpdateRecurringPayment {
    pub id: RecurringPaymentId,
    pub owner_id: MemberId,
    pub fields: RecurringPaymentFields,
}

impl Query for UpdateRecurringPayment {
    type Effect = Write<RecurringPaymentEntity>;
}

impl Execute<PgSource> for UpdateRecurringPayment {
    type Output = bool;
    type Error = sqlx::Error;

    #[tracing::instrument(name = "SQL:UpdateRecurringPayment", skip_all, err)]
    async fn execute(self, conn: &mut PgConnection) -> Result<Self::Output, Self::Error> {
        let fields = self.fields;
        let updated = sqlx::query!(
            r#"
            UPDATE "bookkeeping"."recurring_payment"
            SET "account_id" = $3, "kind" = $4, "name" = $5, "platform" = $6, "amount" = $7,
                "transfer_account_id" = $8, "category_id" = $9, "public" = $10,
                "auto_record" = $11, "interval_unit" = $12, "interval_count" = $13,
                "start_on" = $14, "end_on" = $15, "next_due_on" = $16, "note" = $17
            WHERE "id" = $1 AND "owner_id" = $2
            "#,
            self.id as RecurringPaymentId,
            self.owner_id as MemberId,
            fields.account_id as AccountId,
            fields.kind as RecurringKind,
            fields.name,
            fields.platform,
            fields.amount,
            fields.transfer_account_id as Option<AccountId>,
            fields.category_id as Option<CategoryId>,
            fields.public,
            fields.auto_record,
            fields.interval_unit as IntervalUnit,
            fields.interval_count,
            fields.start_on,
            fields.end_on,
            fields.next_due_on,
            fields.note,
        )
        .execute(conn)
        .await?;
        Ok(updated.rows_affected() > 0)
    }
}

/// Delete a recurring payment; its transactions stay, unlinked. Outputs
/// whether there was one.
#[derive(Debug, Clone, Copy)]
pub struct DeleteRecurringPayment {
    pub id: RecurringPaymentId,
}

impl Query for DeleteRecurringPayment {
    type Effect = (Write<RecurringPaymentEntity>, Write<TransactionEntity>);
}

impl Execute<PgSource> for DeleteRecurringPayment {
    type Output = bool;
    type Error = sqlx::Error;

    #[tracing::instrument(name = "SQL:DeleteRecurringPayment", skip_all, err)]
    async fn execute(self, conn: &mut PgConnection) -> Result<Self::Output, Self::Error> {
        let deleted = sqlx::query!(
            r#"DELETE FROM "bookkeeping"."recurring_payment" WHERE "id" = $1"#,
            self.id as RecurringPaymentId,
        )
        .execute(conn)
        .await?;
        Ok(deleted.rows_affected() > 0)
    }
}

/// Move payment `id` from its next due date `expected_due` to `next_due`
/// (`None`: ended). Outputs whether it was due on `expected_due`.
#[derive(Debug, Clone, Copy)]
pub struct AdvanceRecurringPayment {
    pub id: RecurringPaymentId,
    pub expected_due: Date,
    pub next_due: Option<Date>,
}

impl Query for AdvanceRecurringPayment {
    type Effect = Write<RecurringPaymentEntity>;
}

impl Execute<PgSource> for AdvanceRecurringPayment {
    type Output = bool;
    type Error = sqlx::Error;

    #[tracing::instrument(name = "SQL:AdvanceRecurringPayment", skip_all, err)]
    async fn execute(self, conn: &mut PgConnection) -> Result<Self::Output, Self::Error> {
        let advanced = sqlx::query!(
            r#"
            UPDATE "bookkeeping"."recurring_payment" SET "next_due_on" = $3
            WHERE "id" = $1 AND "next_due_on" = $2
            "#,
            self.id as RecurringPaymentId,
            self.expected_due,
            self.next_due,
        )
        .execute(conn)
        .await?;
        Ok(advanced.rows_affected() > 0)
    }
}

/// The payments recorded automatically that are due on or before `today`,
/// the longest due first; at most `limit`.
#[derive(Debug, Clone, Copy)]
pub struct ListDueAutoPayments {
    pub today: Date,
    pub limit: i64,
}

impl Query for ListDueAutoPayments {
    type Effect = Read<RecurringPaymentEntity>;
}

impl Execute<PgSource> for ListDueAutoPayments {
    type Output = Vec<RecurringPaymentEntity>;
    type Error = sqlx::Error;

    #[tracing::instrument(name = "SQL:ListDueAutoPayments", skip_all, err)]
    async fn execute(self, conn: &mut PgConnection) -> Result<Self::Output, Self::Error> {
        sqlx::query_as!(
            RecurringPaymentEntity,
            r#"
            SELECT "id" AS "id: RecurringPaymentId", "owner_id" AS "owner_id: MemberId",
                   "account_id" AS "account_id: AccountId", "kind" AS "kind: RecurringKind",
                   "name", "platform", "amount",
                   "transfer_account_id" AS "transfer_account_id: AccountId",
                   "category_id" AS "category_id: CategoryId", "public", "auto_record",
                   "interval_unit" AS "interval_unit: IntervalUnit", "interval_count",
                   "start_on", "end_on", "next_due_on", "note", "created_at"
            FROM "bookkeeping"."recurring_payment"
            WHERE "auto_record" AND "next_due_on" <= $1
            ORDER BY "next_due_on" LIMIT $2
            "#,
            self.today,
            self.limit,
        )
        .fetch_all(conn)
        .await
    }
}

/// The recurring payment `id` with its currency, if any.
#[derive(Debug, Clone, Copy)]
pub struct FindRecurringPayment {
    pub id: RecurringPaymentId,
}

impl Query for FindRecurringPayment {
    type Effect = (
        Read<RecurringPaymentEntity>,
        Read<super::account::AccountEntity>,
    );
}

impl Execute<PgSource> for FindRecurringPayment {
    type Output = Option<RecurringPaymentRow>;
    type Error = sqlx::Error;

    #[tracing::instrument(name = "SQL:FindRecurringPayment", skip_all, err)]
    async fn execute(self, conn: &mut PgConnection) -> Result<Self::Output, Self::Error> {
        sqlx::query_file_as!(
            RecurringPaymentRow,
            "sql/find_recurring_payment.sql",
            self.id as RecurringPaymentId,
        )
        .fetch_optional(conn)
        .await
    }
}

/// Recurring payments with their currencies, next due first, ended last,
/// then by name.
#[derive(Debug, Clone, Copy)]
pub struct ListRecurringPayments {
    /// `Some`: only this member's, and with `include_public` everyone's
    /// public ones. `None`: all.
    pub viewer: Option<MemberId>,
    pub include_public: bool,
    /// Only those due on or before this day.
    pub due_until: Option<Date>,
}

impl Query for ListRecurringPayments {
    type Effect = (
        Read<RecurringPaymentEntity>,
        Read<super::account::AccountEntity>,
    );
}

impl Execute<PgSource> for ListRecurringPayments {
    type Output = Vec<RecurringPaymentRow>;
    type Error = sqlx::Error;

    #[tracing::instrument(name = "SQL:ListRecurringPayments", skip_all, err)]
    async fn execute(self, conn: &mut PgConnection) -> Result<Self::Output, Self::Error> {
        sqlx::query_file_as!(
            RecurringPaymentRow,
            "sql/list_recurring_payments.sql",
            self.viewer as Option<MemberId>,
            self.include_public,
            self.due_until,
        )
        .fetch_all(conn)
        .await
    }
}

/// Record the occurrence of payment `id` due on `expected_due` as the
/// transaction `transaction_id` (an expense, or a transfer to the payment's
/// target of the same currency) and move the payment to `next_due`, in one
/// statement. Outputs the transaction's ID; `None` when the payment is not
/// due on `expected_due`, so a repeated call records nothing.
#[derive(Debug, Clone, Copy)]
pub struct RecordOccurrence {
    pub id: RecurringPaymentId,
    pub expected_due: Date,
    pub next_due: Option<Date>,
    pub transaction_id: TransactionId,
    pub amount: i64,
    pub occurred_on: Date,
    /// `None`: recorded automatically.
    pub created_by: Option<MemberId>,
}

impl Query for RecordOccurrence {
    type Effect = (Write<RecurringPaymentEntity>, Write<TransactionEntity>);
}

impl Execute<PgSource> for RecordOccurrence {
    type Output = Option<TransactionId>;
    type Error = sqlx::Error;

    #[tracing::instrument(name = "SQL:RecordOccurrence", skip_all, err)]
    async fn execute(self, conn: &mut PgConnection) -> Result<Self::Output, Self::Error> {
        sqlx::query_file_scalar!(
            "sql/record_occurrence.sql",
            self.id as RecurringPaymentId,
            self.expected_due,
            self.next_due,
            self.transaction_id as TransactionId,
            self.amount,
            self.occurred_on,
            self.created_by as Option<MemberId>,
        )
        .fetch_optional(conn)
        .await
    }
}
