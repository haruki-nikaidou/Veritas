//! Why a task operation failed.

use crate::model::value::Invalid;
use wakuwaku::iggy::error::HandleError;

/// The error of every service of this module.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    /// A queued or running task already writes into the output directory.
    #[error("another task writes into that directory")]
    OutputBusy,
    /// The output directory holds files.
    #[error("the output directory must be empty")]
    OutputNotEmpty,
    /// The runner's claim is no longer the task's.
    #[error("lease lost")]
    LeaseLost,
    /// The job cannot be run as it is.
    #[error("invalid job: {0}")]
    Job(#[from] Invalid),
    #[error(transparent)]
    Storage(#[from] service_storage::error::Error),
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
            Error::OutputBusy | Error::OutputNotEmpty => {
                tonic::Status::failed_precondition(error.to_string())
            }
            Error::LeaseLost => tonic::Status::aborted("lease lost"),
            Error::Job(_) => tonic::Status::invalid_argument(error.to_string()),
            Error::Storage(error) => error.into(),
            Error::Internal(error) => error.into(),
        }
    }
}

/// The hooks' failures retry as their causes do.
impl From<Error> for HandleError {
    fn from(error: Error) -> Self {
        match error {
            Error::Storage(error) => error.into(),
            Error::Internal(error) => error.into(),
            other => HandleError::unrecoverable(other),
        }
    }
}
