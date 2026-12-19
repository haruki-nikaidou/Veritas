//! The transactions of [`InvestmentService`](super::InvestmentService):
//! opening an investment, and recording a payout.

use super::terms::payout_principal;
use crate::entities::db::account::{
    AccountEntity, AccountId, ArchiveAccount, FindAccount, InsertAccount, ListAccountBalances,
};
use crate::entities::db::currency::CurrencyEntity;
use crate::entities::db::institution::InstitutionEntity;
use crate::entities::db::investment::{
    CloseInvestment, InsertInvestment, InvestmentEntity, LockDuePayout, SetNotice,
};
use crate::entities::db::transaction::{
    InsertTransaction, TransactionEntity, TransactionFields, TransactionId, TransactionKind,
};
use crate::error::Error;
use crate::services::{bail, committed, try_run};
use crate::utils::interest::simple_interest;
use kanau::processor::Processor;
use membership::entities::db::member::MemberId;
use sqlx::Postgres;
use time::{Date, PrimitiveDateTime};
use wakuwaku::entity::sqlx::backend::PgSource;
use wakuwaku::entity::sqlx::transaction::{Either, Transaction, Tx, TxEnd, TxFlow, TxState};
use wakuwaku::entity::{Db, ReadWrite, tx_effect};

/// Store `opening`: all of it, or nothing.
pub(super) async fn open(db: &Db<PgSource, ReadWrite>, opening: Opening) -> Result<(), Error> {
    committed(
        db.process(Transaction(OpenFlow::Start(Box::new(opening))))
            .await,
    )
}

/// Record `payout`: all of it, or nothing.
pub(super) async fn pay_out(db: &Db<PgSource, ReadWrite>, payout: Payout) -> Result<(), Error> {
    committed(db.process(Transaction(PayoutFlow::Start(payout))).await)
}

/// What opening an investment stores.
pub(super) struct Opening {
    pub(super) account: InsertAccount,
    /// The transfer of the principal into the account, if it is not its
    /// opening balance.
    pub(super) funding: Option<InsertTransaction>,
    pub(super) terms: InsertInvestment,
}

enum OpenFlow {
    Start(Box<Opening>),
    End(TxEnd<OpenFlow>),
}

tx_effect! {
    enum OpenEffect { write AccountEntity, write TransactionEntity, write InvestmentEntity }
}

impl From<TxEnd<OpenFlow>> for OpenFlow {
    fn from(end: TxEnd<OpenFlow>) -> Self {
        Self::End(end)
    }
}

impl TxFlow for OpenFlow {
    type Capability = OpenEffect;
    type Database = Postgres;
    type Commit = ();
    type Abort = Error;
    type Report = ();

    async fn step(mut tx: Tx<'_, Self>, state: Self) -> TxState<'_, Self> {
        let opening = match state {
            Self::Start(opening) => *opening,
            end @ Self::End(_) => return tx.end(end).await,
        };
        try_run!(tx, opening.account);
        if let Some(funding) = opening.funding {
            try_run!(tx, funding);
        }
        try_run!(tx, opening.terms);
        tx.end(Self::End(TxEnd::Commit {
            output: (),
            report: (),
        }))
        .await
    }

    fn finished(self) -> Either<Self, TxEnd<Self>> {
        match self {
            Self::End(end) => Either::Right(end),
            state => Either::Left(state),
        }
    }
}

/// One payout to record.
pub(super) struct Payout {
    pub(super) account: AccountId,
    /// The payout date being recorded.
    pub(super) payout_on: Date,
    /// `None`: the estimate.
    pub(super) interest: Option<i64>,
    pub(super) occurred_on: Date,
    /// `None`: the investment's.
    pub(super) payout_account: Option<AccountId>,
    /// `None`: recorded automatically.
    pub(super) created_by: Option<MemberId>,
    /// UTC. When the account is archived, if the payout closes it.
    pub(super) at: PrimitiveDateTime,
}

enum PayoutFlow {
    Start(Payout),
    End(TxEnd<PayoutFlow>),
}

tx_effect! {
    enum PayoutEffect {
        write InvestmentEntity,
        write AccountEntity,
        write TransactionEntity,
        read InstitutionEntity,
        read CurrencyEntity,
    }
}

impl From<TxEnd<PayoutFlow>> for PayoutFlow {
    fn from(end: TxEnd<PayoutFlow>) -> Self {
        Self::End(end)
    }
}

impl TxFlow for PayoutFlow {
    type Capability = PayoutEffect;
    type Database = Postgres;
    type Commit = ();
    type Abort = Error;
    type Report = ();

