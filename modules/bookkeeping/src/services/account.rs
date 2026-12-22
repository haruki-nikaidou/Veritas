//! `AccountService`: members' accounts and their balances.

use crate::entities::db::account::{
    AccountBalance, AccountId, AccountKind, DeleteUnusedAccount, FindAccount, InsertAccount,
    ListAccountBalances, UpdateAccount as UpdateAccountRow,
};
use crate::entities::db::currency::{CurrencyCode, ListCurrencies};
use crate::entities::db::institution::InstitutionId;
use crate::error::{Error, name_or_reference};
use crate::services::{OwnerNames, Reach, owner_of, within};
use crate::utils::date::now_utc;
use crate::utils::money::to_base;
use crate::utils::text;
use anyhow::anyhow;
use kanau::processor::Processor;
use membership::services::query::MembershipQueryService;
use wakuwaku::entity::sqlx::backend::PgSource;
use wakuwaku::entity::{Db, ReadWrite};

/// Lists and changes accounts.
#[derive(Clone)]
pub struct AccountService {
    db: Db<PgSource, ReadWrite>,
    directory: MembershipQueryService,
}

/// An account as the caller sees it.
#[derive(Debug, Clone)]
pub struct AccountView {
    pub row: AccountBalance,
    pub owner_name: String,
    /// `balance` in the base currency's minor unit, at today's rate.
    pub base_balance: i64,
}

/// A stored exponent, 0 to 4 by the table's check.
pub(crate) fn exponent(stored: i16) -> Result<u8, Error> {
    u8::try_from(stored)
        .map_err(|_| base::Error::BusinessPanic(anyhow!("currency exponent out of range")).into())
}

impl AccountService {
    pub const fn new(db: Db<PgSource, ReadWrite>, directory: MembershipQueryService) -> Self {
        Self { db, directory }
    }

    /// The views of `rows`, with their owners' names and base balances.
    pub(crate) async fn views(&self, rows: Vec<AccountBalance>) -> Result<Vec<AccountView>, Error> {
        if rows.is_empty() {
            return Ok(Vec::new());
        }
        // An account is held in some currency, so the base exists.
        let currencies = self.db.process(ListCurrencies).await?;
        let base = currencies
            .iter()
            .find(|currency| currency.is_base)
            .ok_or_else(|| base::Error::BusinessPanic(anyhow!("no base currency")))?;
        let base_exponent = exponent(base.exponent)?;
        let mut names = OwnerNames::new(&self.directory);
        let mut views = Vec::with_capacity(rows.len());
        for row in rows {
            let base_balance = to_base(
                row.balance,
                exponent(row.exponent)?,
                row.rate,
                base_exponent,
            )
            .ok_or_else(|| base::Error::BusinessPanic(anyhow!("balance out of range")))?;
            views.push(AccountView {
                owner_name: names.name(row.owner_id).await?,
                base_balance,
                row,
            });
        }
        Ok(views)
    }

    /// The view of account `id` within `reach`; `NotFound` otherwise.
    async fn view(&self, reach: &Reach, id: AccountId) -> Result<AccountView, Error> {
        let rows = self
            .db
            .process(ListAccountBalances {
                id: Some(id),
                owner: None,
                include_archived: true,
            })
            .await?;
        let row = rows.into_iter().next().ok_or(base::Error::NotFound)?;
        within(reach, row.owner_id)?;
        self.views(vec![row])
            .await?
            .pop()
            .ok_or_else(|| base::Error::NotFound.into())
    }
}

/// Accounts within reach: the caller's, or everyone's; by owner, then name.
pub struct ListAccounts {
    pub reach: Reach,
    pub include_archived: bool,
}

impl Processor<ListAccounts> for AccountService {
    type Output = Vec<AccountView>;
    type Error = Error;

    #[tracing::instrument(name = "Service:ListAccounts", skip_all, err, fields(identity = %input.reach.caller().subject()))]
    async fn process(&self, input: ListAccounts) -> Result<Vec<AccountView>, Error> {
        let rows = self
            .db
            .process(ListAccountBalances {
                id: None,
                owner: input.reach.viewer(),
                include_archived: input.include_archived,
            })
            .await?;
        self.views(rows).await
    }
}

/// One account within reach; `NotFound` otherwise.
pub struct GetAccount {
    pub reach: Reach,
    pub id: AccountId,
}

