//! `FilesService`: the files a member's agent may reach, and the web app's
//! way to them. Both go through the same [`Vfs`], so the web app reaches
//! nothing the agent could not.

use crate::entities::db::session::{FindSession, SessionId};
use crate::error::Error;
use crate::services::mounts::{Directories, S3Mount, SkillFiles, SkillsMount, fs_error};
use crate::services::{UseGuard, member_of};
use agent_fs::{Access, Child, Entry, FsError, MountPoint, Node, Vfs, safe_name};
use base::entities::redis::RedisDb;
use bytes::Bytes;
use kanau::processor::Processor;
use membership::entities::db::member::MemberId;
use service_storage::scope::{HomeFiles, Scope, SessionFiles};
use service_storage::services::grant::{
    AgentFile, AgentStore, GrantAccess, GrantService, IssueGrant,
};
use service_storage::services::storage::{DeleteObject, ListObjects, Storage};
use service_storage::services::transfer::{CopyObject, ObjectReader, OpenObject, TransferService};
use service_storage::utils::key::ObjectKey;
use std::sync::Arc;
use uuid::Uuid;
use wakuwaku::entity::sqlx::backend::PgSource;
use wakuwaku::entity::{Db, ReadOnly, ReadWrite};

/// How many objects one round of [`FilesService::purge_session`] deletes.
const PURGE_BATCH: u32 = 1000;

/// Builds the agent's file system.
#[derive(Clone)]
pub struct FilesService {
    db: Db<PgSource, ReadOnly>,
    redis: RedisDb<ReadWrite>,
    session: Storage<SessionFiles>,
    home: Storage<HomeFiles>,
    skills: Storage<SkillFiles>,
    directories: Storage<Directories>,
    grants: GrantService,
    transfers: TransferService,
}

/// The turn a grant is issued in, or a file is handed in: its label names
/// the session and turn.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GrantOrigin {
    pub member: MemberId,
    pub session: SessionId,
    pub turn: Uuid,
}

impl GrantOrigin {
    /// What work started in this turn is recognized by.
    fn label(&self) -> String {
        format!("home_agent:{}:{}", self.session.0, self.turn)
    }
}

/// The mount a path is under.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum MountKind {
    Session,
    Home,
    Skills,
}

impl MountKind {
    const fn scope(self) -> &'static str {
        match self {
            Self::Session => SessionFiles::NAME,
            Self::Home => HomeFiles::NAME,
            Self::Skills => SkillFiles::NAME,
        }
    }
}

/// The mount of `path` and its object key in that mount's scope; for a
/// mount itself, the mount's key prefix (empty or ending in `/`). Without a
/// session there is no `/session`.
fn object_of(session: Option<SessionId>, path: &str) -> Result<(MountKind, String), FsError> {
    let (name, rest) = agent_fs::parse(path)?;
    match (name, session) {
        ("session", Some(session)) => Ok((MountKind::Session, format!("{}/{rest}", session.0))),
        ("home", _) => Ok((MountKind::Home, rest.to_owned())),
        ("skills", _) => Ok((MountKind::Skills, rest.to_owned())),
        _ => Err(FsError::NoSuchMount),
    }
}

/// The object key of the file `key` from [`object_of`] names.
fn file_key(key: String) -> Result<ObjectKey, FsError> {
    ObjectKey::parse(key).map_err(|_| FsError::InvalidPath("a file path is needed"))
}

/// Whether `key` from [`object_of`] is a mount's own prefix.
fn is_mount_root(key: &str) -> bool {
    key.is_empty() || key.ends_with('/')
}

/// The key prefix of the directory `key` names.
fn directory_prefix(key: String) -> String {
    if is_mount_root(&key) {
        key
    } else {
        format!("{key}/")
    }
}

/// What a grant names.
enum Target {
    File(ObjectKey),
    Directory(String),
}

impl FilesService {
    #[allow(clippy::too_many_arguments)]
    pub const fn new(
        db: Db<PgSource, ReadOnly>,
        redis: RedisDb<ReadWrite>,
        session: Storage<SessionFiles>,
        home: Storage<HomeFiles>,
        skills: Storage<SkillFiles>,
        directories: Storage<Directories>,
        grants: GrantService,
        transfers: TransferService,
    ) -> Self {
        Self {
            db,
            redis,
            session,
            home,
            skills,
            directories,
            grants,
            transfers,
        }
    }

