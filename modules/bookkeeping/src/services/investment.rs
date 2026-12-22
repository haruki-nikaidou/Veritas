//! `InvestmentService`: accounts that pay interest on what they hold. An
//! investment is an account of kind `investment`, which holds the
//! principal, plus its terms: a term deposit or a bond pays everything out
//! on its maturity; a notice deposit pays out what a notice asks for.
//!
//! Interest is simple interest, and only an estimate: recording a payout
//! takes what the institution paid.

mod flow;
mod terms;

pub use terms::TermsInput;

use crate::entities::db::account::{
    AccountBalance, AccountId, AccountKind, FindAccount, InsertAccount, ListAccountBalances,
};
use crate::entities::db::category::{CategoryKind, FindCategory};
use crate::entities::db::currency::CurrencyCode;
use crate::entities::db::institution::InstitutionId;
use crate::entities::db::investment::{
    InsertInvestment, InvestmentEntity, InvestmentKind, ListDueAutoPayouts,
    ListInvestments as ListRows, SetNotice, UpdateInvestmentTerms,
};
use crate::entities::db::transaction::{
    InsertTransaction, TransactionFields, TransactionId, TransactionKind,
};
use crate::error::{Error, name_or_reference};
use crate::services::{OwnerNames, Reach, within};
use crate::utils::date::{now_utc, today_utc};
use crate::utils::interest::withdrawal_day;
use crate::utils::text;
use anyhow::anyhow;
use flow::{Opening, Payout, open, pay_out};
use kanau::processor::Processor;
use membership::entities::db::member::MemberId;
use membership::services::query::MembershipQueryService;
use std::collections::HashMap;
use terms::{estimates, stored_terms};
use time::Date;
use wakuwaku::entity::sqlx::backend::PgSource;
use wakuwaku::entity::{Db, ReadWrite};

/// The due payouts one [`RecordDue`] reads.
const DUE_BATCH: i64 = 100;

/// Lists, opens and pays out investments.
#[derive(Clone)]
pub struct InvestmentService {
    db: Db<PgSource, ReadWrite>,
    directory: MembershipQueryService,
}

/// An investment as the caller sees it: its terms and its account.
#[derive(Debug, Clone)]
pub struct InvestmentView {
    pub terms: InvestmentEntity,
    pub account: AccountBalance,
    pub owner_name: String,
    /// What the balance has earned until today (until the maturity of a
    /// term deposit or a bond past it); 0 once closed. An estimate.
    pub accrued_interest: i64,
    /// What the payout on `terms.payout_on` pays; `None` without that date
    /// or once closed. An estimate.
    pub payout_interest: Option<i64>,
}

impl InvestmentService {
    pub const fn new(db: Db<PgSource, ReadWrite>, directory: MembershipQueryService) -> Self {
        Self { db, directory }
    }

    /// The account `id` with its balance, within `reach`; `NotFound`
    /// otherwise.
    async fn account(&self, reach: &Reach, id: AccountId) -> Result<AccountBalance, Error> {
        let account = self
            .db
            .process(ListAccountBalances {
                id: Some(id),
                owner: None,
                include_archived: true,
            })
            .await?
            .into_iter()
            .next()
            .ok_or(base::Error::NotFound)?;
        within(reach, account.owner_id)?;
        Ok(account)
    }

    /// The terms of account `id`, if it has any.
    async fn terms(&self, id: AccountId) -> Result<Option<InvestmentEntity>, Error> {
        Ok(self
            .db
            .process(ListRows {
                account: Some(id),
                owner: None,
                include_closed: true,
            })
            .await?
            .into_iter()
            .next())
    }

    /// The investment of account `id` within `reach`; `NotFound` for an
    /// account out of reach or without terms.
    async fn investment(
        &self,
        reach: &Reach,
        id: AccountId,
    ) -> Result<(InvestmentEntity, AccountBalance), Error> {
        let account = self.account(reach, id).await?;
        let terms = self.terms(id).await?.ok_or(base::Error::NotFound)?;
        Ok((terms, account))
    }

    async fn view_of(
        names: &mut OwnerNames<'_>,
        terms: InvestmentEntity,
        account: AccountBalance,
        today: Date,
    ) -> Result<InvestmentView, Error> {
        let (accrued_interest, payout_interest) = estimates(&terms, account.balance, today)
            .ok_or_else(|| base::Error::BusinessPanic(anyhow!("interest out of range")))?;
        Ok(InvestmentView {
            owner_name: names.name(account.owner_id).await?,
            terms,
            account,
            accrued_interest,
            payout_interest,
        })
    }

