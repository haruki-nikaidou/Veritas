//! The conversation's file system behind the scripts' `FileVFD` and
//! `DirectoryVFD`.

use super::thrown;
use crate::services::files::{FilesService, GrantOrigin};
use agent_fs::{FsError, Node, Vfs};
use automation_script::{Child, FileFuture, FileSystem, HostError};
use bytes::Bytes;
use serde_json::Value;
use service_storage::services::grant::GrantAccess;

/// The files one turn's scripts reach: `/session`, `/home` and `/skills`.
pub struct AgentFiles {
    vfs: Vfs,
    files: FilesService,
    origin: GrantOrigin,
}

impl AgentFiles {
    pub const fn new(vfs: Vfs, files: FilesService, origin: GrantOrigin) -> Self {
        Self { vfs, files, origin }
    }
}

/// Where a handed file can go: `/session` and `/home`.
fn sendable(path: &str) -> bool {
    matches!(agent_fs::parse(path), Ok(("session" | "home", _)))
}

impl FileSystem for AgentFiles {
    fn canonical(&self, path: &str, directory: bool) -> Result<String, HostError> {
        self.vfs.canonical(path, directory).map_err(thrown)
    }

    fn can_send(&self, path: &str) -> bool {
        sendable(path)
    }

    fn send(&self, path: &str, directory: bool) -> Result<Value, HostError> {
        let file = self
            .files
            .send(&self.origin, path, directory)
            .map_err(thrown)?;
        serde_json::to_value(file).map_err(thrown)
    }

    fn stat<'a>(&'a self, path: &'a str) -> FileFuture<'a, Option<automation_script::Node>> {
        Box::pin(async move {
            Ok(match self.vfs.node(path).await.map_err(thrown)? {
                Some(Node::File(entry)) => Some(automation_script::Node::File {
                    size_bytes: entry.size_bytes,
                    modified: base::ai::rfc3339(entry.modified),
                }),
                Some(Node::Directory) => Some(automation_script::Node::Directory),
                None => None,
            })
        })
    }

    fn make_dir<'a>(&'a self, path: &'a str) -> FileFuture<'a, ()> {
        Box::pin(async move { self.vfs.make_dir(path).await.map_err(thrown) })
    }

    fn list<'a>(&'a self, path: &'a str) -> FileFuture<'a, Vec<Child>> {
        Box::pin(async move {
            Ok(self
                .vfs
                .children(path)
                .await
                .map_err(thrown)?
                .into_iter()
                .map(|child| match child {
                    agent_fs::Child::File(file) => Child {
                        path: file.path,
                        directory: false,
                    },
                    agent_fs::Child::Directory(path) => Child {
                        path,
                        directory: true,
                    },
                })
                .collect())
        })
    }

    fn read<'a>(&'a self, path: &'a str, max_bytes: u64) -> FileFuture<'a, Bytes> {
        Box::pin(async move { self.vfs.read_within(path, max_bytes).await.map_err(thrown) })
    }

    fn write<'a>(&'a self, path: &'a str, body: Bytes) -> FileFuture<'a, ()> {
        Box::pin(async move {
            self.vfs.write(path, body).await.map_err(thrown)?;
            Ok(())
        })
    }

    fn copy<'a>(&'a self, from: &'a str, to: &'a str) -> FileFuture<'a, ()> {
        Box::pin(async move {
            match self.vfs.copy(from, to).await {
                Err(FsError::TooLarge) => {
                    self.files
                        .copy_large(self.origin.member, self.origin.session, from, to)
                        .await
                        .map_err(thrown)?;
                }
                other => {
                    other.map_err(thrown)?;
                }
            }
            Ok(())
        })
    }

    fn remove<'a>(&'a self, path: &'a str) -> FileFuture<'a, bool> {
        Box::pin(async move { self.vfs.remove(path).await.map_err(thrown) })
    }

    fn remove_dir<'a>(&'a self, path: &'a str) -> FileFuture<'a, bool> {
        Box::pin(async move { self.vfs.remove_dir(path).await.map_err(thrown) })
    }

    fn grant<'a>(&'a self, path: &'a str, directory: bool, write: bool) -> FileFuture<'a, String> {
        Box::pin(async move {
            let access = if write {
                GrantAccess::Write
            } else {
                GrantAccess::Read
            };
            self.files
                .grant(&self.origin, path, directory, access)
                .await
                .map_err(thrown)
        })
    }
}