    async fn step(mut tx: Tx<'_, Self>, state: Self) -> TxState<'_, Self> {
        let payout = match state {
            Self::Start(payout) => payout,
            end @ Self::End(_) => return tx.end(end).await,
        };
        // The lock makes two recordings of one payout take turns: the
        // second finds no payout on that day.
        let Some(terms) = try_run!(
            tx,
            LockDuePayout {
                account_id: payout.account,
                payout_on: payout.payout_on,
            }
        ) else {
            bail!(tx, Error::PayoutNotDue)
        };
        let Some(account) = try_run!(
            tx,
            ListAccountBalances {
                id: Some(payout.account),
                owner: None,
                include_archived: true,
            }
        )
        .into_iter()
        .next() else {
            bail!(tx, base::Error::NotFound)
        };
        let Some(target_id) = payout.payout_account.or(terms.payout_account_id) else {
            bail!(tx, base::Error::InvalidInput)
        };
        let target = match try_run!(tx, FindAccount { id: target_id }) {
            Some(target)
                if target.owner_id == account.owner_id
                    && target.currency == account.currency
                    && target.id != account.id =>
            {
                target
            }
            _ => bail!(tx, base::Error::InvalidInput),
        };
        let (principal, everything) = payout_principal(&terms, account.balance);
        let interest = payout
            .interest
            .or_else(|| simple_interest(principal, terms.rate, terms.opened_on, payout.payout_on));
        let Some((interest, total)) = interest
            .filter(|interest| *interest >= 0)
            .and_then(|interest| Some((interest, principal.checked_add(interest)?)))
        else {
            bail!(tx, base::Error::InvalidInput)
        };
        if interest > 0 {
            try_run!(
                tx,
                InsertTransaction {
                    id: TransactionId::generate(),
                    owner_id: account.owner_id,
                    fields: TransactionFields {
                        account_id: account.id,
                        kind: TransactionKind::Income,
                        amount: interest,
                        transfer_account_id: None,
                        transfer_amount: None,
                        category_id: terms.category_id,
                        occurred_on: payout.occurred_on,
                        // Who paid it.
                        payee: account.institution_name.clone().unwrap_or_default(),
                        note: String::new(),
                        public: false,
                    },
                    created_by: payout.created_by,
                }
            );
        }
        if total > 0 {
            try_run!(
                tx,
                InsertTransaction {
                    id: TransactionId::generate(),
                    owner_id: account.owner_id,
                    fields: TransactionFields {
                        account_id: account.id,
                        kind: TransactionKind::Transfer,
                        amount: total,
                        transfer_account_id: Some(target.id),
                        transfer_amount: Some(total),
                        category_id: None,
                        occurred_on: payout.occurred_on,
                        payee: String::new(),
                        note: String::new(),
                        public: false,
                    },
                    created_by: payout.created_by,
                }
            );
        }
        if everything {
            try_run!(
                tx,
                CloseInvestment {
                    account_id: account.id,
                    on: payout.occurred_on,
                }
            );
            try_run!(
                tx,
                ArchiveAccount {
                    id: account.id,
                    at: payout.at,
                }
            );
        } else {
            try_run!(
                tx,
                SetNotice {
                    account_id: account.id,
                    payout_on: None,
                    amount: None,
                }
            );
        }
        tx.end(Self::End(TxEnd::Commit {
            output: (),
            report: (),
        }))
        .await
    }

    fn finished(self) -> Either<Self, TxEnd<Self>> {
        match self {
            Self::End(end) => Either::Right(end),
            state => Either::Left(state),
        }
    }
}
