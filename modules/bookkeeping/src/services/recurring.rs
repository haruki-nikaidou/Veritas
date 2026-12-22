//! `RecurringService`: bills and subscriptions that come due on a schedule,
//! and recording their occurrences.

use crate::entities::db::account::{AccountId, FindAccount};
use crate::entities::db::category::{CategoryId, CategoryKind, FindCategory};
use crate::entities::db::recurring_payment::{
    AdvanceRecurringPayment, DeleteRecurringPayment as DeleteRow, FindRecurringPayment,
    InsertRecurringPayment, IntervalUnit, ListDueAutoPayments, ListRecurringPayments as ListRows,
    RecordOccurrence, RecurringKind, RecurringPaymentFields, RecurringPaymentId,
    RecurringPaymentRow, UpdateRecurringPayment as UpdateRow,
};
use crate::entities::db::transaction::TransactionId;
use crate::error::{Error, foreign_key};
use crate::services::transaction::{GetTransaction, TransactionService, TransactionView};
use crate::services::{OwnerNames, Reach, within};
use crate::utils::schedule::Schedule;
use crate::utils::text;
use kanau::processor::Processor;
use membership::entities::db::member::MemberId;
use membership::services::query::MembershipQueryService;
use time::Date;
use wakuwaku::entity::sqlx::backend::PgSource;
use wakuwaku::entity::{Db, ReadWrite};

/// The due payments one pass of [`RecordDue`] reads.
const DUE_BATCH: i64 = 100;
/// The most passes of one [`RecordDue`]: each catches up one occurrence of
/// every payment behind.
const MAX_PASSES: u32 = 50;

/// Lists, changes and records recurring payments.
#[derive(Clone)]
pub struct RecurringService {
    db: Db<PgSource, ReadWrite>,
    directory: MembershipQueryService,
    transactions: TransactionService,
}

/// A recurring payment as the caller sees it.
#[derive(Debug, Clone)]
pub struct RecurringView {
    pub row: RecurringPaymentRow,
    pub owner_name: String,
    /// Within reach: its account and transfer target show, and the caller
    /// may change it. Otherwise someone else's public payment.
    pub account_visible: bool,
}

/// What a recurring payment is to hold, as the caller gives it.
#[derive(Debug, Clone)]
pub struct PaymentInput {
    pub account: AccountId,
    pub kind: RecurringKind,
    pub name: String,
    pub platform: Option<String>,
    /// `None`: it varies.
    pub amount: Option<i64>,
    pub transfer_account: Option<AccountId>,
    pub category: Option<CategoryId>,
    pub public: bool,
    pub auto_record: bool,
    pub interval_unit: IntervalUnit,
    pub interval_count: u16,
    /// Required on create; `None` on update: ended.
    pub next_due_on: Option<Date>,
    pub end_on: Option<Date>,
    pub note: String,
}

/// The schedule of a stored payment.
fn schedule(
    unit: IntervalUnit,
    count: i16,
    start_on: Date,
    end_on: Option<Date>,
) -> Result<Schedule, Error> {
    Ok(Schedule {
        unit,
        count: u16::try_from(count).map_err(|_| base::Error::InvalidInput)?,
        start_on,
        end_on,
    })
}

impl RecurringService {
    pub const fn new(
        db: Db<PgSource, ReadWrite>,
        directory: MembershipQueryService,
        transactions: TransactionService,
    ) -> Self {
        Self {
            db,
            directory,
            transactions,
        }
    }

    async fn views(
        &self,
        reach: &Reach,
        rows: Vec<RecurringPaymentRow>,
    ) -> Result<Vec<RecurringView>, Error> {
        let mut names = OwnerNames::new(&self.directory);
        let mut views = Vec::with_capacity(rows.len());
        for row in rows {
            views.push(RecurringView {
                owner_name: names.name(row.owner_id).await?,
                account_visible: reach.covers(row.owner_id),
                row,
            });
        }
        Ok(views)
    }

    /// Payment `id` within reach; `NotFound` otherwise.
    async fn payment(
        &self,
        reach: &Reach,
        id: RecurringPaymentId,
    ) -> Result<RecurringPaymentRow, Error> {
        let row = self
            .db
            .process(FindRecurringPayment { id })
            .await?
            .ok_or(base::Error::NotFound)?;
        within(reach, row.owner_id)?;
        Ok(row)
    }