    /// The view of the investment of account `id` within `reach`.
    async fn view(&self, reach: &Reach, id: AccountId) -> Result<InvestmentView, Error> {
        let (terms, account) = self.investment(reach, id).await?;
        let mut names = OwnerNames::new(&self.directory);
        Self::view_of(&mut names, terms, account, today_utc()).await
    }

    /// `InvalidInput` unless the payout account of `input` is another
    /// account (than `account`, when it exists) of `owner` in `currency`,
    /// and its category an income one.
    async fn check_references(
        &self,
        owner: MemberId,
        currency: &CurrencyCode,
        account: Option<AccountId>,
        input: &TermsInput,
    ) -> Result<(), Error> {
        let invalid = || Error::from(base::Error::InvalidInput);
        if let Some(id) = input.payout_account {
            let target = self
                .db
                .process(FindAccount { id })
                .await?
                .ok_or_else(invalid)?;
            if target.owner_id != owner || &target.currency != currency || account == Some(id) {
                return Err(invalid());
            }
        }
        if let Some(id) = input.category {
            let category = self
                .db
                .process(FindCategory { id })
                .await?
                .ok_or_else(invalid)?;
            if category.kind != CategoryKind::Income {
                return Err(invalid());
            }
        }
        Ok(())
    }
}

/// Investments within reach: the caller's, or everyone's; closed ones only
/// with `include_closed`. Open ones with a payout date first, by that
/// date; then the other open ones; then closed ones; each by institution,
/// then name.
pub struct ListInvestments {
    pub reach: Reach,
    pub include_closed: bool,
}

impl Processor<ListInvestments> for InvestmentService {
    type Output = Vec<InvestmentView>;
    type Error = Error;

    #[tracing::instrument(name = "Service:ListInvestments", skip_all, err, fields(identity = %input.reach.caller().subject()))]
    async fn process(&self, input: ListInvestments) -> Result<Vec<InvestmentView>, Error> {
        let owner = input.reach.viewer();
        let rows = self
            .db
            .process(ListRows {
                account: None,
                owner,
                include_closed: input.include_closed,
            })
            .await?;
        if rows.is_empty() {
            return Ok(Vec::new());
        }
        // In the listing's order: by owner, institution, then name.
        let accounts = self
            .db
            .process(ListAccountBalances {
                id: None,
                owner,
                include_archived: true,
            })
            .await?;
        let mut terms: HashMap<AccountId, InvestmentEntity> =
            rows.into_iter().map(|row| (row.account_id, row)).collect();
        let today = today_utc();
        let mut names = OwnerNames::new(&self.directory);
        let mut views = Vec::with_capacity(terms.len());
        for account in accounts {
            if let Some(terms) = terms.remove(&account.id) {
                views.push(Self::view_of(&mut names, terms, account, today).await?);
            }
        }
        // Stable: the accounts' order breaks ties.
        views.sort_by_key(|view| {
            let open_payout = view
                .terms
                .payout_on
                .filter(|_| view.terms.closed_on.is_none());
            (
                view.terms.closed_on.is_some(),
                open_payout.is_none(),
                open_payout,
            )
        });
        Ok(views)
    }
}

/// The investment of an account within reach (`NotFound` otherwise);
/// `None` for an account without terms.
pub struct GetInvestment {
    pub reach: Reach,
    pub account: AccountId,
}

impl Processor<GetInvestment> for InvestmentService {
    type Output = Option<InvestmentView>;
    type Error = Error;

    #[tracing::instrument(name = "Service:GetInvestment", skip_all, err, fields(identity = %input.reach.caller().subject()))]
    async fn process(&self, input: GetInvestment) -> Result<Option<InvestmentView>, Error> {
        let account = self.account(&input.reach, input.account).await?;
        let Some(terms) = self.terms(input.account).await? else {
            return Ok(None);
        };
        let mut names = OwnerNames::new(&self.directory);
        Ok(Some(
            Self::view_of(&mut names, terms, account, today_utc()).await?,
        ))
    }
}

/// Open an investment: an account of kind `investment` named `name`, the
/// principal in it, and its terms, together or not at all. With
/// `funding_account` (within reach, `NotFound` otherwise) the principal is
/// a transfer from it on the opening day and its owner owns the
/// investment; without, it is the opening balance and the caller owns it.
/// [`Error::NameTaken`] when the owner has an account of the name at the
/// institution. `InvalidInput`: a principal that is not positive; a
/// funding or payout account of another owner or currency; an institution
/// of another owner; an unknown currency; a category that is not an
/// income one; a rate out of 0 to 100; a term deposit or a bond without a
/// maturity after the opening day, or with notice days; a notice deposit
/// with a maturity, `auto_record` or days over 3660; `auto_record` without
/// a payout account; a caller who is not a member.
pub struct CreateInvestment {
    pub reach: Reach,
    pub name: String,
    pub institution: Option<InstitutionId>,
    pub kind: InvestmentKind,
    pub currency: CurrencyCode,
    pub principal: i64,
    pub funding_account: Option<AccountId>,
    pub terms: TermsInput,
    pub note: String,
}

