//! `CurrencyService`: the currencies and their rates to the base currency.

use crate::entities::db::currency::{
    ClearBaseCurrency, CurrencyCode, CurrencyEntity, DeleteCurrency as DeleteCurrencyRow,
    FindCurrency, InsertCurrency, ListCurrencies as ListRows, LockCurrency, RebaseCurrencies,
    UpdateCurrencyRate,
};
use crate::error::{Error, foreign_key, name_taken};
use crate::services::{BaseGuard, ControlGuard, bail, committed, try_run};
use crate::utils::date::now_utc;
use base::entities::db::transact;
use kanau::processor::Processor;
use rust_decimal::Decimal;
use sqlx::Postgres;
use time::PrimitiveDateTime;
use wakuwaku::entity::sqlx::backend::PgSource;
use wakuwaku::entity::sqlx::transaction::{Either, Tx, TxEnd, TxFlow, TxState};
use wakuwaku::entity::{Db, ReadWrite, tx_effect};

/// Lists and changes the currencies.
#[derive(Clone)]
pub struct CurrencyService {
    db: Db<PgSource, ReadWrite>,
}

impl CurrencyService {
    pub const fn new(db: Db<PgSource, ReadWrite>) -> Self {
        Self { db }
    }
}

/// Every currency, the base first, then by code.
pub struct ListCurrencies {
    pub guard: BaseGuard,
}

impl Processor<ListCurrencies> for CurrencyService {
    type Output = Vec<CurrencyEntity>;
    type Error = Error;

    #[tracing::instrument(name = "Service:ListCurrencies", skip_all, err, fields(identity = %input.guard.subject().caller.subject()))]
    async fn process(&self, input: ListCurrencies) -> Result<Vec<CurrencyEntity>, Error> {
        Ok(self.db.process(ListRows).await?)
    }
}

/// Add a currency; the first one becomes the base at rate 1.
/// [`Error::NameTaken`] when the code is taken.
pub struct CreateCurrency {
    pub guard: ControlGuard,
    pub code: CurrencyCode,
    /// Decimal places of the minor unit, 0 to 4.
    pub exponent: u8,
    pub rate: Decimal,
}

impl Processor<CreateCurrency> for CurrencyService {
    type Output = CurrencyEntity;
    type Error = Error;

    #[tracing::instrument(name = "Service:CreateCurrency", skip_all, err, fields(identity = %input.guard.subject().caller.subject()))]
    async fn process(&self, input: CreateCurrency) -> Result<CurrencyEntity, Error> {
        if input.exponent > 4 {
            return Err(base::Error::InvalidInput.into());
        }
        self.db
            .process(InsertCurrency {
                code: input.code,
                exponent: i16::from(input.exponent),
                rate: input.rate,
            })
            .await
            .map_err(name_taken)
    }
}

/// Set a currency's rate. `NotFound` without it; `InvalidInput` for the
/// base, whose rate is 1.
pub struct SetCurrencyRate {
    pub guard: ControlGuard,
    pub code: CurrencyCode,
    pub rate: Decimal,
}

impl Processor<SetCurrencyRate> for CurrencyService {
    type Output = CurrencyEntity;
    type Error = Error;

    #[tracing::instrument(name = "Service:SetCurrencyRate", skip_all, err, fields(identity = %input.guard.subject().caller.subject()))]
    async fn process(&self, input: SetCurrencyRate) -> Result<CurrencyEntity, Error> {
        let current = self
            .db
            .process(FindCurrency {
                code: input.code.clone(),
            })
            .await?
            .ok_or(base::Error::NotFound)?;
        if current.is_base {
            return Err(base::Error::InvalidInput.into());
        }
        Ok(self
            .db
            .process(UpdateCurrencyRate {
                code: input.code,
                rate: input.rate,
                at: now_utc(),
            })
            .await?
            .ok_or(base::Error::NotFound)?)
    }
}

