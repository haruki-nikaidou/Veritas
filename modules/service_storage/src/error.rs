//! Why a storage operation failed.

use wakuwaku::iggy::error::HandleError;

/// The error of every service of this module.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    /// No bucket is set: nothing can be stored or read.
    #[error("no storage is configured")]
    NotConfigured,
    /// The write would take the member over its limit.
    #[error("the storage limit is reached")]
    QuotaExceeded,
    /// An object already has the key; objects are never rewritten.
    #[error("the key is taken")]
    KeyTaken,
    /// The bucket refused or could not be reached, in `object_store`'s
    /// words.
    #[error("the storage backend failed: {0}")]
    Backend(String),
    /// A grant token that is unknown, has expired, or allows the other
    /// access.
    #[error("the grant is unknown, has expired or allows something else")]
    GrantInvalid,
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

impl From<wakuwaku::iggy::error::Error> for Error {
    fn from(error: wakuwaku::iggy::error::Error) -> Self {
        Self::Internal(error.into())
    }
}

impl From<Error> for tonic::Status {
    fn from(error: Error) -> Self {
        match error {
            Error::NotConfigured => tonic::Status::failed_precondition("no storage is configured"),
            Error::QuotaExceeded => tonic::Status::resource_exhausted("storage limit reached"),
            Error::KeyTaken => tonic::Status::already_exists("key taken"),
            Error::Backend(_) => tonic::Status::unavailable("storage backend unavailable"),
            Error::GrantInvalid => tonic::Status::failed_precondition("grant invalid"),
            Error::Internal(error) => error.into(),
        }
    }
}

/// [`Backend`](Error::Backend) may succeed on retry and
/// [`Internal`](Error::Internal) chooses its retry class as `base` does; the
/// rest can never succeed on retry.
impl From<Error> for HandleError {
    fn from(error: Error) -> Self {
        match error {
            Error::Internal(error) => error.into(),
            error @ Error::Backend(_) => HandleError::retryable(error),
            other => HandleError::unrecoverable(other),
        }
    }
}

/// A failure of the bucket.
pub(crate) fn backend(error: impl std::fmt::Display) -> Error {
    Error::Backend(error.to_string())
}
