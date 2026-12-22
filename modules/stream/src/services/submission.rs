//! `SubmissionService`: files submitted for episodes, from a grant or a
//! browser upload, copied into the platform bucket and queued for the
//! agent; and telling the end of a granted one through `service_storage`'s
//! `WorkEnded`. The agent's side is in [`packaging`](super::packaging).

use crate::entities::db::episode::EpisodeId;
use crate::entities::db::submission::{
    DeleteSubmission, EndSubmission, FindSubmission, FindSubmissionRow, InsertSubmission,
    ListLostReceives, ListSubmissions as ListSubmissionRows, QueueSubmission, ReportReceiving,
    SubmissionEntity, SubmissionRow, SubmissionSource, SubmissionState,
};
use crate::entities::redis::agent::{AGENT_KEY, AGENT_SEEN};
use crate::error::{self, Error};
use crate::model::{Failure, MAX_UPLOAD_BYTES, REPORT_EVERY, Refusal};
use crate::services::bucket::{PlatformBucket, delete_media, delete_object, incoming_path};
use crate::services::{ManageGuard, member_of, now_utc, utc};
use base::entities::redis::RedisDb;
use bytes::Bytes;
use kanau::processor::Processor;
use membership::entities::db::member::MemberId;
use service_storage::services::grant::{
    Grant, GrantAccess, GrantService, RedeemGrant, ReportWorkEnded,
};
use service_storage::services::transfer::{LocateObjects, SendObject, TransferService};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, SystemTime};
use tokio_stream::Stream;
use tracing::Instrument;
use uuid::Uuid;
use wakuwaku::entity::sqlx::backend::PgSource;
use wakuwaku::entity::{Db, ReadWrite};

/// A submission the server has not reported receiving for this long is
/// lost: the server stopped while copying it.
pub const LOST_AFTER: Duration = Duration::from_secs(10 * 60);
/// The lost receives ended per call of [`EndLostReceives`].
const LOST_BATCH: i64 = 50;
/// The submissions [`ListSubmissions`] answers.
const LIST_LIMIT: i64 = 100;

/// Receives submitted files and serves the agent
/// ([`packaging`](super::packaging)).
#[derive(Clone)]
pub struct SubmissionService {
    pub(super) db: Db<PgSource, ReadWrite>,
    pub(super) redis: RedisDb<ReadWrite>,
    pub(super) bucket: PlatformBucket,
    grants: GrantService,
    transfers: TransferService,
}

/// What the end of `submission` is told as: IDs and fixed sentences only.
pub fn end_text(submission: &SubmissionEntity) -> String {
    let id = submission.id;
    match (submission.state, submission.refusal, submission.failure) {
        (SubmissionState::Ready, _, _) => format!(
            "Submission {id} is ready to watch as episode {}. The submitted file is no longer \
             needed.",
            submission.episode_id.0
        ),
        (SubmissionState::Refused, Some(refusal), _) => format!(
            "Submission {id} was refused: {}. Nothing was added.",
            refusal.sentence(&submission.refusal_detail)
        ),
        (_, _, failure) => format!(
            "Submission {id} failed: {}. Nothing was added.",
            failure.map_or("it ended", Failure::sentence)
        ),
    }
}

/// An insert's error: an unknown episode is `NotFound`, one that has a
/// video or a submission on its way [`Error::EpisodeBusy`].
fn insert_error(error: sqlx::Error) -> Error {
    match &error {
        sqlx::Error::Database(db) if db.is_unique_violation() => Error::EpisodeBusy,
        sqlx::Error::Database(db) if db.is_foreign_key_violation() => base::Error::NotFound.into(),
        _ => error.into(),
    }
}

impl SubmissionService {
    pub const fn new(
        db: Db<PgSource, ReadWrite>,
        redis: RedisDb<ReadWrite>,
        bucket: PlatformBucket,
        grants: GrantService,
        transfers: TransferService,
    ) -> Self {
        Self {
            db,
            redis,
            bucket,
            grants,
            transfers,
        }
    }

    /// Start receiving a file of `size_bytes` for `episode`.
    async fn insert(
        &self,
        episode: EpisodeId,
        member: MemberId,
        source: SubmissionSource,
        label: String,
        size_bytes: u64,
    ) -> Result<SubmissionEntity, Error> {
        self.db
            .process(InsertSubmission {
                id: Uuid::now_v7(),
                episode,
                member,
                source,
                label,
                size_bytes: i64::try_from(size_bytes).map_err(|_| Error::TooLarge)?,
                at: now_utc(),
            })
            .await
            .map_err(insert_error)
    }