    /// What `member`'s agent may reach: `/session` only with a session,
    /// then `/home` and `/skills`.
    pub fn vfs(&self, member: MemberId, session: Option<SessionId>) -> Vfs {
        let mut mounts = Vec::with_capacity(3);
        if let Some(session) = session {
            mounts.push(MountPoint {
                name: "session",
                description: "Files of this conversation: what the member attached, under \
                              uploads/, and what you produce. Deleted with the conversation.",
                access: Access::ReadWrite,
                mount: Arc::new(S3Mount::new(
                    self.session.clone(),
                    self.directories.clone(),
                    member,
                    format!("{}/", session.0),
                )),
            });
        }
        mounts.push(MountPoint {
            name: "home",
            description: "Your lasting files for this member, kept across conversations.",
            access: Access::ReadWrite,
            mount: Arc::new(S3Mount::new(
                self.home.clone(),
                self.directories.clone(),
                member,
                String::new(),
            )),
        });
        mounts.push(MountPoint {
            name: "skills",
            description: "The member's skills: <name>/SKILL.md and its supporting files.",
            access: Access::ReadWrite,
            mount: Arc::new(SkillsMount::new(
                S3Mount::new(
                    self.skills.clone(),
                    self.directories.clone(),
                    member,
                    String::new(),
                ),
                self.redis.clone(),
            )),
        });
        Vfs::new(mounts)
    }

    /// Delete every file of `member`'s session `session`, and the
    /// directories made there.
    #[tracing::instrument(
        name = "Service:FilesService.purge_session",
        skip_all,
        err,
        fields(identity = %rebac::Subject::Member(member.0), session = %session.0)
    )]
    pub async fn purge_session(&self, member: MemberId, session: SessionId) -> Result<(), Error> {
        purge(&self.session, member, format!("{}/", session.0)).await?;
        purge(
            &self.directories,
            member,
            format!("{}/{}/", SessionFiles::NAME, session.0),
        )
        .await
    }

    /// What an operation is handed for the file or directory `path` of the
    /// origin's conversation, a VFD its script passes: only `/session` and
    /// `/home` can be sent. The operation grants itself access along the
    /// call.
    pub fn send(
        &self,
        origin: &GrantOrigin,
        path: &str,
        directory: bool,
    ) -> Result<AgentFile, FsError> {
        let (kind, key) = object_of(Some(origin.session), path)?;
        let store = match kind {
            MountKind::Session => AgentStore::Session,
            MountKind::Home => AgentStore::Home,
            MountKind::Skills => {
                return Err(FsError::InvalidPath("files under /skills cannot be sent"));
            }
        };
        Ok(AgentFile {
            member: origin.member.0,
            store,
            base: if directory {
                directory_prefix(key)
            } else {
                key
            },
            directory,
            label: origin.label(),
        })
    }

    /// A grant token on the file or the directory `path` of the origin's
    /// conversation, labelled with its session and turn, for work one
    /// call does not cover. Only `/session` and `/home` can be granted; a
    /// read grant names a file or a directory that exists, a write grant a
    /// directory below a mount.
    #[tracing::instrument(
        name = "Service:FilesService.grant",
        skip_all,
        fields(identity = %rebac::Subject::Member(origin.member.0), session = %origin.session.0)
    )]
    pub async fn grant(
        &self,
        origin: &GrantOrigin,
        path: &str,
        directory: bool,
        access: GrantAccess,
    ) -> Result<String, Error> {
        let (kind, key) = object_of(Some(origin.session), path)?;
        if kind == MountKind::Skills {
            return Err(FsError::InvalidPath("only /session and /home can be granted").into());
        }
        if access == GrantAccess::Write && (!directory || is_mount_root(&key)) {
            return Err(FsError::InvalidPath("name a directory to write into").into());
        }
        let vfs = self.vfs(origin.member, Some(origin.session));
        let target = match vfs.node(path).await? {
            Some(Node::File(_)) if !directory => {
                Target::File(ObjectKey::parse(key).map_err(|_| FsError::InvalidPath("too long"))?)
            }
            Some(Node::Directory) if directory => Target::Directory(directory_prefix(key)),
            Some(Node::File(_)) => return Err(FsError::IsFile.into()),
            Some(Node::Directory) | None => return Err(FsError::NotFound.into()),
        };
        let label = origin.label();
        match kind {
            MountKind::Session => {
                self.issue::<SessionFiles>(origin.member, target, access, label)
                    .await
            }
            MountKind::Home | MountKind::Skills => {
                self.issue::<HomeFiles>(origin.member, target, access, label)
                    .await
            }
        }
    }

    async fn issue<S: Scope>(
        &self,
        member: MemberId,
        target: Target,
        access: GrantAccess,
        label: String,
    ) -> Result<String, Error> {
        let grant = match target {
            Target::File(key) => IssueGrant::<S>::file(member, &key, access, label),
            Target::Directory(prefix) => IssueGrant::<S>::directory(member, prefix, access, label),
        };
        Ok(self.grants.process(grant).await?)
    }

    /// Copy file `from` to `to` inside the bucket, for files too large to
    /// read; a file already at `to` is replaced. A skill file cannot be
    /// that large.
    #[tracing::instrument(
        name = "Service:FilesService.copy_large",
        skip_all,
        fields(identity = %rebac::Subject::Member(member.0), session = %session.0)
    )]
    pub async fn copy_large(
        &self,
        member: MemberId,
        session: SessionId,
        from: &str,
        to: &str,
    ) -> Result<Entry, Error> {
        let (from_kind, from_key) = object_of(Some(session), from)?;
        let (to_kind, to_key) = object_of(Some(session), to)?;
        if to_kind == MountKind::Skills {
            return Err(FsError::InvalidPath("a skill file is at most 8 MiB").into());
        }
        self.transfers
            .process(CopyObject {
                member,
                from_scope: from_kind.scope(),
                from: file_key(from_key)?,
                to_scope: to_kind.scope(),
                to: file_key(to_key)?,
            })
            .await
            .map_err(fs_error)?;
        let vfs = self.vfs(member, Some(session));
        Ok(vfs.stat(to).await?.ok_or(FsError::NotFound)?)
    }

    /// The guard's member, once `session` is theirs (`NotFound` otherwise).
    async fn owner(&self, guard: &UseGuard, session: Option<SessionId>) -> Result<MemberId, Error> {
        let member = member_of(&guard.subject().caller)?;
        if let Some(id) = session {
            self.db
                .process(FindSession { id, member })
                .await?
                .ok_or(base::Error::NotFound)?;
        }
        Ok(member)
    }

    /// The file system of the guard's member, with `session` when it is
    /// theirs (`NotFound` otherwise).
    async fn reach(&self, guard: &UseGuard, session: Option<SessionId>) -> Result<Vfs, Error> {
        Ok(self.vfs(self.owner(guard, session).await?, session))
    }
}