impl Processor<GetAccount> for AccountService {
    type Output = AccountView;
    type Error = Error;

    #[tracing::instrument(name = "Service:GetAccount", skip_all, err, fields(identity = %input.reach.caller().subject()))]
    async fn process(&self, input: GetAccount) -> Result<AccountView, Error> {
        self.view(&input.reach, input.id).await
    }
}

/// Open an account for the caller, or with `owner` (a username) for that
/// member, which needs everyone's books within reach (`PermissionsDenied`
/// otherwise; `NotFound` when no active member has the name).
/// [`Error::NameTaken`] when the owner has an account of the name at the
/// institution; `InvalidInput` for an unknown currency, an institution of
/// another owner, or a caller who is not a member.
pub struct CreateAccount {
    pub reach: Reach,
    pub owner: Option<String>,
    pub name: String,
    pub kind: AccountKind,
    pub currency: CurrencyCode,
    pub opening_balance: i64,
    pub note: String,
    pub institution: Option<InstitutionId>,
}

impl Processor<CreateAccount> for AccountService {
    type Output = AccountView;
    type Error = Error;

    #[tracing::instrument(name = "Service:CreateAccount", skip_all, err, fields(identity = %input.reach.caller().subject()))]
    async fn process(&self, input: CreateAccount) -> Result<AccountView, Error> {
        let name = text::bounded(&input.name, 1, 64)?;
        let note = text::bounded(&input.note, 0, 2000)?;
        let owner_id = owner_of(&input.reach, &self.directory, input.owner).await?;
        let id = AccountId::generate();
        self.db
            .process(InsertAccount {
                id,
                owner_id,
                name,
                kind: input.kind,
                currency: input.currency,
                opening_balance: input.opening_balance,
                note,
                institution_id: input.institution,
            })
            .await
            .map_err(name_or_reference)?;
        self.view(&input.reach, id).await
    }
}

/// Change an account within reach. Archiving keeps the time it was first
/// archived. `NotFound` out of reach; [`Error::NameTaken`] and
/// `InvalidInput` as for [`CreateAccount`].
pub struct UpdateAccount {
    pub reach: Reach,
    pub id: AccountId,
    pub name: String,
    pub kind: AccountKind,
    pub opening_balance: i64,
    pub note: String,
    pub archived: bool,
    pub institution: Option<InstitutionId>,
}

impl Processor<UpdateAccount> for AccountService {
    type Output = AccountView;
    type Error = Error;

    #[tracing::instrument(name = "Service:UpdateAccount", skip_all, err, fields(identity = %input.reach.caller().subject()))]
    async fn process(&self, input: UpdateAccount) -> Result<AccountView, Error> {
        let name = text::bounded(&input.name, 1, 64)?;
        let note = text::bounded(&input.note, 0, 2000)?;
        let account = self
            .db
            .process(FindAccount { id: input.id })
            .await?
            .ok_or(base::Error::NotFound)?;
        within(&input.reach, account.owner_id)?;
        let archived_at = if input.archived {
            Some(account.archived_at.unwrap_or_else(now_utc))
        } else {
            None
        };
        let updated = self
            .db
            .process(UpdateAccountRow {
                id: input.id,
                name,
                kind: input.kind,
                opening_balance: input.opening_balance,
                note,
                archived_at,
                institution_id: input.institution,
            })
            .await
            .map_err(name_or_reference)?;
        if !updated {
            return Err(base::Error::NotFound.into());
        }
        self.view(&input.reach, input.id).await
    }
}

/// Delete an account within reach, with its recurring payments, investment
/// terms and share links. `NotFound` out of reach; [`Error::AccountInUse`]
/// while a transaction names it.
pub struct DeleteAccount {
    pub reach: Reach,
    pub id: AccountId,
}

impl Processor<DeleteAccount> for AccountService {
    type Output = ();
    type Error = Error;

    #[tracing::instrument(name = "Service:DeleteAccount", skip_all, err, fields(identity = %input.reach.caller().subject()))]
    async fn process(&self, input: DeleteAccount) -> Result<(), Error> {
        let account = self
            .db
            .process(FindAccount { id: input.id })
            .await?
            .ok_or(base::Error::NotFound)?;
        within(&input.reach, account.owner_id)?;
        if self
            .db
            .process(DeleteUnusedAccount { id: input.id })
            .await?
        {
            Ok(())
        } else {
            Err(Error::AccountInUse)
        }
    }
}