    /// Run `copy`, which puts `submission`'s file at its incoming path and
    /// counts the bytes into `received`, reporting the count every
    /// [`REPORT_EVERY`]; then queue the submission. A submission that ended
    /// meanwhile (dismissed as lost) stops the copy. A copy that fails, or
    /// stores another size than declared, ends the submission as failed.
    async fn receive<F>(
        &self,
        submission: &SubmissionEntity,
        received: Arc<AtomicU64>,
        copy: F,
    ) -> Result<SubmissionEntity, Error>
    where
        F: Future<Output = Result<u64, Error>>,
    {
        let id = submission.id;
        let mut ticker = tokio::time::interval(REPORT_EVERY);
        ticker.tick().await;
        tokio::pin!(copy);
        let copied = loop {
            tokio::select! {
                copied = &mut copy => break Some(copied),
                _ = ticker.tick() => {
                    let reported = self
                        .db
                        .process(ReportReceiving {
                            id,
                            received_bytes: i64::try_from(received.load(Ordering::Relaxed))
                                .unwrap_or(i64::MAX),
                            at: now_utc(),
                        })
                        .await;
                    match reported {
                        Ok(true) => {}
                        Ok(false) => break None,
                        Err(error) => tracing::warn!(%error, submission = %id, "a receive was not reported"),
                    }
                }
            }
        };
        let expected = u64::try_from(submission.size_bytes).unwrap_or(0);
        let outcome = match copied {
            None => Err(base::Error::NotFound.into()),
            Some(Ok(bytes)) if bytes == expected => {
                let queued = self
                    .db
                    .process(QueueSubmission {
                        id,
                        received_bytes: submission.size_bytes,
                    })
                    .await?;
                if queued {
                    return self.find(id).await;
                }
                Err(base::Error::NotFound.into())
            }
            Some(Ok(_)) => {
                self.end(id, SubmissionState::Failed, None, Some(Failure::Receive))
                    .await?;
                Err(base::Error::InvalidInput.into())
            }
            Some(Err(error)) => {
                self.end(id, SubmissionState::Failed, None, Some(Failure::Receive))
                    .await?;
                Err(error)
            }
        };
        // The submission ended: whatever was copied is not needed.
        if let Ok(platform) = self.bucket.platform().await
            && let Err(error) = delete_object(platform.store.as_ref(), &incoming_path(id)).await
        {
            tracing::warn!(%error, submission = %id, "a submitted file stays in the bucket");
        }
        outcome
    }

    /// Submission `id`; `NotFound` without it.
    async fn find(&self, id: Uuid) -> Result<SubmissionEntity, Error> {
        Ok(self
            .db
            .process(FindSubmission { id })
            .await?
            .ok_or(base::Error::NotFound)?)
    }

    /// Submission `id` with its title and episode; `NotFound` without it.
    async fn find_row(&self, id: Uuid) -> Result<SubmissionRow, Error> {
        Ok(self
            .db
            .process(FindSubmissionRow { id })
            .await?
            .ok_or(base::Error::NotFound)?)
    }

    /// End submission `id`, still being processed, as `state` (refused or
    /// failed), deleting its files; tell its end. One that ended before is
    /// left alone.
    pub(crate) async fn end(
        &self,
        id: Uuid,
        state: SubmissionState,
        refusal: Option<(Refusal, String)>,
        failure: Option<Failure>,
    ) -> Result<(), Error> {
        let (refusal, refusal_detail) = match refusal {
            Some((refusal, detail)) => (Some(refusal), detail),
            None => (None, String::new()),
        };
        let ended = self
            .db
            .process(EndSubmission {
                id,
                state,
                refusal,
                refusal_detail,
                failure,
                at: now_utc(),
            })
            .await?;
        let Some(ended) = ended else {
            return Ok(());
        };
        match self.bucket.platform().await {
            Ok(platform) => {
                let store = platform.store.as_ref();
                if let Err(error) = delete_object(store, &incoming_path(id)).await {
                    tracing::warn!(%error, submission = %id, "a submitted file stays in the bucket");
                }
                if let Err(error) = delete_media(store, id).await {
                    tracing::warn!(%error, submission = %id, "HLS files stay in the bucket");
                }
            }
            Err(error) => {
                tracing::warn!(%error, submission = %id, "the files of an ended submission stay");
            }
        }
        self.report_end(&ended).await
    }

    /// Tell whoever's label the submission carries that it ended.
    pub(crate) async fn report_end(&self, submission: &SubmissionEntity) -> Result<(), Error> {
        let Some(member) = submission.member_id else {
            return Ok(());
        };
        if submission.label.is_empty() {
            return Ok(());
        }
        self.grants
            .process(ReportWorkEnded {
                member,
                label: submission.label.clone(),
                work_id: submission.id,
                source: "stream",
                succeeded: submission.state == SubmissionState::Ready,
                text: end_text(submission),
            })
            .await?;
        Ok(())
    }

