//! Copying a completed torrent's files into a member's storage: the server
//! reserves the objects and orders the agent to upload them; the agent's
//! progress and result come back on the link ([`link`](super::link)), and
//! the end is told through `service_storage`'s `WorkEnded`.

use crate::entities::db::file_copy::{
    CopiedFile, CopyFailureReason, CopyState, EndFileCopy, FileCopyEntity, FindFileCopy,
    FindRunningCopy, InsertFileCopy, ListLostCopies, RenewFileCopy, ReportFileCopy,
};
use crate::error::Error;
use crate::model::{Command, CommandOutcome, CopyFile, CopyOrder, InfoHash, MAX_COPY_FILES};
use crate::services::BaseGuard;
use crate::services::hub::{AgentHub, Dispatch, Holds, unexpected};
use crate::utils::stored_path::stored_path;
use kanau::processor::Processor;
use membership::entities::db::member::MemberId;
use service_storage::services::grant::{
    Grant, GrantAccess, GrantService, RedeemGrant, ReportWorkEnded,
};
use service_storage::services::transfer::{
    ConfirmUpload, Location, ReleaseUpload, RenewUploads, ReserveUpload, TransferService,
};
use std::collections::HashSet;
use std::time::{Duration, SystemTime};
use time::{OffsetDateTime, PrimitiveDateTime};
use uuid::Uuid;
use wakuwaku::entity::sqlx::backend::PgSource;
use wakuwaku::entity::{Db, ReadWrite};

/// A running copy's reservations are renewed when the agent reports after
/// this long.
const RENEW_EVERY: time::Duration = time::Duration::minutes(5);
/// A running copy the agent has not reported on for this long is lost.
pub const LOST_AFTER: Duration = Duration::from_secs(10 * 60);
/// The lost copies ended per call of [`EndLostCopies`].
const LOST_BATCH: i64 = 50;

/// `at`, in UTC, as the tables store it.
fn utc(at: SystemTime) -> PrimitiveDateTime {
    let at = OffsetDateTime::from(at);
    PrimitiveDateTime::new(at.date(), at.time())
}

/// Copies files of torrents into members' storage through the agent.
#[derive(Clone)]
pub struct CopyService {
    db: Db<PgSource, ReadWrite>,
    hub: AgentHub,
    grants: GrantService,
    transfers: TransferService,
}

impl CopyService {
    pub const fn new(
        db: Db<PgSource, ReadWrite>,
        hub: AgentHub,
        grants: GrantService,
        transfers: TransferService,
    ) -> Self {
        Self {
            db,
            hub,
            grants,
            transfers,
        }
    }

    fn location(copy: &FileCopyEntity) -> Location {
        Location {
            member: copy.member_id,
            scope: copy.scope.clone(),
            base: copy.base.clone(),
            directory: true,
        }
    }

    /// Delete what `files` reserved or stored under `location`; failures
    /// are logged.
    async fn release(&self, location: &Location, files: &[CopiedFile]) {
        for file in files {
            let released = self
                .transfers
                .process(ReleaseUpload {
                    location: location.clone(),
                    rel: file.path.clone(),
                })
                .await;
            if let Err(error) = released {
                tracing::warn!(%error, "a file of a copy stays charged");
            }
        }
    }

