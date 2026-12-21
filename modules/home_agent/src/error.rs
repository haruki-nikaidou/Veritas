//! Why a home agent operation failed.

use agent_fs::FsError;
use wakuwaku::iggy::error::HandleError;

/// The error of every service of this module.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    /// A turn of the session is running.
    #[error("the agent is still answering")]
    Busy,
    /// No web search backend is set.
    #[error("no search backend is configured")]
    NoSearch,
    /// Another one has the name.
    #[error("the name is taken")]
    NameTaken,
    #[error(transparent)]
    Agent(#[from] ai_agent::error::Error),
    #[error(transparent)]
    Storage(#[from] service_storage::error::Error),
    #[error(transparent)]
    Task(#[from] ai_background_task::error::Error),
    #[error(transparent)]
    Fs(#[from] FsError),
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
            Error::Busy => tonic::Status::failed_precondition("turn in progress"),
            Error::NoSearch => tonic::Status::failed_precondition("no search backend"),
            Error::NameTaken => tonic::Status::already_exists("name taken"),
            Error::Agent(error) => error.into(),
            Error::Storage(error) => error.into(),
            Error::Task(error) => error.into(),
            Error::Fs(error) => fs_status(error),
            Error::Internal(error) => error.into(),
        }
    }
}

/// The status of a file operation's failure.
fn fs_status(error: FsError) -> tonic::Status {
    match error {
        FsError::NotFound => tonic::Status::not_found("no such file"),
        FsError::NoSuchMount
        | FsError::InvalidPath(_)
        | FsError::TooLarge
        | FsError::OverMemory
        | FsError::IsFile => tonic::Status::invalid_argument(error.to_string()),
        FsError::ReadOnly(_) => tonic::Status::permission_denied(error.to_string()),
        FsError::NoSpace => tonic::Status::resource_exhausted("storage limit reached"),
        FsError::Unavailable => tonic::Status::unavailable(error.to_string()),
    }
}

/// The hooks' failures retry as their causes do; a file system failure
/// may pass.
impl From<Error> for HandleError {
    fn from(error: Error) -> Self {
        match error {
            Error::Internal(error) => error.into(),
            Error::Storage(error) => error.into(),
            Error::Task(error) => error.into(),
            other => HandleError::retryable(other),
        }
    }
}
