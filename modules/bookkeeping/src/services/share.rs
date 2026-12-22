//! `ShareService`: links that show one account or one transaction to any
//! member holding `bookkeeping.base`.

use crate::entities::db::account::{AccountId, FindAccount, ListAccountBalances};
use crate::entities::db::share_link::{
    DeleteShareLink, FindShareLink, FindShareLinkByToken, InsertShareLink, ListShareLinksOfAccount,
    ListShareLinksOfTransaction, ShareLinkEntity,
};
use crate::entities::db::transaction::{
    FindTransaction, ListTransactions as ListTransactionRows, TransactionId,
};
use crate::error::Error;
use crate::services::account::{AccountService, AccountView};
use crate::services::transaction::{
    Access, Cursor, TransactionPage, TransactionService, TransactionView,
};
use crate::services::{BaseGuard, Reach, within};
use crate::utils::date::now_utc;
use kanau::processor::Processor;
use membership::entities::db::member::MemberId;
use time::PrimitiveDateTime;
use uuid::Uuid;
use wakuwaku::entity::sqlx::backend::PgSource;
use wakuwaku::entity::{Db, ReadWrite};

/// Creates, lists, revokes and opens share links.
#[derive(Clone)]
pub struct ShareService {
    db: Db<PgSource, ReadWrite>,
    accounts: AccountService,
    transactions: TransactionService,
}

/// What a link shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ShareTarget {
    Account(AccountId),
    Transaction(TransactionId),
}

/// What an open link shows.
#[derive(Debug, Clone)]
pub enum Shared {
    Account(AccountView),
    Transaction {
        view: TransactionView,
        account_name: String,
    },
}

impl ShareService {
    pub const fn new(
        db: Db<PgSource, ReadWrite>,
        accounts: AccountService,
        transactions: TransactionService,
    ) -> Self {
        Self {
            db,
            accounts,
            transactions,
        }
    }

    /// The owner of `target`; `NotFound` without it.
    async fn owner(&self, target: ShareTarget) -> Result<MemberId, Error> {
        let owner = match target {
            ShareTarget::Account(id) => self
                .db
                .process(FindAccount { id })
                .await?
                .map(|account| account.owner_id),
            ShareTarget::Transaction(id) => self
                .db
                .process(FindTransaction { id })
                .await?
                .map(|row| row.owner_id),
        };
        Ok(owner.ok_or(base::Error::NotFound)?)
    }

    /// `NotFound` unless `target` exists within `reach`.
    async fn reachable(&self, reach: &Reach, target: ShareTarget) -> Result<(), Error> {
        within(reach, self.owner(target).await?)
    }

    /// The link of `token`, unless it is unknown, revoked or expired
    /// (`NotFound`).
    async fn open(&self, token: String) -> Result<ShareLinkEntity, Error> {
        let link = self
            .db
            .process(FindShareLinkByToken { token })
            .await?
            .ok_or(base::Error::NotFound)?;
        if link
            .expires_at
            .is_some_and(|expires_at| expires_at <= now_utc())
        {
            return Err(base::Error::NotFound.into());
        }
        Ok(link)
    }
}

/// The target of a link row: exactly one of its columns is set.
fn target_of(link: &ShareLinkEntity) -> Result<ShareTarget, Error> {
    match (link.account_id, link.transaction_id) {
        (Some(account), None) => Ok(ShareTarget::Account(account)),
        (None, Some(transaction)) => Ok(ShareTarget::Transaction(transaction)),
        _ => Err(base::Error::NotFound.into()),
    }
}

/// Make a link to a target within reach (`NotFound` otherwise), expiring at
/// `expires_at` or never. `InvalidInput` for an expiry in the past.
pub struct CreateShareLink {
    pub reach: Reach,
    pub target: ShareTarget,
    /// UTC.
    pub expires_at: Option<PrimitiveDateTime>,
}

impl Processor<CreateShareLink> for ShareService {
    type Output = ShareLinkEntity;
    type Error = Error;

    #[tracing::instrument(name = "Service:CreateShareLink", skip_all, err, fields(identity = %input.reach.caller().subject()))]
    async fn process(&self, input: CreateShareLink) -> Result<ShareLinkEntity, Error> {
        self.reachable(&input.reach, input.target).await?;
        if input.expires_at.is_some_and(|at| at <= now_utc()) {
            return Err(base::Error::InvalidInput.into());
        }
        let (account_id, transaction_id) = match input.target {
            ShareTarget::Account(id) => (Some(id), None),
            ShareTarget::Transaction(id) => (None, Some(id)),
        };
        Ok(self
            .db
            .process(InsertShareLink {
                id: Uuid::now_v7(),
                token: Uuid::new_v4().simple().to_string(),
                account_id,
                transaction_id,
                created_by: input.reach.member(),
                expires_at: input.expires_at,
            })
            .await?)
    }
}

