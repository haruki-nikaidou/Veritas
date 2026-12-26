//! The mounts of the agent's file system: a member's objects in
//! `service_storage`, one scope per mount, so the storage page's usage by
//! scope tells them apart. The scopes of `/session` and `/home` are
//! `service_storage`'s, since a module the agent hands a file to grants
//! itself access there.
//!
//! A directory made with nothing in it is an empty object in a scope of its
//! own, [`Directories`], so nothing reading a mount's files sees it.

use crate::entities::redis::skill_index::SKILL_INDEX;
use agent_fs::{ChildMeta, FileMeta, FsError, FsFuture, Mount};
use base::entities::redis::RedisDb;
use bytes::Bytes;
use kanau::processor::Processor;
use membership::entities::db::member::MemberId;
use service_storage::error::Error as StorageError;
use service_storage::scope::Scope;
use service_storage::services::storage::{
    DeleteObject, DeleteObjects, GetObject, ListChildren, ListObjects, ObjectView, PutObject,
    StatObject, Storage,
};
use service_storage::utils::key::ObjectKey;
use std::collections::BTreeMap;
use wakuwaku::entity::ReadWrite;

/// The member's skills: `<name>/SKILL.md` and its supporting files.
pub struct SkillFiles;

impl Scope for SkillFiles {
    const NAME: &'static str = "home_agent_skill";
}

/// The directories made in the mounts: `<scope of the mount>/<key>`, empty.
pub struct Directories;

impl Scope for Directories {
    const NAME: &'static str = "home_agent_directory";
}

// A page the storage cut short would look like a listing's last.
const _: () = assert!(agent_fs::MAX_LIST <= service_storage::services::storage::MAX_LIST);

/// `member`'s objects of scope `S` under `prefix` (empty, or ending in
/// `/`), as a mount; the directories made there are in `directories`.
pub struct S3Mount<S: Scope> {
    storage: Storage<S>,
    directories: Storage<Directories>,
    member: MemberId,
    prefix: String,
}

impl<S: Scope> S3Mount<S> {
    pub fn new(
        storage: Storage<S>,
        directories: Storage<Directories>,
        member: MemberId,
        prefix: String,
    ) -> Self {
        Self {
            storage,
            directories,
            member,
            prefix,
        }
    }

    /// The object key of `rel`.
    fn key(&self, rel: &str) -> Result<ObjectKey, FsError> {
        ObjectKey::parse(format!("{}{rel}", self.prefix))
            .map_err(|_| FsError::InvalidPath("too long"))
    }

    /// Where the directories made in this mount start.
    fn directory_prefix(&self) -> String {
        format!("{}/{}", S::NAME, self.prefix)
    }

    /// The object key of the directory made at `rel`.
    fn directory_key(&self, rel: &str) -> Result<ObjectKey, FsError> {
        ObjectKey::parse(format!("{}{rel}", self.directory_prefix()))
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

    fn list<'a>(
        &'a self,
        prefix: &'a str,
        after: Option<&'a str>,
        limit: u32,
    ) -> FsFuture<'a, Vec<FileMeta>> {
        Box::pin(async move {
            let objects = self
                .storage
                .process(ListObjects {
                    member: self.member,
                    prefix: format!("{}{prefix}", self.prefix),
                    after: after.map(|rel| self.key(rel)).transpose()?,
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

    fn children<'a>(
        &'a self,
        prefix: &'a str,
        after: Option<&'a str>,
        limit: u32,
    ) -> FsFuture<'a, Vec<ChildMeta>> {
        Box::pin(async move {
            let files = self
                .storage
                .process(ListChildren {
                    member: self.member,
                    prefix: format!("{}{prefix}", self.prefix),
                    after: after.map(str::to_owned),
                    limit,
                })
                .await
                .map_err(fs_error)?;
            let made = self
                .directories
                .process(ListChildren {
                    member: self.member,
                    prefix: format!("{}{prefix}", self.directory_prefix()),
                    after: after.map(str::to_owned),
                    limit,
                })
                .await
                .map_err(fs_error)?;
            // By name: its file, and whether it is a directory. Each
            // answer holds its first `limit` names, so the first `limit`
            // of both together are all there.
            let mut names: BTreeMap<String, (Option<FileMeta>, bool)> = BTreeMap::new();
            for child in files {
                let file = child.object.map(|object| self.meta(object));
                names.insert(child.name, (file, child.directory));
            }
            for child in made {
                names.entry(child.name).or_default().1 = true;
            }
            Ok(names
                .into_iter()
                .take(usize::try_from(limit).unwrap_or(usize::MAX))
                .map(|(name, (file, directory))| ChildMeta {
                    name,
                    file,
                    directory,
                })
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

    fn remove_dir<'a>(&'a self, rel: &'a str) -> FsFuture<'a, bool> {
        Box::pin(async move {
            let made = self.directory_key(rel)?;
            let made_under = format!("{}/", made.as_str());
            // The files first: a failure leaves the directory there, to be
            // removed again.
            let files = self
                .storage
                .process(DeleteObjects {
                    member: self.member,
                    prefix: format!("{}{rel}/", self.prefix),
                })
                .await
                .map_err(fs_error)?;
            let itself = self
                .directories
                .process(DeleteObject {
                    member: self.member,
                    key: made,
                })
                .await
                .map_err(fs_error)?;
            let under = self
                .directories
                .process(DeleteObjects {
                    member: self.member,
                    prefix: made_under,
                })
                .await
                .map_err(fs_error)?;
            Ok(files || itself || under)
        })
    }

    fn make_dir<'a>(&'a self, rel: &'a str) -> FsFuture<'a, ()> {
        Box::pin(async move {
            let key = self.directory_key(rel)?;
            self.directories
                .process(PutObject {
                    member: self.member,
                    key,
                    body: Bytes::new(),
                })
                .await
                .map_err(fs_error)?;
            Ok(())
        })
    }

    fn made<'a>(&'a self, rel: &'a str) -> FsFuture<'a, bool> {
        Box::pin(async move {
            let key = self.directory_key(rel)?;
            let under = format!("{}/", key.as_str());
            let itself = self
                .directories
                .process(StatObject {
                    member: self.member,
                    key,
                })
                .await
                .map_err(fs_error)?;
            if itself.is_some() {
                return Ok(true);
            }
            let below = self
                .directories
                .process(ListObjects {
                    member: self.member,
                    prefix: under,
                    after: None,
                    limit: 1,
                })
                .await
                .map_err(fs_error)?;
            Ok(!below.is_empty())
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

    fn list<'a>(
        &'a self,
        prefix: &'a str,
        after: Option<&'a str>,
        limit: u32,
    ) -> FsFuture<'a, Vec<FileMeta>> {
        self.inner.list(prefix, after, limit)
    }

    fn children<'a>(
        &'a self,
        prefix: &'a str,
        after: Option<&'a str>,
        limit: u32,
    ) -> FsFuture<'a, Vec<ChildMeta>> {
        self.inner.children(prefix, after, limit)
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

    fn remove_dir<'a>(&'a self, rel: &'a str) -> FsFuture<'a, bool> {
        Box::pin(async move {
            let removed = self.inner.remove_dir(rel).await;
            self.forget_index().await;
            removed
        })
    }

    fn make_dir<'a>(&'a self, rel: &'a str) -> FsFuture<'a, ()> {
        self.inner.make_dir(rel)
    }

    fn made<'a>(&'a self, rel: &'a str) -> FsFuture<'a, bool> {
        self.inner.made(rel)
    }
}
