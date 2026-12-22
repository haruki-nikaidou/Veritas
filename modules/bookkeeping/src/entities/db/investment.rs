//! The `bookkeeping.investment` table: the terms of the accounts that pay
//! interest on what they hold.

use super::account::AccountId;
use super::category::CategoryId;
use membership::entities::db::member::MemberId;
use rust_decimal::Decimal;
use sqlx::PgConnection;
use time::{Date, PrimitiveDateTime};
use wakuwaku::entity::sqlx::backend::PgSource;
use wakuwaku::entity::{Entity, Execute, Query, Read, Write};

text_enum! {
    /// What an investment is.
    pub enum InvestmentKind ("investment kind") {
        /// Pays everything out on its maturity.
        TermDeposit = "term_deposit",
        /// No maturity: a notice asks for a withdrawal of some or all of it.
        NoticeDeposit = "notice_deposit",
        /// Held to maturity, like a term deposit; coupons are not modelled.
        Bond = "bond",
    }
}

impl InvestmentKind {
    /// Whether money comes back only when a notice asks for it.
    pub const fn on_notice(self) -> bool {
        matches!(self, Self::NoticeDeposit)
    }
}

/// A row of `bookkeeping.investment`: the terms of account `account_id`,
/// which holds the principal.
///
/// `owner_id` owns the account and `payout_account_id` (another account).
/// `rate` is 0 to 100. A term deposit or a bond has `payout_on` (its
/// maturity, after `opened_on`), no `payout_amount` and no notice days. A
/// notice deposit has `payout_on` (not before `opened_on`) only while a
/// notice is pending, `payout_amount` (positive) only with it, and never
/// `auto_record`. Its days are 0 to 3660. A category is an income one.
#[derive(Debug, Clone)]
pub struct InvestmentEntity {
    pub account_id: AccountId,
    pub owner_id: MemberId,
    pub kind: InvestmentKind,
    /// Percent a year, simple interest.
    pub rate: Decimal,
    /// The day interest counts from.
    pub opened_on: Date,
    /// The day money comes back; `None`: a notice deposit without a notice.
    pub payout_on: Option<Date>,
    /// The principal a pending notice withdraws; `None`: everything.
    pub payout_amount: Option<i64>,
    pub min_hold_days: i16,
    pub notice_days: i16,
    /// `None`: chosen when a payout is recorded.
    pub payout_account_id: Option<AccountId>,
    /// The income category of the interest.
    pub category_id: Option<CategoryId>,
    pub auto_record: bool,
    /// `None`: open.
    pub closed_on: Option<Date>,
    /// UTC.
    pub created_at: PrimitiveDateTime,
}

impl Entity for InvestmentEntity {}

/// The terms a member sets, as they are stored and replaced.
#[derive(Debug, Clone)]
pub struct InvestmentTerms {
    pub rate: Decimal,
    pub opened_on: Date,
    pub payout_on: Option<Date>,
    pub min_hold_days: i16,
    pub notice_days: i16,
    pub payout_account_id: Option<AccountId>,
    pub category_id: Option<CategoryId>,
    pub auto_record: bool,
}

/// Investments: the one of `account`, or `owner`'s, or every one; closed
/// ones only with `include_closed`. In no order.
#[derive(Debug, Clone, Copy)]
pub struct ListInvestments {
    pub account: Option<AccountId>,
    pub owner: Option<MemberId>,
    pub include_closed: bool,
}

impl Query for ListInvestments {
    type Effect = Read<InvestmentEntity>;
}

impl Execute<PgSource> for ListInvestments {
    type Output = Vec<InvestmentEntity>;
    type Error = sqlx::Error;

    #[tracing::instrument(name = "SQL:ListInvestments", skip_all, err)]
    async fn execute(self, conn: &mut PgConnection) -> Result<Self::Output, Self::Error> {
        sqlx::query_file_as!(
            InvestmentEntity,
            "sql/list_investments.sql",
            self.account as Option<AccountId>,
            self.owner as Option<MemberId>,
            self.include_closed,
        )
        .fetch_all(conn)
        .await
    }
}