    /// Receive a browser upload of `submission`, begun with
    /// [`BeginUpload`], from `chunks`; the queued submission. A stream
    /// error, or more or fewer bytes than declared, fails it.
    #[tracing::instrument(
        name = "Service:SubmissionService.receive_upload",
        skip_all,
        err,
        fields(submission = %submission.id, identity = tracing::field::Empty)
    )]
    pub async fn receive_upload<S>(
        &self,
        submission: &SubmissionEntity,
        chunks: S,
    ) -> Result<SubmissionRow, Error>
    where
        S: Stream<Item = Result<Bytes, std::io::Error>> + Unpin + Send,
    {
        if let Some(member) = submission.member_id {
            telemetry::record_identity(rebac::Subject::Member(member.0));
        }
        let received = Arc::new(AtomicU64::new(0));
        let counter = received.clone();
        let path = incoming_path(submission.id);
        let copy = async {
            let store = self.bucket.platform().await?.store;
            let moved = move |bytes: u64| {
                counter.fetch_add(bytes, Ordering::Relaxed);
            };
            bucket_client::upload_stream(store.as_ref(), &path, chunks, &moved)
                .await
                .map_err(|error| match error {
                    bucket_client::TransferError::File(_) => base::Error::InvalidInput.into(),
                    bucket_client::TransferError::Bucket(error) => error::backend(error),
                })
        };
        let queued = self.receive(submission, received, copy).await?;
        self.find_row(queued.id).await
    }
}

/// Submit the file `grant` names (a token, or a FileVFD an agent's script
/// handed) as `episode`'s video:
/// copied into the platform bucket in the background, then packaged by the
/// agent; the end is told to the grant's issuer. Answers at once.
///
/// [`Error::NotConfigured`] before anything is redeemed, a grant that is
/// invalid ([`GrantInvalid`](service_storage::error::Error::GrantInvalid)),
/// of a directory or of another member (`PermissionsDenied`), `NotFound`
/// for a file that is not stored or an unknown episode, `InvalidInput` for
/// an empty file, [`Error::EpisodeBusy`].
pub struct Submit {
    pub guard: ManageGuard,
    pub episode: EpisodeId,
    pub grant: Grant,
}

impl Processor<Submit> for SubmissionService {
    type Output = SubmissionEntity;
    type Error = Error;

    #[tracing::instrument(name = "Service:Submit", skip_all, err, fields(identity = %input.guard.subject().caller.subject()))]
    async fn process(&self, input: Submit) -> Result<SubmissionEntity, Error> {
        let member = member_of(&input.guard)?;
        let platform = self.bucket.platform().await?;
        let redeemed = self
            .grants
            .process(RedeemGrant {
                grant: input.grant,
                access: GrantAccess::Read,
            })
            .await?;
        let location = redeemed.location;
        if location.directory || location.member != member {
            return Err(base::Error::PermissionsDenied.into());
        }
        let located = self
            .transfers
            .process(LocateObjects {
                location: location.clone(),
            })
            .await?;
        let size_bytes = located
            .first()
            .map(|object| object.size_bytes)
            .ok_or(base::Error::NotFound)?;
        if size_bytes == 0 {
            return Err(base::Error::InvalidInput.into());
        }
        let submission = self
            .insert(
                input.episode,
                member,
                SubmissionSource::Grant,
                redeemed.label,
                size_bytes,
            )
            .await?;
        let service = self.clone();
        let started = submission.clone();
        // The rest of this submission's receiving, which outlives the call.
        let span = telemetry::detached(tracing::info_span!(
            parent: None,
            "Service:ReceiveGranted",
            submission = %started.id,
        ));
        let receiving = async move {
            let received = Arc::new(AtomicU64::new(0));
            let counter = received.clone();
            let copy = async {
                service
                    .transfers
                    .process(SendObject {
                        location,
                        to: platform.store,
                        path: incoming_path(started.id),
                        moved: Arc::new(move |bytes| {
                            counter.fetch_add(bytes, Ordering::Relaxed);
                        }),
                    })
                    .await
                    .map_err(Error::from)
            };
            if let Err(error) = service.receive(&started, received, copy).await {
                tracing::warn!(%error, submission = %started.id, "a granted file was not received");
            }
        };
        tokio::spawn(receiving.instrument(span));
        Ok(submission)
    }
}