/// What a change of base stores.
struct Rebase {
    code: CurrencyCode,
    at: PrimitiveDateTime,
}

enum SetBaseFlow {
    Start(Rebase),
    End(TxEnd<SetBaseFlow>),
}

tx_effect! {
    enum SetBaseEffect { write CurrencyEntity }
}

impl From<TxEnd<SetBaseFlow>> for SetBaseFlow {
    fn from(end: TxEnd<SetBaseFlow>) -> Self {
        Self::End(end)
    }
}

impl TxFlow for SetBaseFlow {
    type Capability = SetBaseEffect;
    type Database = Postgres;
    type Commit = ();
    type Abort = base::Error;
    type Report = ();

    async fn step(mut tx: Tx<'_, Self>, state: Self) -> TxState<'_, Self> {
        let rebase = match state {
            Self::Start(rebase) => rebase,
            end @ Self::End(_) => return tx.end(end).await,
        };
        let locked = match try_run!(
            tx,
            LockCurrency {
                code: rebase.code.clone()
            }
        ) {
            None => bail!(tx, base::Error::NotFound),
            Some(locked) => locked,
        };
        if !locked.is_base {
            try_run!(tx, ClearBaseCurrency);
            try_run!(
                tx,
                RebaseCurrencies {
                    code: rebase.code,
                    rate: locked.rate,
                    at: rebase.at,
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

/// Make a currency the base: every rate is divided by its rate, so
/// converted totals keep their meaning. `NotFound` without it;
/// `InvalidInput` when a rate would leave the stored range. Outputs every
/// currency.
pub struct SetBaseCurrency {
    pub guard: ControlGuard,
    pub code: CurrencyCode,
}

/// A rate out of `numeric(24, 12)` once divided (overflow, or rounded to
/// zero) is the caller's choice of base, not a failure of the database.
fn rate_out_of_range(error: base::Error) -> Error {
    match &error {
        base::Error::Database(sqlx::Error::Database(db))
            if db.code().as_deref() == Some("22003") || db.is_check_violation() =>
        {
            base::Error::InvalidInput.into()
        }
        _ => error.into(),
    }
}

impl Processor<SetBaseCurrency> for CurrencyService {
    type Output = Vec<CurrencyEntity>;
    type Error = Error;

    #[tracing::instrument(name = "Service:SetBaseCurrency", skip_all, err, fields(identity = %input.guard.subject().caller.subject()))]
    async fn process(&self, input: SetBaseCurrency) -> Result<Vec<CurrencyEntity>, Error> {
        committed(
            transact(
                &self.db,
                SetBaseFlow::Start(Rebase {
                    code: input.code,
                    at: now_utc(),
                }),
            )
            .await,
        )
        .map_err(rate_out_of_range)?;
        Ok(self.db.process(ListRows).await?)
    }
}

/// Delete a currency. `NotFound` without it; [`Error::CurrencyInUse`] when
/// an account is held in it, or it is the base while others exist.
pub struct DeleteCurrency {
    pub guard: ControlGuard,
    pub code: CurrencyCode,
}

impl Processor<DeleteCurrency> for CurrencyService {
    type Output = ();
    type Error = Error;

    #[tracing::instrument(name = "Service:DeleteCurrency", skip_all, err, fields(identity = %input.guard.subject().caller.subject()))]
    async fn process(&self, input: DeleteCurrency) -> Result<(), Error> {
        let currencies = self.db.process(ListRows).await?;
        let Some(currency) = currencies.iter().find(|row| row.code == input.code) else {
            return Err(base::Error::NotFound.into());
        };
        if currency.is_base && currencies.len() > 1 {
            return Err(Error::CurrencyInUse);
        }
        let deleted = self
            .db
            .process(DeleteCurrencyRow { code: input.code })
            .await
            .map_err(|error| foreign_key(error, Error::CurrencyInUse))?;
        if deleted {
            Ok(())
        } else {
            Err(base::Error::NotFound.into())
        }
    }
}