/// Delete every object of `member` under `prefix` in `storage`.
async fn purge<S: Scope>(
    storage: &Storage<S>,
    member: MemberId,
    prefix: String,
) -> Result<(), Error> {
    loop {
        let objects = storage
            .process(ListObjects {
                member,
                prefix: prefix.clone(),
                after: None,
                limit: PURGE_BATCH,
            })
            .await?;
        if objects.is_empty() {
            return Ok(());
        }
        for object in objects {
            storage
                .process(DeleteObject {
                    member,
                    key: object.key,
                })
                .await?;
        }
    }
}

/// The path of the file `file` of conversation `session` handed back to
/// the agent's own objects; `None` for one of another conversation or a
/// directory.
pub(crate) fn path_of(session: SessionId, file: &AgentFile) -> Option<String> {
    if file.directory {
        return None;
    }
    match file.store {
        AgentStore::Session => file
            .base
            .strip_prefix(&format!("{}/", session.0))
            .map(|rel| format!("/session/{rel}")),
        AgentStore::Home => Some(format!("/home/{}", file.base)),
    }
}

/// What `path`, a mount or a directory, holds directly, of the guard's
/// member: its directories and its files.
pub struct ListFiles {
    pub guard: UseGuard,
    pub session: Option<SessionId>,
    pub path: String,
}

impl Processor<ListFiles> for FilesService {
    type Output = Vec<Child>;
    type Error = Error;

    #[tracing::instrument(name = "Service:ListFiles", skip_all, err, fields(identity = %input.guard.subject().caller.subject()))]
    async fn process(&self, input: ListFiles) -> Result<Vec<Child>, Error> {
        let vfs = self.reach(&input.guard, input.session).await?;
        Ok(vfs.children(&input.path).await?)
    }
}

