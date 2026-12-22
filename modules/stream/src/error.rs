//! Why a stream operation failed. `Display` is the sentence a model reads;
//! the gRPC message is a code the web app translates.

use wakuwaku::iggy::error::HandleError;

/// The error of every service of this module.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    /// No platform bucket is set: nothing can be submitted or played.
    #[error("no platform bucket is configured")]
    NotConfigured,
    /// The platform bucket refused or could not be reached, in
    /// `object_store`'s words.
    #[error("the platform bucket failed: {0}")]
    Backend(String),
    #[error("a title has that name")]
    TitleNameTaken,
    #[error("the title has an episode of that number")]
    EpisodeNumberTaken,
    /// The episode has a video, or a submission on its way to being it.
    #[error("the episode already has a video, or one is being processed")]
    EpisodeBusy,
    /// A submission of the episode (or of one of the title's) is being
    /// received, waits or is packaged.
    #[error("a video of it is being processed")]
    InUse,
    #[error("the episode has no video yet")]
    NotReady,
    #[error("the file is too large")]
    TooLarge,
    /// A subtitle file that cannot be used; the code says why.
    #[error("the subtitle file cannot be used: {0}")]
    Subtitle(&'static str),
    #[error("the file is not a JPEG, PNG or WebP image")]
    NotAnImage,
    /// The metadata provider asked is not set up.
    #[error("the metadata provider is not set up")]
    MetadataNotConfigured,
    /// A metadata provider refused or could not be reached.
    #[error("the metadata provider failed: {0}")]
    Provider(String),
    /// The agent's claim is no longer the submission's.
    #[error("the lease is lost")]
    LeaseLost,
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
            Error::NotConfigured => tonic::Status::failed_precondition("bucket_not_configured"),
            Error::Backend(_) => tonic::Status::unavailable("bucket_unavailable"),
            Error::TitleNameTaken => tonic::Status::already_exists("title_name_taken"),
            Error::EpisodeNumberTaken => tonic::Status::already_exists("episode_number_taken"),
            Error::EpisodeBusy => tonic::Status::failed_precondition("episode_has_video"),
            Error::InUse => tonic::Status::failed_precondition("being_processed"),
            Error::NotReady => tonic::Status::failed_precondition("no_video"),
            Error::TooLarge => tonic::Status::invalid_argument("too_large"),
            Error::Subtitle(code) => tonic::Status::invalid_argument(code),
            Error::NotAnImage => tonic::Status::invalid_argument("cover_not_image"),
            Error::MetadataNotConfigured => {
                tonic::Status::failed_precondition("metadata_not_configured")
            }
            Error::Provider(_) => tonic::Status::unavailable("metadata_unavailable"),
            Error::LeaseLost => tonic::Status::aborted("lease lost"),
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
            error @ (Error::Backend(_) | Error::Provider(_)) => HandleError::retryable(error),
            other => HandleError::unrecoverable(other),
        }
    }
}

/// A failure of the platform bucket.
pub(crate) fn backend(error: impl std::fmt::Display) -> Error {
    Error::Backend(error.to_string())
}
