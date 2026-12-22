//! `TransactionService`: expenses, incomes and transfers.

use crate::entities::db::account::{AccountEntity, AccountId, FindAccount};
use crate::entities::db::category::CategoryId;
use crate::entities::db::transaction::{
    DeleteTransaction as DeleteRow, FindTransaction, InsertTransaction,
    ListTransactions as ListRows, TransactionFields, TransactionId, TransactionKind,
    TransactionRow, UpdateTransaction as UpdateRow,
};
use crate::error::{Error, foreign_key};
use crate::services::{OwnerNames, Reach, within};
use crate::utils::text;
use kanau::processor::Processor;
use membership::entities::db::member::MemberId;
use membership::services::query::MembershipQueryService;
use time::Date;
use wakuwaku::entity::sqlx::backend::PgSource;
use wakuwaku::entity::{Db, ReadWrite};

/// The default page size.
const DEFAULT_PAGE: u32 = 50;
/// The largest page size.
const MAX_PAGE: u32 = 200;

/// Lists and changes transactions.
#[derive(Clone)]
pub struct TransactionService {
    db: Db<PgSource, ReadWrite>,
    directory: MembershipQueryService,
}

/// How much of a transaction the caller sees.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Access {
    /// Within reach: all of it, and the caller may change it.
    Reach,
    /// Someone else's public transaction: not its account, transfer or
    /// recurring payment.
    Public,
    /// Through a share link: its account, but not its transfer or recurring
    /// payment, and read only.
    Shared,
}

/// A transaction as the caller sees it. The transports leave out what
/// `access` hides.
#[derive(Debug, Clone)]
pub struct TransactionView {
    pub row: TransactionRow,
    pub owner_name: String,
    pub access: Access,
}

/// Where a page starts: after the row of this day and ID.
pub type Cursor = (Date, TransactionId);

/// Which transactions a listing shows; `None` (or `false`) matches all.
#[derive(Debug, Clone, Copy, Default)]
pub struct TransactionFilter {
    pub owner: Option<MemberId>,
    /// As the source or the transfer target.
    pub account: Option<AccountId>,
    /// The category, or any of its children.
    pub category: Option<CategoryId>,
    pub kind: Option<TransactionKind>,
    /// Inclusive.
    pub from: Option<Date>,
    /// Inclusive.
    pub to: Option<Date>,
    pub public_only: bool,
}

/// A page request: `size` 0 means 50, at most 200.
#[derive(Debug, Clone, Copy, Default)]
pub struct TransactionPage {
    pub size: u32,
    pub after: Option<Cursor>,
}

/// What a transaction is to hold, as the caller gives it.
#[derive(Debug, Clone)]
pub struct NewTransaction {
    pub account: AccountId,
    pub kind: TransactionKind,
    pub amount: i64,
    pub transfer_account: Option<AccountId>,
    /// Transfers between currencies only; otherwise the amount arrives.
    pub transfer_amount: Option<i64>,
    pub category: Option<CategoryId>,
    pub occurred_on: Date,
    pub payee: String,
    pub note: String,
    pub public: bool,
}

impl TransactionService {
    pub const fn new(db: Db<PgSource, ReadWrite>, directory: MembershipQueryService) -> Self {
        Self { db, directory }
    }

    /// The views of `rows`, with their owners' names and what `access` says
    /// the caller sees of each.
    pub(crate) async fn views(
        &self,
        rows: Vec<TransactionRow>,
        access: impl Fn(&TransactionRow) -> Access,
    ) -> Result<Vec<TransactionView>, Error> {
        let mut names = OwnerNames::new(&self.directory);
        let mut views = Vec::with_capacity(rows.len());
        for row in rows {
            views.push(TransactionView {
                owner_name: names.name(row.owner_id).await?,
                access: access(&row),
                row,
            });
        }
        Ok(views)
    }