/// The links to a target within reach, newest first, expired ones included.
pub struct ListShareLinks {
    pub reach: Reach,
    pub target: ShareTarget,
}

impl Processor<ListShareLinks> for ShareService {
    type Output = Vec<ShareLinkEntity>;
    type Error = Error;

    #[tracing::instrument(name = "Service:ListShareLinks", skip_all, err, fields(identity = %input.reach.caller().subject()))]
    async fn process(&self, input: ListShareLinks) -> Result<Vec<ShareLinkEntity>, Error> {
        self.reachable(&input.reach, input.target).await?;
        Ok(match input.target {
            ShareTarget::Account(account) => {
                self.db.process(ListShareLinksOfAccount { account }).await?
            }
            ShareTarget::Transaction(transaction) => {
                self.db
                    .process(ListShareLinksOfTransaction { transaction })
                    .await?
            }
        })
    }
}

/// Revoke a link to a target within reach (`NotFound` otherwise).
pub struct RevokeShareLink {
    pub reach: Reach,
    pub id: Uuid,
}

impl Processor<RevokeShareLink> for ShareService {
    type Output = ();
    type Error = Error;

    #[tracing::instrument(name = "Service:RevokeShareLink", skip_all, err, fields(identity = %input.reach.caller().subject()))]
    async fn process(&self, input: RevokeShareLink) -> Result<(), Error> {
        let link = self
            .db
            .process(FindShareLink { id: input.id })
            .await?
            .ok_or(base::Error::NotFound)?;
        self.reachable(&input.reach, target_of(&link)?).await?;
        if self.db.process(DeleteShareLink { id: input.id }).await? {
            Ok(())
        } else {
            Err(base::Error::NotFound.into())
        }
    }
}

/// What the link of `token` shows. `NotFound` for an unknown, revoked or
/// expired link.
pub struct OpenShareLink {
    pub guard: BaseGuard,
    pub token: String,
}

impl Processor<OpenShareLink> for ShareService {
    type Output = Shared;
    type Error = Error;

    #[tracing::instrument(name = "Service:OpenShareLink", skip_all, err, fields(identity = %input.guard.subject().caller.subject()))]
    async fn process(&self, input: OpenShareLink) -> Result<Shared, Error> {
        let link = self.open(input.token).await?;
        match target_of(&link)? {
            ShareTarget::Account(id) => {
                let rows = self
                    .db
                    .process(ListAccountBalances {
                        id: Some(id),
                        owner: None,
                        include_archived: true,
                    })
                    .await?;
                let view = self
                    .accounts
                    .views(rows)
                    .await?
                    .pop()
                    .ok_or(base::Error::NotFound)?;
                Ok(Shared::Account(view))
            }
            ShareTarget::Transaction(id) => {
                let row = self
                    .db
                    .process(FindTransaction { id })
                    .await?
                    .ok_or(base::Error::NotFound)?;
                let account_name = self
                    .db
                    .process(FindAccount { id: row.account_id })
                    .await?
                    .map(|account| account.name)
                    .unwrap_or_default();
                let view = self
                    .transactions
                    .views(vec![row], |_| Access::Shared)
                    .await?
                    .pop()
                    .ok_or(base::Error::NotFound)?;
                Ok(Shared::Transaction { view, account_name })
            }
        }
    }
}

/// A page of the transactions of the account the link of `token` shares,
/// newest first. `NotFound` as for [`OpenShareLink`], or when the link
/// shares a transaction.
pub struct ListSharedTransactions {
    pub guard: BaseGuard,
    pub token: String,
    pub page: TransactionPage,
}

impl Processor<ListSharedTransactions> for ShareService {
    type Output = (Vec<TransactionView>, Option<Cursor>);
    type Error = Error;

    #[tracing::instrument(name = "Service:ListSharedTransactions", skip_all, err, fields(identity = %input.guard.subject().caller.subject()))]
    async fn process(
        &self,
        input: ListSharedTransactions,
    ) -> Result<(Vec<TransactionView>, Option<Cursor>), Error> {
        let link = self.open(input.token).await?;
        let ShareTarget::Account(account) = target_of(&link)? else {
            return Err(base::Error::NotFound.into());
        };
        let (rows, next) = self
            .transactions
            .page(
                ListTransactionRows {
                    viewer: None,
                    owner: None,
                    account: Some(account),
                    category: None,
                    kind: None,
                    from: None,
                    to: None,
                    public_only: false,
                    after: None,
                    limit: 0,
                },
                input.page,
            )
            .await?;
        let views = self.transactions.views(rows, |_| Access::Shared).await?;
        Ok((views, next))
    }
}