    /// End running copy `copy` with `outcome`: confirm or release its
    /// files, then tell whoever its label names. Ended already: nothing.
    async fn end(
        &self,
        copy: FileCopyEntity,
        outcome: Result<(), CopyFailureReason>,
    ) -> Result<(), Error> {
        let location = Self::location(&copy);
        let mut outcome = outcome;
        if outcome.is_ok() {
            for file in copy.files.iter() {
                let confirmed = self
                    .transfers
                    .process(ConfirmUpload {
                        location: location.clone(),
                        rel: file.path.clone(),
                    })
                    .await;
                if let Err(error) = confirmed {
                    tracing::warn!(%error, copy = %copy.id, "a copied file is not in the bucket");
                    outcome = Err(CopyFailureReason::Upload);
                    break;
                }
            }
        }
        if outcome.is_err() {
            self.release(&location, &copy.files).await;
        } else {
            // A copy can end before its first report: all of it was moved.
            self.db
                .process(ReportFileCopy {
                    id: copy.id,
                    bytes_done: copy.bytes_total,
                })
                .await?;
        }
        let (state, failure) = match outcome {
            Ok(()) => (CopyState::Succeeded, None),
            Err(reason) => (CopyState::Failed, Some(reason)),
        };
        let Some(ended) = self
            .db
            .process(EndFileCopy {
                id: copy.id,
                state,
                failure,
                at: utc(SystemTime::now()),
            })
            .await?
        else {
            return Ok(());
        };
        self.grants
            .process(ReportWorkEnded {
                member: ended.member_id,
                label: ended.label.clone(),
                work_id: ended.id,
                source: "torrent",
                succeeded: ended.state == CopyState::Succeeded,
                text: end_text(&ended),
            })
            .await?;
        Ok(())
    }
}

/// What the end of `copy` is told as: its ID and counts only.
pub fn end_text(copy: &FileCopyEntity) -> String {
    match copy.failure {
        None => format!(
            "Copy {} finished: {} files, {} bytes are stored.",
            copy.id,
            copy.files.len(),
            copy.bytes_total
        ),
        Some(reason) => format!(
            "Copy {} failed: {}. Nothing was stored.",
            copy.id,
            reason.sentence()
        ),
    }
}

/// The member a guard is for; `InvalidInput` for a service account.
fn member_of(guard: &BaseGuard) -> Result<MemberId, Error> {
    match guard.subject().caller.subject() {
        rebac::Subject::Member(member) => Ok(MemberId(member)),
        _ => Err(base::Error::InvalidInput.into()),
    }
}

/// Whether `indexes` are 1 to [`MAX_COPY_FILES`] distinct indexes.
fn indexes_allowed(indexes: &[u32]) -> bool {
    let distinct: HashSet<u32> = indexes.iter().copied().collect();
    !indexes.is_empty() && indexes.len() <= MAX_COPY_FILES && distinct.len() == indexes.len()
}

/// Copy the downloaded files `indexes` of torrent `info_hash` into the
/// directory `grant` names (a token, or a DirectoryVFD an agent's script
/// handed), keeping the torrent's folders. Returns at once; the end is told
/// to the grant's issuer.
///
/// `NotFound` for a torrent qBittorrent does not have, `InvalidInput` for
/// an unknown index or a name that cannot be stored, [`Error::Incomplete`]
/// for a file not downloaded yet, [`Error::PathTaken`] for two files stored
/// alike, `PermissionsDenied` for a grant of another member or of a file.
pub struct CopyFiles {
    pub guard: BaseGuard,
    pub info_hash: InfoHash,
    pub indexes: Vec<u32>,
    pub grant: Grant,
}

/// A file a copy stores.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StoredFile {
    pub index: u32,
    /// Its name in the torrent.
    pub name: String,
    /// Where it is stored, under the granted directory.
    pub path: String,
    pub size: u64,
}

/// A copy the agent took.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CopyStarted {
    pub id: Uuid,
    pub files: Vec<StoredFile>,
}

impl Processor<CopyFiles> for CopyService {
    type Output = CopyStarted;
    type Error = Error;