    /// One page of `query` (whose `after` and `limit` this sets), and where
    /// the next one starts.
    pub(crate) async fn page(
        &self,
        query: ListRows,
        page: TransactionPage,
    ) -> Result<(Vec<TransactionRow>, Option<Cursor>), Error> {
        let size = match page.size {
            0 => DEFAULT_PAGE,
            size => size.min(MAX_PAGE),
        };
        let mut rows = self
            .db
            .process(ListRows {
                after: page.after,
                // One more tells whether a next page exists.
                limit: i64::from(size).saturating_add(1),
                ..query
            })
            .await?;
        let size = usize::try_from(size).unwrap_or(usize::MAX);
        let next = if rows.len() > size {
            rows.truncate(size);
            rows.last().map(|row| (row.occurred_on, row.id))
        } else {
            None
        };
        Ok((rows, next))
    }

    /// The view of transaction `id`: within reach, or public; `NotFound`
    /// otherwise.
    async fn view(&self, reach: &Reach, id: TransactionId) -> Result<TransactionView, Error> {
        let row = self
            .db
            .process(FindTransaction { id })
            .await?
            .ok_or(base::Error::NotFound)?;
        let access = if reach.covers(row.owner_id) {
            Access::Reach
        } else if row.public {
            Access::Public
        } else {
            return Err(base::Error::NotFound.into());
        };
        self.views(vec![row], |_| access)
            .await?
            .pop()
            .ok_or_else(|| base::Error::NotFound.into())
    }

    /// The account `id`; `NotFound` when missing or out of `reach`.
    async fn account(&self, reach: &Reach, id: AccountId) -> Result<AccountEntity, Error> {
        let account = self
            .db
            .process(FindAccount { id })
            .await?
            .ok_or(base::Error::NotFound)?;
        within(reach, account.owner_id)?;
        Ok(account)
    }

    /// `input` checked, as stored, and its owner. The account must be within
    /// reach (`NotFound`), and of `owner` when given (`InvalidInput`).
    async fn fields(
        &self,
        reach: &Reach,
        input: NewTransaction,
        owner: Option<MemberId>,
    ) -> Result<(MemberId, TransactionFields), Error> {
        let invalid = || Error::from(base::Error::InvalidInput);
        let account = self.account(reach, input.account).await?;
        if owner.is_some_and(|owner| owner != account.owner_id) || input.amount <= 0 {
            return Err(invalid());
        }
        let (transfer_account_id, transfer_amount) = match input.kind {
            TransactionKind::Transfer => {
                let target_id = input.transfer_account.ok_or_else(invalid)?;
                let target = self
                    .db
                    .process(FindAccount { id: target_id })
                    .await?
                    .ok_or_else(invalid)?;
                if target.owner_id != account.owner_id
                    || target.id == account.id
                    || input.category.is_some()
                    || input.public
                {
                    return Err(invalid());
                }
                let arrives = if target.currency == account.currency {
                    input.amount
                } else {
                    input.transfer_amount.ok_or_else(invalid)?
                };
                if arrives <= 0 {
                    return Err(invalid());
                }
                (Some(target_id), Some(arrives))
            }
            TransactionKind::Expense | TransactionKind::Income => {
                if input.transfer_account.is_some() || input.transfer_amount.is_some() {
                    return Err(invalid());
                }
                (None, None)
            }
        };
        Ok((
            account.owner_id,
            TransactionFields {
                account_id: account.id,
                kind: input.kind,
                amount: input.amount,
                transfer_account_id,
                transfer_amount,
                category_id: input.category,
                occurred_on: input.occurred_on,
                payee: text::bounded(&input.payee, 0, 128)?,
                note: text::bounded(&input.note, 0, 2000)?,
                public: input.public,
            },
        ))
    }
}

/// A page of transactions, newest first (day, then ID): within reach, and
/// everyone's public ones. `NotFound` for a filter account out of reach.
pub struct ListTransactions {
    pub reach: Reach,
    pub filter: TransactionFilter,
    pub page: TransactionPage,
}

impl Processor<ListTransactions> for TransactionService {
    type Output = (Vec<TransactionView>, Option<Cursor>);
    type Error = Error;