/// File `path` of the guard's member, of any size, to be read a part at a
/// time.
pub struct DownloadFile {
    pub guard: UseGuard,
    pub session: Option<SessionId>,
    pub path: String,
}

impl Processor<DownloadFile> for FilesService {
    type Output = ObjectReader;
    type Error = Error;

    #[tracing::instrument(name = "Service:DownloadFile", skip_all, err, fields(identity = %input.guard.subject().caller.subject()))]
    async fn process(&self, input: DownloadFile) -> Result<ObjectReader, Error> {
        let member = self.owner(&input.guard, input.session).await?;
        let (kind, key) = object_of(input.session, &input.path)?;
        Ok(self
            .transfers
            .process(OpenObject {
                member,
                scope: kind.scope(),
                key: file_key(key)?,
            })
            .await
            .map_err(fs_error)?)
    }
}

/// Store `body` as the guard's member's file `path`.
pub struct WriteFile {
    pub guard: UseGuard,
    pub session: Option<SessionId>,
    pub path: String,
    pub body: Bytes,
}

impl Processor<WriteFile> for FilesService {
    type Output = Entry;
    type Error = Error;

    #[tracing::instrument(name = "Service:WriteFile", skip_all, err, fields(identity = %input.guard.subject().caller.subject()))]
    async fn process(&self, input: WriteFile) -> Result<Entry, Error> {
        let vfs = self.reach(&input.guard, input.session).await?;
        Ok(vfs.write(&input.path, input.body).await?)
    }
}

/// Delete the guard's member's file `path`; whether it existed.
pub struct DeleteFile {
    pub guard: UseGuard,
    pub session: Option<SessionId>,
    pub path: String,
}

impl Processor<DeleteFile> for FilesService {
    type Output = bool;
    type Error = Error;

    #[tracing::instrument(name = "Service:DeleteFile", skip_all, err, fields(identity = %input.guard.subject().caller.subject()))]
    async fn process(&self, input: DeleteFile) -> Result<bool, Error> {
        let vfs = self.reach(&input.guard, input.session).await?;
        Ok(vfs.remove(&input.path).await?)
    }
}

/// Store an upload as `/session/uploads/<safe name>`, replacing a file of
/// that name.
pub struct UploadFile {
    pub guard: UseGuard,
    pub session: SessionId,
    pub filename: String,
    pub body: Bytes,
}

impl Processor<UploadFile> for FilesService {
    type Output = Entry;
    type Error = Error;

    #[tracing::instrument(name = "Service:UploadFile", skip_all, err, fields(identity = %input.guard.subject().caller.subject()))]
    async fn process(&self, input: UploadFile) -> Result<Entry, Error> {
        let vfs = self.reach(&input.guard, Some(input.session)).await?;
        let path = format!("/session/uploads/{}", safe_name(&input.filename));
        Ok(vfs.write(&path, input.body).await?)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_path_is_an_object_of_its_mount() {
        let session = SessionId(Uuid::nil());
        let object = |path| object_of(Some(session), path).ok();
        assert_eq!(
            object("/session/disc/a.m2ts"),
            Some((MountKind::Session, format!("{}/disc/a.m2ts", Uuid::nil())))
        );
        assert_eq!(
            object("/session"),
            Some((MountKind::Session, format!("{}/", Uuid::nil())))
        );
        assert_eq!(object("/home/a"), Some((MountKind::Home, "a".to_owned())));
        assert_eq!(object("/home"), Some((MountKind::Home, String::new())));
        assert_eq!(
            object("/skills/x/SKILL.md"),
            Some((MountKind::Skills, "x/SKILL.md".to_owned()))
        );
        assert!(object("/etc/passwd").is_none());
        assert!(object("/home/../x").is_none());
        assert!(object_of(None, "/session/disc/a.m2ts").is_err());
        assert!(object_of(None, "/home/a").is_ok());
    }

    #[test]
    fn a_directory_prefix_ends_in_a_slash() {
        assert_eq!(directory_prefix("a/b".to_owned()), "a/b/");
        assert_eq!(directory_prefix(String::new()), "");
        assert_eq!(directory_prefix("s/".to_owned()), "s/");
    }
}
