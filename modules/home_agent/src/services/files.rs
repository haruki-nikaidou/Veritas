//! `FilesService`: the files a member's agent may reach, and the web app's
//! way to them. Both go through the same [`Vfs`], so the web app reaches
//! nothing the agent could not.

use crate::entities::db::session::{FindSession, SessionId};
use crate::error::Error;
use crate::services::mounts::{HomeFiles, S3Mount, SessionFiles, SkillFiles, SkillsMount};
use crate::services::{UseGuard, member_of};
use agent_fs::{Access, Entry, MountPoint, Vfs, safe_name};
use base::entities::redis::RedisDb;
use bytes::Bytes;
use kanau::processor::Processor;
use membership::entities::db::member::MemberId;
use service_storage::services::storage::{DeleteObject, ListObjects, Storage};
use std::sync::Arc;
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
}

impl FilesService {
    pub const fn new(
        db: Db<PgSource, ReadOnly>,
        redis: RedisDb<ReadWrite>,
        session: Storage<SessionFiles>,
        home: Storage<HomeFiles>,
        skills: Storage<SkillFiles>,
    ) -> Self {
        Self {
            db,
            redis,
            session,
            home,
            skills,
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
                    member,
                    format!("{}/", session.0),
                )),
            });
        }
        mounts.push(MountPoint {
            name: "home",
            description: "Your lasting files for this member, kept across conversations.",
            access: Access::ReadWrite,
            mount: Arc::new(S3Mount::new(self.home.clone(), member, String::new())),
        });
        mounts.push(MountPoint {
            name: "skills",
            description: "The member's skills: <name>/SKILL.md and its supporting files.",
            access: Access::ReadWrite,
            mount: Arc::new(SkillsMount::new(
                S3Mount::new(self.skills.clone(), member, String::new()),
                self.redis.clone(),
            )),
        });
        Vfs::new(mounts)
    }

    /// Delete every file of `member`'s session `session`.
    pub async fn purge_session(&self, member: MemberId, session: SessionId) -> Result<(), Error> {
        loop {
            let objects = self
                .session
                .process(ListObjects {
                    member,
                    prefix: format!("{}/", session.0),
                    after: None,
                    limit: PURGE_BATCH,
                })
                .await?;
            if objects.is_empty() {
                return Ok(());
            }
            for object in objects {
                self.session
                    .process(DeleteObject {
                        member,
                        key: object.key,
                    })
                    .await?;
            }
        }
    }

    /// The file system of the guard's member, with `session` when it is
    /// theirs (`NotFound` otherwise).
    async fn reach(&self, guard: &UseGuard, session: Option<SessionId>) -> Result<Vfs, Error> {
        let member = member_of(&guard.subject().caller)?;
        if let Some(id) = session {
            self.db
                .process(FindSession { id, member })
                .await?
                .ok_or(base::Error::NotFound)?;
        }
        Ok(self.vfs(member, session))
    }
}

/// The files under `path`, a mount or a directory, of the guard's member.
pub struct ListFiles {
    pub guard: UseGuard,
    pub session: Option<SessionId>,
    pub path: String,
}

impl Processor<ListFiles> for FilesService {
    type Output = Vec<Entry>;
    type Error = Error;

    #[tracing::instrument(skip_all, err)]
    async fn process(&self, input: ListFiles) -> Result<Vec<Entry>, Error> {
        let vfs = self.reach(&input.guard, input.session).await?;
        Ok(vfs.list(&input.path).await?)
    }
}

/// File `path` of the guard's member.
pub struct ReadFile {
    pub guard: UseGuard,
    pub session: Option<SessionId>,
    pub path: String,
}

impl Processor<ReadFile> for FilesService {
    type Output = Bytes;
    type Error = Error;

    #[tracing::instrument(skip_all, err)]
    async fn process(&self, input: ReadFile) -> Result<Bytes, Error> {
        let vfs = self.reach(&input.guard, input.session).await?;
        Ok(vfs.read(&input.path).await?)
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

    #[tracing::instrument(skip_all, err)]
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

    #[tracing::instrument(skip_all, err)]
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

    #[tracing::instrument(skip_all, err)]
    async fn process(&self, input: UploadFile) -> Result<Entry, Error> {
        let vfs = self.reach(&input.guard, Some(input.session)).await?;
        let path = format!("/session/uploads/{}", safe_name(&input.filename));
        Ok(vfs.write(&path, input.body).await?)
    }
}