    async fn view(&self, reach: &Reach, id: RecurringPaymentId) -> Result<RecurringView, Error> {
        let row = self.payment(reach, id).await?;
        self.views(reach, vec![row])
            .await?
            .pop()
            .ok_or_else(|| base::Error::NotFound.into())
    }

    /// `input` checked, and its owner; the schedule's anchor and next due
    /// date are the caller's to set. The account must be within reach
    /// (`NotFound`), and of `owner` when given (`InvalidInput`).
    async fn checked(
        &self,
        reach: &Reach,
        input: &PaymentInput,
        owner: Option<MemberId>,
    ) -> Result<(MemberId, CheckedPayment), Error> {
        let invalid = || Error::from(base::Error::InvalidInput);
        let account = self
            .db
            .process(FindAccount { id: input.account })
            .await?
            .ok_or(base::Error::NotFound)?;
        within(reach, account.owner_id)?;
        if owner.is_some_and(|owner| owner != account.owner_id) {
            return Err(invalid());
        }
        let platform = match (&input.platform, input.kind) {
            (None, _) => None,
            (Some(platform), RecurringKind::Subscription) => Some(text::platform(platform)?),
            (Some(_), RecurringKind::Bill) => return Err(invalid()),
        };
        if input.amount.is_some_and(|amount| amount <= 0)
            || (input.auto_record && input.amount.is_none())
            || !(1..=366).contains(&input.interval_count)
        {
            return Err(invalid());
        }
        if let Some(target_id) = input.transfer_account {
            let target = self
                .db
                .process(FindAccount { id: target_id })
                .await?
                .ok_or_else(invalid)?;
            if target.owner_id != account.owner_id
                || target.id == account.id
                || target.currency != account.currency
                || input.category.is_some()
                || input.public
            {
                return Err(invalid());
            }
        }
        if let Some(category) = input.category {
            let category = self
                .db
                .process(FindCategory { id: category })
                .await?
                .ok_or_else(invalid)?;
            if category.kind != CategoryKind::Expense {
                return Err(invalid());
            }
        }
        if let (Some(next), Some(end)) = (input.next_due_on, input.end_on)
            && end < next
        {
            return Err(invalid());
        }
        Ok((
            account.owner_id,
            CheckedPayment {
                name: text::bounded(&input.name, 1, 64)?,
                platform,
                note: text::bounded(&input.note, 0, 2000)?,
                interval_count: i16::try_from(input.interval_count).map_err(|_| invalid())?,
            },
        ))
    }
}

/// The parts of a [`PaymentInput`] that checking rewrites.
struct CheckedPayment {
    name: String,
    platform: Option<String>,
    note: String,
    interval_count: i16,
}

/// The fields to store.
fn fields(
    input: PaymentInput,
    checked: CheckedPayment,
    start_on: Date,
    next_due_on: Option<Date>,
) -> RecurringPaymentFields {
    RecurringPaymentFields {
        account_id: input.account,
        kind: input.kind,
        name: checked.name,
        platform: checked.platform,
        amount: input.amount,
        transfer_account_id: input.transfer_account,
        category_id: input.category,
        public: input.public,
        auto_record: input.auto_record,
        interval_unit: input.interval_unit,
        interval_count: checked.interval_count,
        start_on,
        end_on: input.end_on,
        next_due_on,
        note: checked.note,
    }
}

/// The caller's recurring payments, or with everyone's books in reach
/// everyone's: next due first, ended last, then by name.
pub struct ListRecurringPayments {
    pub reach: Reach,
}

impl Processor<ListRecurringPayments> for RecurringService {
    type Output = Vec<RecurringView>;
    type Error = Error;

    #[tracing::instrument(name = "Service:ListRecurringPayments", skip_all, err, fields(identity = %input.reach.caller().subject()))]
    async fn process(&self, input: ListRecurringPayments) -> Result<Vec<RecurringView>, Error> {
        let rows = self
            .db
            .process(ListRows {
                viewer: input.reach.viewer(),
                include_public: false,
                due_until: None,
            })
            .await?;
        self.views(&input.reach, rows).await
    }
}

/// The payments due on or before `until`, overdue included: within reach,
/// and everyone's public ones; by due date, then name.
pub struct ListUpcoming {
    pub reach: Reach,
    pub until: Date,
}

impl Processor<ListUpcoming> for RecurringService {
    type Output = Vec<RecurringView>;
    type Error = Error;