    #[tracing::instrument(name = "Service:CopyFiles", skip_all, err, fields(identity = %input.guard.subject().caller.subject()))]
    async fn process(&self, input: CopyFiles) -> Result<CopyStarted, Error> {
        let member = member_of(&input.guard)?;
        if !indexes_allowed(&input.indexes) {
            return Err(base::Error::InvalidInput.into());
        }
        let info_hash = input.info_hash;
        let holds = self
            .hub
            .process(Holds {
                info_hash: info_hash.clone(),
            })
            .await?;
        if !holds {
            return Err(base::Error::NotFound.into());
        }
        let detail = match self
            .hub
            .process(Dispatch {
                command: Command::GetDetail(info_hash.clone()),
            })
            .await?
        {
            CommandOutcome::Detail(detail) => detail,
            outcome => return Err(unexpected(&outcome)),
        };

        let mut files = Vec::with_capacity(input.indexes.len());
        let mut paths = HashSet::new();
        for index in &input.indexes {
            let file = detail
                .files
                .iter()
                .find(|file| file.index == *index)
                .ok_or(base::Error::InvalidInput)?;
            if file.progress < 1.0 {
                return Err(Error::Incomplete);
            }
            let path = stored_path(&file.name).ok_or(base::Error::InvalidInput)?;
            if !paths.insert(path.clone()) {
                return Err(Error::PathTaken);
            }
            files.push(StoredFile {
                index: *index,
                name: file.name.clone(),
                path,
                size: u64::try_from(file.size).map_err(|_| base::Error::InvalidInput)?,
            });
        }

        let redeemed = self
            .grants
            .process(RedeemGrant {
                grant: input.grant,
                access: GrantAccess::Write,
            })
            .await?;
        let location = redeemed.location;
        if !location.directory || location.member != member {
            return Err(base::Error::PermissionsDenied.into());
        }

        let copied: Vec<CopiedFile> = files
            .iter()
            .map(|file| CopiedFile {
                index: file.index,
                path: file.path.clone(),
                size_bytes: file.size,
            })
            .collect();
        let mut order = Vec::with_capacity(files.len());
        for (at, file) in files.iter().enumerate() {
            let reserved = self
                .transfers
                .process(ReserveUpload {
                    location: location.clone(),
                    rel: file.path.clone(),
                    size_bytes: file.size,
                })
                .await;
            match reserved {
                Ok(reservation) => order.push(CopyFile {
                    index: file.index,
                    bucket_path: reservation.bucket_path,
                    size: i64::try_from(file.size).unwrap_or(i64::MAX),
                }),
                Err(error) => {
                    self.release(&location, copied.get(..at).unwrap_or_default())
                        .await;
                    return Err(error.into());
                }
            }
        }

        let id = Uuid::now_v7();
        let bytes_total = files.iter().fold(0_i64, |sum, file| {
            sum.saturating_add(i64::try_from(file.size).unwrap_or(i64::MAX))
        });
        let inserted = self
            .db
            .process(InsertFileCopy {
                id,
                member,
                info_hash: info_hash.clone(),
                scope: location.scope.clone(),
                base: location.base.clone(),
                label: redeemed.label,
                files: copied.clone(),
                bytes_total,
                at: utc(SystemTime::now()),
            })
            .await;
        if let Err(error) = inserted {
            self.release(&location, &copied).await;
            return Err(error.into());
        }

        let taken = self
            .hub
            .process(Dispatch {
                command: Command::Copy(CopyOrder {
                    copy_id: id,
                    info_hash,
                    files: order,
                }),
            })
            .await;
        let refused = match taken {
            Ok(CommandOutcome::Done) => None,
            Ok(outcome) => Some(unexpected(&outcome)),
            Err(error) => Some(error),
        };
        if let Some(error) = refused {
            if let Some(copy) = self.db.process(FindRunningCopy { id }).await? {
                self.end(copy, Err(CopyFailureReason::NotTaken)).await?;
            }
            return Err(error);
        }
        Ok(CopyStarted { id, files })
    }
}

/// The guard's member's copy `id`; `NotFound` for another member's.
pub struct GetCopy {
    pub guard: BaseGuard,
    pub id: Uuid,
}

impl Processor<GetCopy> for CopyService {
    type Output = FileCopyEntity;
    type Error = Error;