/// Store the terms of `account_id`, an account of `owner_id`. An account
/// that has terms is a unique violation; accounts of another owner, or a
/// category missing or not an income one, are foreign-key violations.
#[derive(Debug, Clone)]
pub struct InsertInvestment {
    pub account_id: AccountId,
    pub owner_id: MemberId,
    pub kind: InvestmentKind,
    pub terms: InvestmentTerms,
}

impl Query for InsertInvestment {
    type Effect = Write<InvestmentEntity>;
}

impl Execute<PgSource> for InsertInvestment {
    type Output = ();
    type Error = sqlx::Error;

    #[tracing::instrument(name = "SQL:InsertInvestment", skip_all, err)]
    async fn execute(self, conn: &mut PgConnection) -> Result<Self::Output, Self::Error> {
        let terms = self.terms;
        sqlx::query!(
            r#"
            INSERT INTO "bookkeeping"."investment"
                ("account_id", "owner_id", "kind", "rate", "opened_on", "payout_on", "min_hold_days",
                 "notice_days", "payout_account_id", "category_id", "auto_record")
            VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11)
            "#,
            self.account_id as AccountId,
            self.owner_id as MemberId,
            self.kind as InvestmentKind,
            terms.rate,
            terms.opened_on,
            terms.payout_on,
            terms.min_hold_days,
            terms.notice_days,
            terms.payout_account_id as Option<AccountId>,
            terms.category_id as Option<CategoryId>,
            terms.auto_record,
        )
        .execute(conn)
        .await?;
        Ok(())
    }
}

/// Replace the terms of `account_id`. Outputs whether it has any;
/// violations as for [`InsertInvestment`].
#[derive(Debug, Clone)]
pub struct UpdateInvestmentTerms {
    pub account_id: AccountId,
    pub terms: InvestmentTerms,
}

impl Query for UpdateInvestmentTerms {
    type Effect = Write<InvestmentEntity>;
}

impl Execute<PgSource> for UpdateInvestmentTerms {
    type Output = bool;
    type Error = sqlx::Error;

    #[tracing::instrument(name = "SQL:UpdateInvestmentTerms", skip_all, err)]
    async fn execute(self, conn: &mut PgConnection) -> Result<Self::Output, Self::Error> {
        let terms = self.terms;
        let updated = sqlx::query!(
            r#"
            UPDATE "bookkeeping"."investment"
            SET "rate" = $2, "opened_on" = $3, "payout_on" = $4, "min_hold_days" = $5,
                "notice_days" = $6, "payout_account_id" = $7, "category_id" = $8, "auto_record" = $9
            WHERE "account_id" = $1
            "#,
            self.account_id as AccountId,
            terms.rate,
            terms.opened_on,
            terms.payout_on,
            terms.min_hold_days,
            terms.notice_days,
            terms.payout_account_id as Option<AccountId>,
            terms.category_id as Option<CategoryId>,
            terms.auto_record,
        )
        .execute(conn)
        .await?;
        Ok(updated.rows_affected() > 0)
    }
}

/// Set the pending notice of the open notice deposit `account_id`: a
/// withdrawal of `amount` (`None`: everything) on `payout_on`, or with no
/// `payout_on` none. Outputs whether there was such a deposit.
#[derive(Debug, Clone, Copy)]
pub struct SetNotice {
    pub account_id: AccountId,
    pub payout_on: Option<Date>,
    pub amount: Option<i64>,
}

impl Query for SetNotice {
    type Effect = Write<InvestmentEntity>;
}

impl Execute<PgSource> for SetNotice {
    type Output = bool;
    type Error = sqlx::Error;

