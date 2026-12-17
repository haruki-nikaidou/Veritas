//! Why an AI agent operation failed.

use wakuwaku::iggy::error::HandleError;

/// The error of every service of this module.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    /// The member's monthly budget is spent.
    #[error("the monthly AI budget is used up")]
    BudgetExhausted,
    /// No usable model: none is named and there is no default, or it is
    /// gone or disabled.
    #[error("no AI model is configured")]
    NoModel,
    /// The provider of the model can't be connected to, in rig's words.
    #[error("the AI provider refused the connection: {0}")]
    Provider(String),
    /// Another row has the name.
    #[error("the name is taken")]
    NameTaken,
    #[error(transparent)]
    Internal(#[from] base::Error),
}

impl From<sqlx::Error> for Error {
    fn from(error: sqlx::Error) -> Self {
        Self::Internal(error.into())
    }
}

impl From<redis::RedisError> for Error {
    fn from(error: redis::RedisError) -> Self {
        Self::Internal(error.into())
    }
}

impl From<Error> for tonic::Status {
    fn from(error: Error) -> Self {
        match error {
            Error::BudgetExhausted => tonic::Status::resource_exhausted("AI budget exhausted"),
            Error::NoModel => tonic::Status::failed_precondition("no AI model is configured"),
            Error::Provider(_) => tonic::Status::unavailable("AI provider unavailable"),
            Error::NameTaken => tonic::Status::already_exists("name taken"),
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