    #[tracing::instrument(name = "Service:GetCopy", skip_all, err, fields(identity = %input.guard.subject().caller.subject()))]
    async fn process(&self, input: GetCopy) -> Result<FileCopyEntity, Error> {
        let member = member_of(&input.guard)?;
        Ok(self
            .db
            .process(FindFileCopy {
                id: input.id,
                member,
            })
            .await?
            .ok_or(base::Error::NotFound)?)
    }
}

/// The agent uploaded `bytes_done` of copy `copy_id` so far. Keeps the
/// copy, and its reservations, from being taken for lost.
#[derive(Debug, Clone, Copy)]
pub struct CopyProgressed {
    pub copy_id: Uuid,
    pub bytes_done: i64,
}

impl Processor<CopyProgressed> for CopyService {
    type Output = ();
    type Error = Error;

    #[tracing::instrument(name = "Service:CopyProgressed", skip_all, err, fields(identity = tracing::field::Empty))]
    async fn process(&self, input: CopyProgressed) -> Result<(), Error> {
        let Some(renewed_at) = self
            .db
            .process(ReportFileCopy {
                id: input.copy_id,
                bytes_done: input.bytes_done,
            })
            .await?
        else {
            return Ok(());
        };
        let now = utc(SystemTime::now());
        if renewed_at
            .checked_add(RENEW_EVERY)
            .is_some_and(|due| now < due)
        {
            return Ok(());
        }
        self.db
            .process(RenewFileCopy {
                id: input.copy_id,
                at: now,
            })
            .await?;
        if let Some(copy) = self
            .db
            .process(FindRunningCopy { id: input.copy_id })
            .await?
        {
            telemetry::record_identity(rebac::Subject::Member(copy.member_id.0));
            self.transfers
                .process(RenewUploads {
                    location: Self::location(&copy),
                })
                .await?;
        }
        Ok(())
    }
}

/// Copy `copy_id` ended as the agent says. Told twice: the second time is
/// ignored.
#[derive(Debug, Clone, Copy)]
pub struct CopyEnded {
    pub copy_id: Uuid,
    pub outcome: Result<(), CopyFailureReason>,
}

impl Processor<CopyEnded> for CopyService {
    type Output = ();
    type Error = Error;

    #[tracing::instrument(name = "Service:CopyEnded", skip_all, err, fields(identity = tracing::field::Empty))]
    async fn process(&self, input: CopyEnded) -> Result<(), Error> {
        match self
            .db
            .process(FindRunningCopy { id: input.copy_id })
            .await?
        {
            Some(copy) => {
                telemetry::record_identity(rebac::Subject::Member(copy.member_id.0));
                self.end(copy, input.outcome).await
            }
            None => Ok(()),
        }
    }
}

/// Fail the running copies the agent last reported on before `before`, at
/// most a batch of them.
#[derive(Debug, Clone, Copy)]
pub struct EndLostCopies {
    pub before: SystemTime,
}

impl Processor<EndLostCopies> for CopyService {
    type Output = ();
    type Error = Error;

    #[tracing::instrument(name = "Service:EndLostCopies", skip_all, err)]
    async fn process(&self, input: EndLostCopies) -> Result<(), Error> {
        let lost = self
            .db
            .process(ListLostCopies {
                before: utc(input.before),
                limit: LOST_BATCH,
            })
            .await?;
        for copy in lost {
            tracing::info!(copy = %copy.id, "the torrent agent stopped reporting on a copy");
            self.end(copy, Err(CopyFailureReason::AgentLost)).await?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn indexes_are_distinct_and_bounded() {
        assert!(indexes_allowed(&[0, 3, 1]));
        assert!(!indexes_allowed(&[]));
        assert!(!indexes_allowed(&[2, 2]));
        let too_many: Vec<u32> = (0..=u32::try_from(MAX_COPY_FILES).unwrap()).collect();
        assert!(!indexes_allowed(&too_many));
    }
}