impl Processor<CreateInvestment> for InvestmentService {
    type Output = InvestmentView;
    type Error = Error;

    #[tracing::instrument(name = "Service:CreateInvestment", skip_all, err, fields(identity = %input.reach.caller().subject()))]
    async fn process(&self, input: CreateInvestment) -> Result<InvestmentView, Error> {
        let reach = input.reach;
        let name = text::bounded(&input.name, 1, 64)?;
        let note = text::bounded(&input.note, 0, 2000)?;
        if input.principal <= 0 {
            return Err(base::Error::InvalidInput.into());
        }
        let terms = stored_terms(input.kind, &input.terms, None)?;
        let owner_id = match input.funding_account {
            Some(id) => {
                let funding = self
                    .db
                    .process(FindAccount { id })
                    .await?
                    .ok_or(base::Error::NotFound)?;
                within(&reach, funding.owner_id)?;
                if funding.currency != input.currency {
                    return Err(base::Error::InvalidInput.into());
                }
                funding.owner_id
            }
            None => reach.member().ok_or(base::Error::InvalidInput)?,
        };
        self.check_references(owner_id, &input.currency, None, &input.terms)
            .await?;
        let id = AccountId::generate();
        let funding = input.funding_account.map(|funding| InsertTransaction {
            id: TransactionId::generate(),
            owner_id,
            fields: TransactionFields {
                account_id: funding,
                kind: TransactionKind::Transfer,
                amount: input.principal,
                transfer_account_id: Some(id),
                transfer_amount: Some(input.principal),
                category_id: None,
                occurred_on: terms.opened_on,
                payee: String::new(),
                note: String::new(),
                public: false,
            },
            created_by: reach.member(),
        });
        let opening = Opening {
            account: InsertAccount {
                id,
                owner_id,
                name,
                kind: AccountKind::Investment,
                currency: input.currency,
                opening_balance: if funding.is_some() {
                    0
                } else {
                    input.principal
                },
                note,
                institution_id: input.institution,
            },
            funding,
            terms: InsertInvestment {
                account_id: id,
                owner_id,
                kind: input.kind,
                terms,
            },
        };
        open(&self.db, opening).await.map_err(name_or_reference)?;
        self.view(&reach, id).await
    }
}

/// Replace the terms of an investment within reach (`NotFound` otherwise);
/// its kind stays, and so does a notice deposit's pending notice.
/// `InvalidInput` as for [`CreateInvestment`].
pub struct UpdateInvestment {
    pub reach: Reach,
    pub account: AccountId,
    pub terms: TermsInput,
}

impl Processor<UpdateInvestment> for InvestmentService {
    type Output = InvestmentView;
    type Error = Error;

    #[tracing::instrument(name = "Service:UpdateInvestment", skip_all, err, fields(identity = %input.reach.caller().subject()))]
    async fn process(&self, input: UpdateInvestment) -> Result<InvestmentView, Error> {
        let (stored, account) = self.investment(&input.reach, input.account).await?;
        let pending = stored.payout_on.filter(|_| stored.kind.on_notice());
        let terms = stored_terms(stored.kind, &input.terms, pending)?;
        self.check_references(
            account.owner_id,
            &account.currency,
            Some(account.id),
            &input.terms,
        )
        .await?;
        let updated = self
            .db
            .process(UpdateInvestmentTerms {
                account_id: input.account,
                terms,
            })
            .await
            .map_err(name_or_reference)?;
        if !updated {
            return Err(base::Error::NotFound.into());
        }
        self.view(&input.reach, input.account).await
    }
}

/// Give notice on a notice deposit within reach (`NotFound` otherwise): a
/// withdrawal of `amount` of its principal, or of everything, replacing a
/// pending one. It pays out `notice_days` after `notice_on`, and not
/// before the holding period ends. `InvalidInput`: another kind; a closed
/// investment; an amount that is not positive or not less than the
/// balance.
pub struct GiveNotice {
    pub reach: Reach,
    pub account: AccountId,
    pub notice_on: Date,
    pub amount: Option<i64>,
}

impl Processor<GiveNotice> for InvestmentService {
    type Output = InvestmentView;
    type Error = Error;