    #[tracing::instrument(name = "Service:ListUpcoming", skip_all, err, fields(identity = %input.reach.caller().subject()))]
    async fn process(&self, input: ListUpcoming) -> Result<Vec<RecurringView>, Error> {
        let rows = self
            .db
            .process(ListRows {
                viewer: input.reach.viewer(),
                include_public: true,
                due_until: Some(input.until),
            })
            .await?;
        self.views(&input.reach, rows).await
    }
}

/// Add a recurring payment, first due on `next_due_on`, from an account
/// within reach (`NotFound` otherwise). `InvalidInput`: no `next_due_on`;
/// `auto_record` without an amount; a transfer target of another owner or
/// currency, or with a category or public; a category that is not an
/// expense one; a platform on a bill.
pub struct CreateRecurringPayment {
    pub reach: Reach,
    pub input: PaymentInput,
}

impl Processor<CreateRecurringPayment> for RecurringService {
    type Output = RecurringView;
    type Error = Error;

    #[tracing::instrument(name = "Service:CreateRecurringPayment", skip_all, err, fields(identity = %input.reach.caller().subject()))]
    async fn process(&self, input: CreateRecurringPayment) -> Result<RecurringView, Error> {
        let reach = input.reach;
        let start_on = input.input.next_due_on.ok_or(base::Error::InvalidInput)?;
        let (owner_id, checked) = self.checked(&reach, &input.input, None).await?;
        let id = RecurringPaymentId::generate();
        self.db
            .process(InsertRecurringPayment {
                id,
                owner_id,
                fields: fields(input.input, checked, start_on, Some(start_on)),
            })
            .await
            .map_err(|error| foreign_key(error, base::Error::InvalidInput.into()))?;
        self.view(&reach, id).await
    }
}

/// Replace every field of a recurring payment within reach. The schedule
/// keeps its anchor when the next due date, unit and count are unchanged
/// (it ends if that date is now past `end_on`); a new next due date becomes
/// the anchor; none ends the payment. Errors as for
/// [`CreateRecurringPayment`].
pub struct UpdateRecurringPayment {
    pub reach: Reach,
    pub id: RecurringPaymentId,
    pub input: PaymentInput,
}

impl Processor<UpdateRecurringPayment> for RecurringService {
    type Output = RecurringView;
    type Error = Error;

    #[tracing::instrument(name = "Service:UpdateRecurringPayment", skip_all, err, fields(identity = %input.reach.caller().subject()))]
    async fn process(&self, input: UpdateRecurringPayment) -> Result<RecurringView, Error> {
        let reach = input.reach;
        let row = self.payment(&reach, input.id).await?;
        let (owner_id, checked) = self
            .checked(&reach, &input.input, Some(row.owner_id))
            .await?;
        let unchanged = input.input.next_due_on == row.next_due_on
            && input.input.interval_unit == row.interval_unit
            && checked.interval_count == row.interval_count;
        let (start_on, next_due_on) = match input.input.next_due_on {
            _ if unchanged => (
                row.start_on,
                row.next_due_on
                    .filter(|next| input.input.end_on.is_none_or(|end| *next <= end)),
            ),
            Some(next) => (next, Some(next)),
            None => (row.start_on, None),
        };
        if input.input.end_on.is_some_and(|end| end < start_on) {
            return Err(base::Error::InvalidInput.into());
        }
        let updated = self
            .db
            .process(UpdateRow {
                id: input.id,
                owner_id,
                fields: fields(input.input, checked, start_on, next_due_on),
            })
            .await
            .map_err(|error| foreign_key(error, base::Error::InvalidInput.into()))?;
        if !updated {
            return Err(base::Error::NotFound.into());
        }
        self.view(&reach, input.id).await
    }
}

/// Delete a recurring payment within reach; its transactions stay.
pub struct DeleteRecurringPayment {
    pub reach: Reach,
    pub id: RecurringPaymentId,
}

impl Processor<DeleteRecurringPayment> for RecurringService {
    type Output = ();
    type Error = Error;

    #[tracing::instrument(name = "Service:DeleteRecurringPayment", skip_all, err, fields(identity = %input.reach.caller().subject()))]
    async fn process(&self, input: DeleteRecurringPayment) -> Result<(), Error> {
        self.payment(&input.reach, input.id).await?;
        if self.db.process(DeleteRow { id: input.id }).await? {
            Ok(())
        } else {
            Err(base::Error::NotFound.into())
        }
    }
}

