//! Why a bookkeeping operation failed.

use wakuwaku::iggy::error::HandleError;

/// The error of every service of this module. The web app matches on the
/// status details of the refusals.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    /// Another row has the name (or code), whatever its case.
    #[error("the name is taken")]
    NameTaken,
    /// An account is held in the currency, or it is the base while others
    /// exist.
    #[error("the currency is in use")]
    CurrencyInUse,
    /// The category has subcategories: delete them first.
    #[error("the category has subcategories")]
    CategoryHasChildren,
    /// The account has transactions: archive it instead.
    #[error("the account has transactions")]
    AccountInUse,
    /// The date is not the recurring payment's next due date: recorded or
    /// skipped already.
    #[error("the payment is not due on that date")]
    NotDue,
    /// The date is not the investment's payout date: recorded already, or
    /// its notice changed.
    #[error("the investment has no payout due on that date")]
    PayoutNotDue,
    #[error(transparent)]
    Internal(#[from] base::Error),
}

impl From<sqlx::Error> for Error {
    fn from(error: sqlx::Error) -> Self {
        Self::Internal(error.into())
    }
}

impl From<Error> for tonic::Status {
    fn from(error: Error) -> Self {
        match error {
            Error::NameTaken => tonic::Status::already_exists("name taken"),
            Error::CurrencyInUse => tonic::Status::failed_precondition("currency in use"),
            Error::CategoryHasChildren => {
                tonic::Status::failed_precondition("category has subcategories")
            }
            Error::AccountInUse => tonic::Status::failed_precondition("account has transactions"),
            Error::NotDue => tonic::Status::failed_precondition("payment not due"),
            Error::PayoutNotDue => tonic::Status::failed_precondition("payout not due"),
            Error::Internal(error) => error.into(),
        }
    }
}

/// [`Internal`](Error::Internal) chooses its retry class as `base` does;
/// the rest can never succeed on retry.
impl From<Error> for HandleError {
    fn from(error: Error) -> Self {
        match error {
            Error::Internal(error) => error.into(),
            other => HandleError::unrecoverable(other),
        }
    }
}

/// A unique violation is [`Error::NameTaken`]; any other failure stays a
/// database failure.
pub(crate) fn name_taken(error: sqlx::Error) -> Error {
    match &error {
        sqlx::Error::Database(db) if db.is_unique_violation() => Error::NameTaken,
        _ => error.into(),
    }
}

/// What storing a row a member describes failed with: a unique violation
/// is [`Error::NameTaken`], a foreign-key violation (a row of another
/// owner, or one that is missing) `InvalidInput`; any other failure stays
/// what it is.
pub(crate) fn name_or_reference(error: impl Into<Error>) -> Error {
    let error = error.into();
    match &error {
        Error::Internal(base::Error::Database(sqlx::Error::Database(db))) => {
            if db.is_unique_violation() {
                Error::NameTaken
            } else if db.is_foreign_key_violation() {
                base::Error::InvalidInput.into()
            } else {
                error
            }
        }
        _ => error,
    }
}

/// A foreign-key violation is `failure`; any other failure stays a
/// database failure.
pub(crate) fn foreign_key(error: sqlx::Error, failure: Error) -> Error {
    match &error {
        sqlx::Error::Database(db) if db.is_foreign_key_violation() => failure,
        _ => error.into(),
    }
}