    #[tracing::instrument(name = "Service:GiveNotice", skip_all, err, fields(identity = %input.reach.caller().subject()))]
    async fn process(&self, input: GiveNotice) -> Result<InvestmentView, Error> {
        let (terms, account) = self.investment(&input.reach, input.account).await?;
        if input
            .amount
            .is_some_and(|amount| amount <= 0 || amount >= account.balance)
        {
            return Err(base::Error::InvalidInput.into());
        }
        let payout_on = withdrawal_day(
            input.notice_on,
            terms.notice_days,
            terms.opened_on,
            terms.min_hold_days,
        )
        .ok_or(base::Error::InvalidInput)?;
        let noticed = self
            .db
            .process(SetNotice {
                account_id: input.account,
                payout_on: Some(payout_on),
                amount: input.amount,
            })
            .await?;
        if !noticed {
            return Err(base::Error::InvalidInput.into());
        }
        self.view(&input.reach, input.account).await
    }
}

/// Withdraw the pending notice, if any, of a notice deposit within reach
/// (`NotFound` otherwise). `InvalidInput`: another kind, or closed.
pub struct CancelNotice {
    pub reach: Reach,
    pub account: AccountId,
}

impl Processor<CancelNotice> for InvestmentService {
    type Output = InvestmentView;
    type Error = Error;

    #[tracing::instrument(name = "Service:CancelNotice", skip_all, err, fields(identity = %input.reach.caller().subject()))]
    async fn process(&self, input: CancelNotice) -> Result<InvestmentView, Error> {
        self.investment(&input.reach, input.account).await?;
        let cancelled = self
            .db
            .process(SetNotice {
                account_id: input.account,
                payout_on: None,
                amount: None,
            })
            .await?;
        if !cancelled {
            return Err(base::Error::InvalidInput.into());
        }
        self.view(&input.reach, input.account).await
    }
}

/// Record the payout of an investment within reach (`NotFound` otherwise)
/// due on `payout_on`, with transactions dated `occurred_on`: `interest`
/// (or else the estimate) as an income of its account, then a transfer of
/// the principal paid out and the interest to `payout_account`, or else
/// the investment's. A payout of everything closes the investment and
/// archives its account; a partial one leaves the rest with no notice
/// pending. [`Error::PayoutNotDue`] when `payout_on` is not its payout
/// date; `InvalidInput`: a negative interest; no payout account, or one of
/// another owner or currency.
pub struct RecordPayout {
    pub reach: Reach,
    pub account: AccountId,
    pub payout_on: Date,
    pub interest: Option<i64>,
    pub occurred_on: Date,
    pub payout_account: Option<AccountId>,
}

impl Processor<RecordPayout> for InvestmentService {
    type Output = InvestmentView;
    type Error = Error;

    #[tracing::instrument(name = "Service:RecordPayout", skip_all, err, fields(identity = %input.reach.caller().subject()))]
    async fn process(&self, input: RecordPayout) -> Result<InvestmentView, Error> {
        self.investment(&input.reach, input.account).await?;
        let payout = Payout {
            account: input.account,
            payout_on: input.payout_on,
            interest: input.interest,
            occurred_on: input.occurred_on,
            payout_account: input.payout_account,
            created_by: input.reach.member(),
            at: now_utc(),
        };
        pay_out(&self.db, payout).await?;
        self.view(&input.reach, input.account).await
    }
}

/// Record the payout of every investment recorded automatically that is
/// due on or before `today`, dated its payout date, with the estimated
/// interest; outputs how many were recorded. A payout another replica
/// recorded first is left alone, and one that cannot be recorded is left
/// for a member. Unguarded: for
/// [`RecordDuePayouts`](crate::hooks::investment::RecordDuePayouts) only.
pub struct RecordDue {
    pub today: Date,
}

impl Processor<RecordDue> for InvestmentService {
    type Output = u32;
    type Error = Error;

    #[tracing::instrument(name = "Service:RecordDue", skip_all, err)]
    async fn process(&self, input: RecordDue) -> Result<u32, Error> {
        let due = self
            .db
            .process(ListDueAutoPayouts {
                today: input.today,
                limit: DUE_BATCH,
            })
            .await?;
        let mut recorded = 0u32;
        for terms in due {
            let Some(payout_on) = terms.payout_on else {
                continue;
            };
            let payout = Payout {
                account: terms.account_id,
                payout_on,
                interest: None,
                occurred_on: payout_on,
                payout_account: None,
                created_by: None,
                at: now_utc(),
            };
            let paid = pay_out(&self.db, payout).await;
            match paid {
                Ok(()) => recorded = recorded.saturating_add(1),
                Err(Error::PayoutNotDue) => {}
                Err(Error::Internal(
                    error @ (base::Error::InvalidInput | base::Error::NotFound),
                )) => {
                    tracing::warn!(
                        account = %terms.account_id.0,
                        %error,
                        "a due payout cannot be recorded automatically"
                    );
                }
                Err(error) => return Err(error),
            }
        }
        Ok(recorded)
    }
}
