//! The mounts of the agent's file system: a member's objects in
//! `service_storage`, one scope per mount, so the storage page's usage by
//! scope tells them apart.

use crate::entities::redis::skill_index::SKILL_INDEX;
use agent_fs::{FileMeta, FsError, FsFuture, Mount};
use base::entities::redis::RedisDb;
use bytes::Bytes;
use kanau::processor::Processor;
use membership::entities::db::member::MemberId;
use service_storage::error::Error as StorageError;
use service_storage::scope::Scope;
use service_storage::services::storage::{
    DeleteObject, GetObject, ListObjects, ObjectView, PutObject, StatObject, Storage,
};
use service_storage::utils::key::ObjectKey;
use wakuwaku::entity::ReadWrite;

/// The files of a conversation: `<session id>/…`.
pub struct SessionFiles;

impl Scope for SessionFiles {
    const NAME: &'static str = "home_agent_session";
}

/// The agent's lasting files for a member.
pub struct HomeFiles;

impl Scope for HomeFiles {
    const NAME: &'static str = "home_agent_home";
}

/// The member's skills: `<name>/SKILL.md` and its supporting files.
pub struct SkillFiles;

impl Scope for SkillFiles {
    const NAME: &'static str = "home_agent_skill";
}

/// `member`'s objects of scope `S` under `prefix` (empty, or ending in
/// `/`), as a mount.
pub struct S3Mount<S: Scope> {
    storage: Storage<S>,
    member: MemberId,
    prefix: String,
}

impl<S: Scope> S3Mount<S> {
    pub const fn new(storage: Storage<S>, member: MemberId, prefix: String) -> Self {
        Self {
            storage,
            member,
            prefix,
        }
    }

    /// The object key of `rel`.
    fn key(&self, rel: &str) -> Result<ObjectKey, FsError> {
        ObjectKey::parse(format!("{}{rel}", self.prefix))
            .map_err(|_| FsError::InvalidPath("too long"))
    }

    /// `object` as a file of this mount.
    fn meta(&self, object: ObjectView) -> FileMeta {
        let key = object.key.as_str();
        FileMeta {
            rel: key.strip_prefix(&self.prefix).unwrap_or(key).to_owned(),
            size_bytes: object.size_bytes,
            modified: object.stored_at,
        }
    }
}

/// What the agent is told of a storage failure.
pub(crate) fn fs_error(error: StorageError) -> FsError {
    match error {
        StorageError::QuotaExceeded => FsError::NoSpace,
        StorageError::Internal(base::Error::NotFound) => FsError::NotFound,
        other => {
            tracing::warn!(error = %other, "a file operation failed");
            FsError::Unavailable
        }
    }
}

impl<S: Scope> Mount for S3Mount<S> {
    fn stat<'a>(&'a self, rel: &'a str) -> FsFuture<'a, Option<FileMeta>> {
        Box::pin(async move {
            let key = self.key(rel)?;
            let object = self
                .storage
                .process(StatObject {
                    member: self.member,
                    key,
                })
                .await
                .map_err(fs_error)?;
            Ok(object.map(|object| self.meta(object)))
        })
    }

    fn list<'a>(&'a self, prefix: &'a str, limit: u32) -> FsFuture<'a, Vec<FileMeta>> {
        Box::pin(async move {
            let objects = self
                .storage
                .process(ListObjects {
                    member: self.member,
                    prefix: format!("{}{prefix}", self.prefix),
                    after: None,
                    limit,
                })
                .await
                .map_err(fs_error)?;
            Ok(objects
                .into_iter()
                .map(|object| self.meta(object))
                .collect())
        })
    }

    fn read<'a>(&'a self, rel: &'a str) -> FsFuture<'a, Option<Bytes>> {
        Box::pin(async move {
            let key = self.key(rel)?;
            self.storage
                .process(GetObject {
                    member: self.member,
                    key,
                })
                .await
                .map_err(fs_error)
        })
    }

    fn write<'a>(&'a self, rel: &'a str, body: Bytes) -> FsFuture<'a, FileMeta> {
        Box::pin(async move {
            let key = self.key(rel)?;
            // Objects are immutable: a file is replaced by deleting it first.
            self.storage
                .process(DeleteObject {
                    member: self.member,
                    key: key.clone(),
                })
                .await
                .map_err(fs_error)?;
            let object = self
                .storage
                .process(PutObject {
                    member: self.member,
                    key,
                    body,
                })
                .await
                .map_err(fs_error)?;
            Ok(self.meta(object))
        })
    }

    fn remove<'a>(&'a self, rel: &'a str) -> FsFuture<'a, bool> {
        Box::pin(async move {
            let key = self.key(rel)?;
            self.storage
                .process(DeleteObject {
                    member: self.member,
                    key,
                })
                .await
                .map_err(fs_error)
        })
    }
}

/// The member's skills: an [`S3Mount`] that forgets the member's skill
/// index after every change.
pub struct SkillsMount {
    inner: S3Mount<SkillFiles>,
    redis: RedisDb<ReadWrite>,
}

impl SkillsMount {
    pub const fn new(inner: S3Mount<SkillFiles>, redis: RedisDb<ReadWrite>) -> Self {
        Self { inner, redis }
    }

    /// Forget the member's skill index; a failure is logged, and the index
    /// expires within the hour.
    async fn forget_index(&self) {
        let removed = self
            .redis
            .process(SKILL_INDEX.remove(self.inner.member.0.as_bytes()))
            .await;
        if let Err(error) = removed {
            tracing::warn!(%error, "a stale skill index stays cached");
        }
    }
}

impl Mount for SkillsMount {
    fn stat<'a>(&'a self, rel: &'a str) -> FsFuture<'a, Option<FileMeta>> {
        self.inner.stat(rel)
    }

    fn list<'a>(&'a self, prefix: &'a str, limit: u32) -> FsFuture<'a, Vec<FileMeta>> {
        self.inner.list(prefix, limit)
    }

    fn read<'a>(&'a self, rel: &'a str) -> FsFuture<'a, Option<Bytes>> {
        self.inner.read(rel)
    }

    fn write<'a>(&'a self, rel: &'a str, body: Bytes) -> FsFuture<'a, FileMeta> {
        Box::pin(async move {
            let written = self.inner.write(rel, body).await;
            self.forget_index().await;
            written
        })
    }

    fn remove<'a>(&'a self, rel: &'a str) -> FsFuture<'a, bool> {
        Box::pin(async move {
            let removed = self.inner.remove(rel).await;
            self.forget_index().await;
            removed
        })
    }
}
