//! Why a torrent operation failed.

use crate::model::convert::InvalidMessage;
use anyhow::anyhow;
use wakuwaku::deps::meilisearch_sdk::errors::Error as MeiliError;
use wakuwaku::entity::meilisearch::sync::SyncError;

/// The error of every service of this module.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    /// No agent is connected.
    #[error("the torrent agent is not connected")]
    AgentOffline,
    /// The agent did not answer a command in time.
    #[error("the torrent agent did not answer in time")]
    AgentTimeout,
    /// The link was replaced by a newer one of the agent.
    #[error("the link was replaced by a newer connection")]
    LinkReplaced,
    /// qBittorrent refused or is unreachable: its own words, for the member.
    #[error("qBittorrent: {0}")]
    Qbittorrent(String),
    /// Another category has the name, whatever its case.
    #[error("the category name is taken")]
    CategoryNameTaken,
    /// A file to copy is not downloaded yet.
    #[error("the file is not downloaded yet")]
    Incomplete,
    /// Two files of a copy would be stored under one path.
    #[error("two files would be stored under one path")]
    PathTaken,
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

impl From<InvalidMessage> for Error {
    fn from(_: InvalidMessage) -> Self {
        Self::Internal(base::Error::InvalidInput)
    }
}

impl From<MeiliError> for Error {
    fn from(error: MeiliError) -> Self {
        Self::Internal(base::Error::Io(anyhow!("Meilisearch: {error}")))
    }
}

impl From<SyncError<sqlx::Error>> for Error {
    fn from(error: SyncError<sqlx::Error>) -> Self {
        Self::Internal(base::Error::Io(anyhow!("search index: {error}")))
    }
}

impl From<Error> for tonic::Status {
    fn from(error: Error) -> Self {
        match error {
            Error::AgentOffline => tonic::Status::unavailable("torrent agent offline"),
            Error::AgentTimeout => tonic::Status::deadline_exceeded("torrent agent timed out"),
            Error::LinkReplaced => tonic::Status::aborted("replaced by a newer connection"),
            Error::Qbittorrent(message) => tonic::Status::failed_precondition(message),
            Error::CategoryNameTaken => tonic::Status::already_exists("category name taken"),
            Error::Incomplete => tonic::Status::failed_precondition("file not downloaded yet"),
            Error::PathTaken => tonic::Status::invalid_argument("two files share a path"),
            Error::Storage(error) => error.into(),
            Error::Internal(error) => error.into(),
        }
    }
}