/// Record the occurrence of a payment within reach due on `due_on` as a
/// transaction dated `occurred_on`, of `amount` or else the payment's, and
/// move it to its next due date. [`Error::NotDue`] when `due_on` is not its
/// next due date; `InvalidInput` without an amount.
pub struct RecordPayment {
    pub reach: Reach,
    pub id: RecurringPaymentId,
    pub due_on: Date,
    pub amount: Option<i64>,
    pub occurred_on: Date,
}

impl Processor<RecordPayment> for RecurringService {
    type Output = TransactionView;
    type Error = Error;

    #[tracing::instrument(name = "Service:RecordPayment", skip_all, err, fields(identity = %input.reach.caller().subject()))]
    async fn process(&self, input: RecordPayment) -> Result<TransactionView, Error> {
        let row = self.payment(&input.reach, input.id).await?;
        if row.next_due_on != Some(input.due_on) {
            return Err(Error::NotDue);
        }
        let amount = input
            .amount
            .or(row.amount)
            .filter(|amount| *amount > 0)
            .ok_or(base::Error::InvalidInput)?;
        let next = schedule(
            row.interval_unit,
            row.interval_count,
            row.start_on,
            row.end_on,
        )?
        .next_after(input.due_on);
        let recorded = self
            .db
            .process(RecordOccurrence {
                id: input.id,
                expected_due: input.due_on,
                next_due: next,
                transaction_id: TransactionId::generate(),
                amount,
                occurred_on: input.occurred_on,
                created_by: input.reach.member(),
            })
            .await?
            .ok_or(Error::NotDue)?;
        self.transactions
            .process(GetTransaction {
                reach: input.reach,
                id: recorded,
            })
            .await
    }
}

/// Move a payment within reach past its occurrence due on `due_on` without
/// a transaction. [`Error::NotDue`] as for [`RecordPayment`].
pub struct SkipPayment {
    pub reach: Reach,
    pub id: RecurringPaymentId,
    pub due_on: Date,
}

impl Processor<SkipPayment> for RecurringService {
    type Output = RecurringView;
    type Error = Error;

    #[tracing::instrument(name = "Service:SkipPayment", skip_all, err, fields(identity = %input.reach.caller().subject()))]
    async fn process(&self, input: SkipPayment) -> Result<RecurringView, Error> {
        let row = self.payment(&input.reach, input.id).await?;
        if row.next_due_on != Some(input.due_on) {
            return Err(Error::NotDue);
        }
        let next = schedule(
            row.interval_unit,
            row.interval_count,
            row.start_on,
            row.end_on,
        )?
        .next_after(input.due_on);
        let advanced = self
            .db
            .process(AdvanceRecurringPayment {
                id: input.id,
                expected_due: input.due_on,
                next_due: next,
            })
            .await?;
        if !advanced {
            return Err(Error::NotDue);
        }
        self.view(&input.reach, input.id).await
    }
}

/// Record every occurrence due on or before `today` of the payments
/// recorded automatically, each dated its due date; outputs how many were
/// recorded. Catches up one occurrence per payment per pass, so a payment
/// behind after downtime gets all of them; an occurrence another replica
/// recorded first is left alone. Unguarded: for
/// [`RecordDuePayments`](crate::hooks::recurring::RecordDuePayments) only.
pub struct RecordDue {
    pub today: Date,
}

impl Processor<RecordDue> for RecurringService {
    type Output = u32;
    type Error = Error;

    #[tracing::instrument(name = "Service:RecordDue", skip_all, err)]
    async fn process(&self, input: RecordDue) -> Result<u32, Error> {
        let mut recorded = 0u32;
        for _ in 0..MAX_PASSES {
            let due = self
                .db
                .process(ListDueAutoPayments {
                    today: input.today,
                    limit: DUE_BATCH,
                })
                .await?;
            let mut this_pass = 0u32;
            for row in due {
                let (Some(due_on), Some(amount)) = (row.next_due_on, row.amount) else {
                    continue;
                };
                let next = schedule(
                    row.interval_unit,
                    row.interval_count,
                    row.start_on,
                    row.end_on,
                )?
                .next_after(due_on);
                let done = self
                    .db
                    .process(RecordOccurrence {
                        id: row.id,
                        expected_due: due_on,
                        next_due: next,
                        transaction_id: TransactionId::generate(),
                        amount,
                        occurred_on: due_on,
                        created_by: None,
                    })
                    .await?;
                if done.is_some() {
                    this_pass = this_pass.saturating_add(1);
                }
            }
            if this_pass == 0 {
                break;
            }
            recorded = recorded.saturating_add(this_pass);
        }
        Ok(recorded)
    }
}