    #[tracing::instrument(name = "Service:ListTransactions", skip_all, err, fields(identity = %input.reach.caller().subject()))]
    async fn process(
        &self,
        input: ListTransactions,
    ) -> Result<(Vec<TransactionView>, Option<Cursor>), Error> {
        let reach = input.reach;
        let filter = input.filter;
        if let Some(account) = filter.account {
            self.account(&reach, account).await?;
        }
        let (rows, next) = self
            .page(
                ListRows {
                    viewer: reach.viewer(),
                    owner: filter.owner,
                    account: filter.account,
                    category: filter.category,
                    kind: filter.kind,
                    from: filter.from,
                    to: filter.to,
                    public_only: filter.public_only,
                    after: None,
                    limit: 0,
                },
                input.page,
            )
            .await?;
        let views = self
            .views(rows, |row| {
                if reach.covers(row.owner_id) {
                    Access::Reach
                } else {
                    Access::Public
                }
            })
            .await?;
        Ok((views, next))
    }
}

/// One transaction within reach, or a public one; `NotFound` otherwise.
pub struct GetTransaction {
    pub reach: Reach,
    pub id: TransactionId,
}

impl Processor<GetTransaction> for TransactionService {
    type Output = TransactionView;
    type Error = Error;

    #[tracing::instrument(name = "Service:GetTransaction", skip_all, err, fields(identity = %input.reach.caller().subject()))]
    async fn process(&self, input: GetTransaction) -> Result<TransactionView, Error> {
        self.view(&input.reach, input.id).await
    }
}

/// Record a transaction in an account within reach (`NotFound` otherwise).
/// `InvalidInput`: a category missing or of another kind, a public or
/// categorized transfer, accounts of two owners, or a transfer between
/// currencies without its arriving amount.
pub struct CreateTransaction {
    pub reach: Reach,
    pub input: NewTransaction,
}

impl Processor<CreateTransaction> for TransactionService {
    type Output = TransactionView;
    type Error = Error;

    #[tracing::instrument(name = "Service:CreateTransaction", skip_all, err, fields(identity = %input.reach.caller().subject()))]
    async fn process(&self, input: CreateTransaction) -> Result<TransactionView, Error> {
        let reach = input.reach;
        let (owner_id, fields) = self.fields(&reach, input.input, None).await?;
        let id = TransactionId::generate();
        self.db
            .process(InsertTransaction {
                id,
                owner_id,
                fields,
                created_by: reach.member(),
            })
            .await
            .map_err(|error| foreign_key(error, base::Error::InvalidInput.into()))?;
        self.view(&reach, id).await
    }
}

/// Replace every field of a transaction within reach; its new account has
/// the same owner. Errors as for [`CreateTransaction`].
pub struct UpdateTransaction {
    pub reach: Reach,
    pub id: TransactionId,
    pub input: NewTransaction,
}

impl Processor<UpdateTransaction> for TransactionService {
    type Output = TransactionView;
    type Error = Error;

    #[tracing::instrument(name = "Service:UpdateTransaction", skip_all, err, fields(identity = %input.reach.caller().subject()))]
    async fn process(&self, input: UpdateTransaction) -> Result<TransactionView, Error> {
        let reach = input.reach;
        let row = self
            .db
            .process(FindTransaction { id: input.id })
            .await?
            .ok_or(base::Error::NotFound)?;
        within(&reach, row.owner_id)?;
        let (owner_id, fields) = self.fields(&reach, input.input, Some(row.owner_id)).await?;
        let updated = self
            .db
            .process(UpdateRow {
                id: input.id,
                owner_id,
                fields,
            })
            .await
            .map_err(|error| foreign_key(error, base::Error::InvalidInput.into()))?;
        if !updated {
            return Err(base::Error::NotFound.into());
        }
        self.view(&reach, input.id).await
    }
}

/// Delete a transaction within reach, with its share links.
pub struct DeleteTransaction {
    pub reach: Reach,
    pub id: TransactionId,
}

impl Processor<DeleteTransaction> for TransactionService {
    type Output = ();
    type Error = Error;

    #[tracing::instrument(name = "Service:DeleteTransaction", skip_all, err, fields(identity = %input.reach.caller().subject()))]
    async fn process(&self, input: DeleteTransaction) -> Result<(), Error> {
        let row = self
            .db
            .process(FindTransaction { id: input.id })
            .await?
            .ok_or(base::Error::NotFound)?;
        within(&input.reach, row.owner_id)?;
        if self.db.process(DeleteRow { id: input.id }).await? {
            Ok(())
        } else {
            Err(base::Error::NotFound.into())
        }
    }
}