    #[tracing::instrument(name = "SQL:SetNotice", skip_all, err)]
    async fn execute(self, conn: &mut PgConnection) -> Result<Self::Output, Self::Error> {
        let updated = sqlx::query!(
            r#"
            UPDATE "bookkeeping"."investment" SET "payout_on" = $2, "payout_amount" = $3
            WHERE "account_id" = $1 AND "kind" = 'notice_deposit' AND "closed_on" IS NULL
            "#,
            self.account_id as AccountId,
            self.payout_on,
            self.amount,
        )
        .execute(conn)
        .await?;
        Ok(updated.rows_affected() > 0)
    }
}

/// The open investment `account_id` whose payout is due on `payout_on`,
/// locked until the transaction ends; `None` when it has no payout on that
/// day, so a payout is recorded once.
#[derive(Debug, Clone, Copy)]
pub struct LockDuePayout {
    pub account_id: AccountId,
    pub payout_on: Date,
}

impl Query for LockDuePayout {
    type Effect = Write<InvestmentEntity>;
}

impl Execute<PgSource> for LockDuePayout {
    type Output = Option<InvestmentEntity>;
    type Error = sqlx::Error;

    #[tracing::instrument(name = "SQL:LockDuePayout", skip_all, err)]
    async fn execute(self, conn: &mut PgConnection) -> Result<Self::Output, Self::Error> {
        sqlx::query_as!(
            InvestmentEntity,
            r#"
            SELECT "account_id" AS "account_id: AccountId", "owner_id" AS "owner_id: MemberId",
                   "kind" AS "kind: InvestmentKind", "rate", "opened_on", "payout_on", "payout_amount",
                   "min_hold_days", "notice_days", "payout_account_id" AS "payout_account_id: AccountId",
                   "category_id" AS "category_id: CategoryId", "auto_record", "closed_on", "created_at"
            FROM "bookkeeping"."investment"
            WHERE "account_id" = $1 AND "payout_on" = $2 AND "closed_on" IS NULL
            FOR UPDATE
            "#,
            self.account_id as AccountId,
            self.payout_on,
        )
        .fetch_optional(conn)
        .await
    }
}

/// Close the investment `account_id`: everything was paid out on `on`.
#[derive(Debug, Clone, Copy)]
pub struct CloseInvestment {
    pub account_id: AccountId,
    pub on: Date,
}

impl Query for CloseInvestment {
    type Effect = Write<InvestmentEntity>;
}

impl Execute<PgSource> for CloseInvestment {
    type Output = ();
    type Error = sqlx::Error;

    #[tracing::instrument(name = "SQL:CloseInvestment", skip_all, err)]
    async fn execute(self, conn: &mut PgConnection) -> Result<Self::Output, Self::Error> {
        sqlx::query!(
            r#"UPDATE "bookkeeping"."investment" SET "closed_on" = $2 WHERE "account_id" = $1"#,
            self.account_id as AccountId,
            self.on,
        )
        .execute(conn)
        .await?;
        Ok(())
    }
}

/// The open investments recorded automatically whose payout is due on or
/// before `today` and that have a payout account; the longest due first,
/// at most `limit`.
#[derive(Debug, Clone, Copy)]
pub struct ListDueAutoPayouts {
    pub today: Date,
    pub limit: i64,
}

impl Query for ListDueAutoPayouts {
    type Effect = Read<InvestmentEntity>;
}

impl Execute<PgSource> for ListDueAutoPayouts {
    type Output = Vec<InvestmentEntity>;
    type Error = sqlx::Error;

    #[tracing::instrument(name = "SQL:ListDueAutoPayouts", skip_all, err)]
    async fn execute(self, conn: &mut PgConnection) -> Result<Self::Output, Self::Error> {
        sqlx::query_file_as!(
            InvestmentEntity,
            "sql/list_due_auto_payouts.sql",
            self.today,
            self.limit,
        )
        .fetch_all(conn)
        .await
    }
}