/// Start a browser upload of `size_bytes` for `episode`; the bytes follow
/// through [`SubmissionService::receive_upload`]. `InvalidInput` for 0
/// bytes, [`Error::TooLarge`] over [`MAX_UPLOAD_BYTES`],
/// [`Error::NotConfigured`], `NotFound` for an unknown episode,
/// [`Error::EpisodeBusy`].
pub struct BeginUpload {
    pub guard: ManageGuard,
    pub episode: EpisodeId,
    pub size_bytes: u64,
}

impl Processor<BeginUpload> for SubmissionService {
    type Output = SubmissionEntity;
    type Error = Error;

    #[tracing::instrument(name = "Service:BeginUpload", skip_all, err, fields(identity = %input.guard.subject().caller.subject()))]
    async fn process(&self, input: BeginUpload) -> Result<SubmissionEntity, Error> {
        let member = member_of(&input.guard)?;
        if input.size_bytes == 0 {
            return Err(base::Error::InvalidInput.into());
        }
        if input.size_bytes > MAX_UPLOAD_BYTES {
            return Err(Error::TooLarge);
        }
        self.bucket.platform().await?;
        self.insert(
            input.episode,
            member,
            SubmissionSource::Upload,
            String::new(),
            input.size_bytes,
        )
        .await
    }
}

/// Submission `id`; `NotFound` without it.
pub struct GetSubmission {
    pub guard: ManageGuard,
    pub id: Uuid,
}

impl Processor<GetSubmission> for SubmissionService {
    type Output = SubmissionRow;
    type Error = Error;

    #[tracing::instrument(name = "Service:GetSubmission", skip_all, err, fields(identity = %input.guard.subject().caller.subject()))]
    async fn process(&self, input: GetSubmission) -> Result<SubmissionRow, Error> {
        self.find_row(input.id).await
    }
}

/// The newest 100 submissions, and whether the agent is connected.
pub struct ListSubmissions {
    pub guard: ManageGuard,
}

impl Processor<ListSubmissions> for SubmissionService {
    type Output = (Vec<SubmissionRow>, bool);
    type Error = Error;

    #[tracing::instrument(name = "Service:ListSubmissions", skip_all, err, fields(identity = %input.guard.subject().caller.subject()))]
    async fn process(&self, input: ListSubmissions) -> Result<Self::Output, Error> {
        let rows = self
            .db
            .process(ListSubmissionRows { limit: LIST_LIMIT })
            .await?;
        let online = self.process(AgentOnline).await?;
        Ok((rows, online))
    }
}

/// Forget a refused or failed submission; `NotFound` for any other.
pub struct DismissSubmission {
    pub guard: ManageGuard,
    pub id: Uuid,
}

impl Processor<DismissSubmission> for SubmissionService {
    type Output = ();
    type Error = Error;

    #[tracing::instrument(name = "Service:DismissSubmission", skip_all, err, fields(identity = %input.guard.subject().caller.subject()))]
    async fn process(&self, input: DismissSubmission) -> Result<(), Error> {
        for state in [SubmissionState::Refused, SubmissionState::Failed] {
            if self
                .db
                .process(DeleteSubmission {
                    id: input.id,
                    state,
                })
                .await?
            {
                return Ok(());
            }
        }
        Err(base::Error::NotFound.into())
    }
}

/// Whether the agent asked for a submission in the last 30 seconds.
pub struct AgentOnline;

impl Processor<AgentOnline> for SubmissionService {
    type Output = bool;
    type Error = Error;

    #[tracing::instrument(name = "Service:AgentOnline", skip_all, err)]
    async fn process(&self, _: AgentOnline) -> Result<bool, Error> {
        Ok(self
            .redis
            .process(AGENT_SEEN.get(AGENT_KEY))
            .await?
            .is_some())
    }
}

/// Fail the submissions being received that the server last reported on
/// before `before`, at most a batch of them.
#[derive(Debug, Clone, Copy)]
pub struct EndLostReceives {
    pub before: SystemTime,
}

impl Processor<EndLostReceives> for SubmissionService {
    type Output = ();
    type Error = Error;

    #[tracing::instrument(name = "Service:EndLostReceives", skip_all, err)]
    async fn process(&self, input: EndLostReceives) -> Result<(), Error> {
        let lost = self
            .db
            .process(ListLostReceives {
                before: utc(input.before),
                limit: LOST_BATCH,
            })
            .await?;
        for submission in lost {
            tracing::info!(submission = %submission.id, "the server stopped receiving a file");
            self.end(
                submission.id,
                SubmissionState::Failed,
                None,
                Some(Failure::ServerLost),
            )
            .await?;
        }
        Ok(())
    }
}
