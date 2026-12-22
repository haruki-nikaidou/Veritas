//! The `stream.submission` table: files submitted for episodes, from their
//! arrival to their end. Every change of state is conditional on the state
//! it leaves, so two replicas never both move one submission.

use super::episode::EpisodeId;
use crate::model::{Chapter, Failure, Refusal, Track};
use membership::entities::db::member::MemberId;
use sqlx::encode::IsNull;
use sqlx::error::BoxDynError;
use sqlx::postgres::{PgArgumentBuffer, PgTypeInfo, PgValueRef};
use sqlx::types::Json;
use sqlx::{Decode, Encode, PgConnection, Postgres, Type};
use time::PrimitiveDateTime;
use uuid::Uuid;
use wakuwaku::entity::sqlx::backend::PgSource;
use wakuwaku::entity::{Entity, Execute, Query, Read, Write};

/// Where a submission is in its life.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SubmissionState {
    /// The file is being copied into the platform bucket.
    Receiving,
    /// Waits for the stream agent.
    Queued,
    /// Leased to the stream agent.
    Packaging,
    /// The episode's video.
    Ready,
    Refused,
    Failed,
}

impl SubmissionState {
    const ALL: [Self; 6] = [
        Self::Receiving,
        Self::Queued,
        Self::Packaging,
        Self::Ready,
        Self::Refused,
        Self::Failed,
    ];

    /// The state named `name`.
    pub fn parse(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|state| state.as_str() == name)
    }

    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Receiving => "receiving",
            Self::Queued => "queued",
            Self::Packaging => "packaging",
            Self::Ready => "ready",
            Self::Refused => "refused",
            Self::Failed => "failed",
        }
    }

    /// Whether the submission has ended.
    pub const fn ended(self) -> bool {
        matches!(self, Self::Ready | Self::Refused | Self::Failed)
    }

    /// Whether the submission holds its episode: being processed or ready.
    pub const fn live(self) -> bool {
        !matches!(self, Self::Refused | Self::Failed)
    }
}

/// Where a submitted file came from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SubmissionSource {
    /// Copied from a member's storage through a read grant.
    Grant,
    /// Sent from a browser.
    Upload,
}

impl SubmissionSource {
    /// The source named `name`.
    pub fn parse(name: &str) -> Option<Self> {
        [Self::Grant, Self::Upload]
            .into_iter()
            .find(|source| source.as_str() == name)
    }

    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Grant => "grant",
            Self::Upload => "upload",
        }
    }
}

/// A text column's codec for a type with `as_str` and `parse`; `what`
/// names the column in a decode error.
macro_rules! text_enum {
    ($ty:ty, $what:literal) => {
        impl Type<Postgres> for $ty {
            fn type_info() -> PgTypeInfo {
                <&str as Type<Postgres>>::type_info()
            }

            fn compatible(ty: &PgTypeInfo) -> bool {
                <&str as Type<Postgres>>::compatible(ty)
            }
        }

        impl Encode<'_, Postgres> for $ty {
            fn encode_by_ref(&self, buf: &mut PgArgumentBuffer) -> Result<IsNull, BoxDynError> {
                <&str as Encode<Postgres>>::encode(self.as_str(), buf)
            }
        }

        impl<'r> Decode<'r, Postgres> for $ty {
            fn decode(value: PgValueRef<'r>) -> Result<Self, BoxDynError> {
                let text = <&str as Decode<Postgres>>::decode(value)?;
                <$ty>::parse(text).ok_or_else(|| format!("unknown {} {text:?}", $what).into())
            }
        }
    };
}

text_enum!(SubmissionState, "submission state");
text_enum!(SubmissionSource, "submission source");
text_enum!(Refusal, "submission refusal");
text_enum!(Failure, "submission failure");

/// A row of `stream.submission`.
///
/// `lease_id` and `lease_expires_at` are set exactly while `state` is
/// [`Packaging`](SubmissionState::Packaging); `ended_at` exactly once it
/// has ended; `refusal` exactly when [`Refused`](SubmissionState::Refused),
/// `failure` exactly when [`Failed`](SubmissionState::Failed),
/// `duration_ms` exactly when [`Ready`](SubmissionState::Ready). An
/// episode has at most one submission that is not refused or failed.
#[derive(Debug, Clone)]
pub struct SubmissionEntity {
    pub id: Uuid,
    pub episode_id: EpisodeId,
    /// `None` once the member who submitted it is purged.
    pub member_id: Option<MemberId>,
    pub source: SubmissionSource,
    /// The grant's label, told the end; empty for an upload.
    pub label: String,
    pub size_bytes: i64,
    pub received_bytes: i64,
    pub state: SubmissionState,
    /// How many times the agent claimed it.
    pub attempts: i32,
    pub lease_id: Option<Uuid>,
    /// UTC.
    pub lease_expires_at: Option<PrimitiveDateTime>,
    pub progress: String,
    pub refusal: Option<Refusal>,
    pub refusal_detail: String,
    pub failure: Option<Failure>,
    pub duration_ms: Option<i64>,
    /// The video, then the audio tracks by position; empty until ready.
    pub tracks: Json<Vec<Track>>,
    pub chapters: Json<Vec<Chapter>>,
    /// UTC.
    pub created_at: PrimitiveDateTime,
    /// UTC; the last sign of life while receiving.
    pub heartbeat_at: PrimitiveDateTime,
    /// UTC.
    pub ended_at: Option<PrimitiveDateTime>,
}

impl Entity for SubmissionEntity {}

/// Start receiving a file for `episode` at `at`. An unknown episode is a
/// foreign key violation; an episode with a live submission a unique
/// violation of `submission_live`.
#[derive(Debug, Clone)]
pub struct InsertSubmission {
    pub id: Uuid,
    pub episode: EpisodeId,
    pub member: MemberId,
    pub source: SubmissionSource,
    pub label: String,
    pub size_bytes: i64,
    /// UTC.
    pub at: PrimitiveDateTime,
}

impl Query for InsertSubmission {
    type Effect = Write<SubmissionEntity>;
}

impl Execute<PgSource> for InsertSubmission {
    type Output = SubmissionEntity;
    type Error = sqlx::Error;

    #[tracing::instrument(name = "SQL:InsertSubmission", skip_all, err)]
    async fn execute(self, conn: &mut PgConnection) -> Result<Self::Output, Self::Error> {
        sqlx::query_as!(
            SubmissionEntity,
            r#"INSERT INTO "stream"."submission" ("id", "episode_id", "member_id", "source",
                   "label", "size_bytes", "created_at", "heartbeat_at")
               VALUES ($1, $2, $3, $4, $5, $6, $7, $7)
               RETURNING "id", "episode_id" AS "episode_id: EpisodeId",
                   "member_id" AS "member_id: MemberId", "source" AS "source: SubmissionSource",
                   "label", "size_bytes", "received_bytes", "state" AS "state: SubmissionState",
                   "attempts", "lease_id", "lease_expires_at", "progress",
                   "refusal" AS "refusal: Refusal", "refusal_detail",
                   "failure" AS "failure: Failure", "duration_ms",
                   "tracks" AS "tracks: Json<Vec<Track>>",
                   "chapters" AS "chapters: Json<Vec<Chapter>>", "created_at", "heartbeat_at",
                   "ended_at""#,
            self.id,
            self.episode as EpisodeId,
            self.member as MemberId,
            self.source as SubmissionSource,
            self.label,
            self.size_bytes,
            self.at,
        )
        .fetch_one(conn)
        .await
    }
}

/// Submission `id`.
#[derive(Debug, Clone, Copy)]
pub struct FindSubmission {
    pub id: Uuid,
}

impl Query for FindSubmission {
    type Effect = Read<SubmissionEntity>;
}

impl Execute<PgSource> for FindSubmission {
    type Output = Option<SubmissionEntity>;
    type Error = sqlx::Error;

    #[tracing::instrument(name = "SQL:FindSubmission", skip_all, err)]
    async fn execute(self, conn: &mut PgConnection) -> Result<Self::Output, Self::Error> {
        sqlx::query_as!(
            SubmissionEntity,
            r#"SELECT "id", "episode_id" AS "episode_id: EpisodeId",
                   "member_id" AS "member_id: MemberId", "source" AS "source: SubmissionSource",
                   "label", "size_bytes", "received_bytes", "state" AS "state: SubmissionState",
                   "attempts", "lease_id", "lease_expires_at", "progress",
                   "refusal" AS "refusal: Refusal", "refusal_detail",
                   "failure" AS "failure: Failure", "duration_ms",
                   "tracks" AS "tracks: Json<Vec<Track>>",
                   "chapters" AS "chapters: Json<Vec<Chapter>>", "created_at", "heartbeat_at",
                   "ended_at"
               FROM "stream"."submission" WHERE "id" = $1"#,
            self.id,
        )
        .fetch_optional(conn)
        .await
    }
}

/// The submission that holds `episode`: being processed or ready.
#[derive(Debug, Clone, Copy)]
pub struct FindLiveSubmission {
    pub episode: EpisodeId,
}

impl Query for FindLiveSubmission {
    type Effect = Read<SubmissionEntity>;
}

impl Execute<PgSource> for FindLiveSubmission {
    type Output = Option<SubmissionEntity>;
    type Error = sqlx::Error;

    #[tracing::instrument(name = "SQL:FindLiveSubmission", skip_all, err)]
    async fn execute(self, conn: &mut PgConnection) -> Result<Self::Output, Self::Error> {
        sqlx::query_as!(
            SubmissionEntity,
            r#"SELECT "id", "episode_id" AS "episode_id: EpisodeId",
                   "member_id" AS "member_id: MemberId", "source" AS "source: SubmissionSource",
                   "label", "size_bytes", "received_bytes", "state" AS "state: SubmissionState",
                   "attempts", "lease_id", "lease_expires_at", "progress",
                   "refusal" AS "refusal: Refusal", "refusal_detail",
                   "failure" AS "failure: Failure", "duration_ms",
                   "tracks" AS "tracks: Json<Vec<Track>>",
                   "chapters" AS "chapters: Json<Vec<Chapter>>", "created_at", "heartbeat_at",
                   "ended_at"
               FROM "stream"."submission"
               WHERE "episode_id" = $1
                   AND "state" IN ('receiving', 'queued', 'packaging', 'ready')"#,
            self.episode as EpisodeId,
        )
        .fetch_optional(conn)
        .await
    }
}

/// Record how much of a file being received the platform holds, at `at`;
/// `false` when it is no longer being received.
#[derive(Debug, Clone, Copy)]
pub struct ReportReceiving {
    pub id: Uuid,
    pub received_bytes: i64,
    /// UTC.
    pub at: PrimitiveDateTime,
}

impl Query for ReportReceiving {
    type Effect = Write<SubmissionEntity>;
}

impl Execute<PgSource> for ReportReceiving {
    type Output = bool;
    type Error = sqlx::Error;

    #[tracing::instrument(name = "SQL:ReportReceiving", skip_all, err)]
    async fn execute(self, conn: &mut PgConnection) -> Result<Self::Output, Self::Error> {
        let done = sqlx::query!(
            r#"UPDATE "stream"."submission" SET "received_bytes" = $2, "heartbeat_at" = $3
               WHERE "id" = $1 AND "state" = 'receiving'"#,
            self.id,
            self.received_bytes,
            self.at,
        )
        .execute(conn)
        .await?;
        Ok(done.rows_affected() > 0)
    }
}

/// Queue a received file for the agent; `false` when it is no longer being
/// received.
#[derive(Debug, Clone, Copy)]
pub struct QueueSubmission {
    pub id: Uuid,
    pub received_bytes: i64,
}

impl Query for QueueSubmission {
    type Effect = Write<SubmissionEntity>;
}

impl Execute<PgSource> for QueueSubmission {
    type Output = bool;
    type Error = sqlx::Error;

    #[tracing::instrument(name = "SQL:QueueSubmission", skip_all, err)]
    async fn execute(self, conn: &mut PgConnection) -> Result<Self::Output, Self::Error> {
        let done = sqlx::query!(
            r#"UPDATE "stream"."submission" SET "state" = 'queued', "received_bytes" = $2
               WHERE "id" = $1 AND "state" = 'receiving'"#,
            self.id,
            self.received_bytes,
        )
        .execute(conn)
        .await?;
        Ok(done.rows_affected() > 0)
    }
}

/// Lease the oldest queued submission to `lease` until `expires_at`;
/// `None` when nothing is queued. Concurrent claims never take one
/// submission twice.
#[derive(Debug, Clone, Copy)]
pub struct ClaimSubmission {
    pub lease: Uuid,
    /// UTC.
    pub expires_at: PrimitiveDateTime,
}

impl Query for ClaimSubmission {
    type Effect = Write<SubmissionEntity>;
}

impl Execute<PgSource> for ClaimSubmission {
    type Output = Option<SubmissionEntity>;
    type Error = sqlx::Error;

    #[tracing::instrument(name = "SQL:ClaimSubmission", skip_all, err)]
    async fn execute(self, conn: &mut PgConnection) -> Result<Self::Output, Self::Error> {
        sqlx::query_file_as!(
            SubmissionEntity,
            "sql/claim_submission.sql",
            self.lease,
            self.expires_at,
        )
        .fetch_optional(conn)
        .await
    }
}

/// Record the agent's progress on a submission it packages and extend its
/// lease to `expires_at`; `false` when `lease` is no longer its.
#[derive(Debug, Clone)]
pub struct ReportSubmission {
    pub id: Uuid,
    pub lease: Uuid,
    pub progress: String,
    /// UTC.
    pub expires_at: PrimitiveDateTime,
}

impl Query for ReportSubmission {
    type Effect = Write<SubmissionEntity>;
}

impl Execute<PgSource> for ReportSubmission {
    type Output = bool;
    type Error = sqlx::Error;

    #[tracing::instrument(name = "SQL:ReportSubmission", skip_all, err)]
    async fn execute(self, conn: &mut PgConnection) -> Result<Self::Output, Self::Error> {
        let done = sqlx::query!(
            r#"UPDATE "stream"."submission" SET "progress" = $3, "lease_expires_at" = $4
               WHERE "id" = $1 AND "lease_id" = $2 AND "state" = 'packaging'"#,
            self.id,
            self.lease,
            self.progress,
            self.expires_at,
        )
        .execute(conn)
        .await?;
        Ok(done.rows_affected() > 0)
    }
}

/// Make the submission packaged under `lease` its episode's video at `at`;
/// `None` when `lease` is no longer its.
#[derive(Debug, Clone)]
pub struct MarkReady {
    pub id: Uuid,
    pub lease: Uuid,
    pub duration_ms: i64,
    pub tracks: Vec<Track>,
    pub chapters: Vec<Chapter>,
    /// UTC.
    pub at: PrimitiveDateTime,
}

impl Query for MarkReady {
    type Effect = Write<SubmissionEntity>;
}

impl Execute<PgSource> for MarkReady {
    type Output = Option<SubmissionEntity>;
    type Error = sqlx::Error;

    #[tracing::instrument(name = "SQL:MarkReady", skip_all, err)]
    async fn execute(self, conn: &mut PgConnection) -> Result<Self::Output, Self::Error> {
        sqlx::query_as!(
            SubmissionEntity,
            r#"UPDATE "stream"."submission" SET "state" = 'ready', "duration_ms" = $3,
                   "tracks" = $4, "chapters" = $5, "ended_at" = $6, "progress" = '',
                   "lease_id" = NULL, "lease_expires_at" = NULL
               WHERE "id" = $1 AND "lease_id" = $2 AND "state" = 'packaging'
               RETURNING "id", "episode_id" AS "episode_id: EpisodeId",
                   "member_id" AS "member_id: MemberId", "source" AS "source: SubmissionSource",
                   "label", "size_bytes", "received_bytes", "state" AS "state: SubmissionState",
                   "attempts", "lease_id", "lease_expires_at", "progress",
                   "refusal" AS "refusal: Refusal", "refusal_detail",
                   "failure" AS "failure: Failure", "duration_ms",
                   "tracks" AS "tracks: Json<Vec<Track>>",
                   "chapters" AS "chapters: Json<Vec<Chapter>>", "created_at", "heartbeat_at",
                   "ended_at""#,
            self.id,
            self.lease,
            self.duration_ms,
            Json(&self.tracks) as _,
            Json(&self.chapters) as _,
            self.at,
        )
        .fetch_optional(conn)
        .await
    }
}

/// End a submission still being processed as `state` (refused or failed)
/// at `at`, clearing its lease; `None` when it had ended already.
#[derive(Debug, Clone)]
pub struct EndSubmission {
    pub id: Uuid,
    pub state: SubmissionState,
    pub refusal: Option<Refusal>,
    pub refusal_detail: String,
    pub failure: Option<Failure>,
    /// UTC.
    pub at: PrimitiveDateTime,
}

impl Query for EndSubmission {
    type Effect = Write<SubmissionEntity>;
}

impl Execute<PgSource> for EndSubmission {
    type Output = Option<SubmissionEntity>;
    type Error = sqlx::Error;

    #[tracing::instrument(name = "SQL:EndSubmission", skip_all, err)]
    async fn execute(self, conn: &mut PgConnection) -> Result<Self::Output, Self::Error> {
        sqlx::query_as!(
            SubmissionEntity,
            r#"UPDATE "stream"."submission" SET "state" = $2, "refusal" = $3,
                   "refusal_detail" = $4, "failure" = $5, "ended_at" = $6,
                   "lease_id" = NULL, "lease_expires_at" = NULL
               WHERE "id" = $1 AND "state" IN ('receiving', 'queued', 'packaging')
               RETURNING "id", "episode_id" AS "episode_id: EpisodeId",
                   "member_id" AS "member_id: MemberId", "source" AS "source: SubmissionSource",
                   "label", "size_bytes", "received_bytes", "state" AS "state: SubmissionState",
                   "attempts", "lease_id", "lease_expires_at", "progress",
                   "refusal" AS "refusal: Refusal", "refusal_detail",
                   "failure" AS "failure: Failure", "duration_ms",
                   "tracks" AS "tracks: Json<Vec<Track>>",
                   "chapters" AS "chapters: Json<Vec<Chapter>>", "created_at", "heartbeat_at",
                   "ended_at""#,
            self.id,
            self.state as SubmissionState,
            self.refusal as Option<Refusal>,
            self.refusal_detail,
            self.failure as Option<Failure>,
            self.at,
        )
        .fetch_optional(conn)
        .await
    }
}

/// Queue the submission packaged under `lease` again, forgetting its lease
/// and progress; `false` when `lease` is no longer its.
#[derive(Debug, Clone, Copy)]
pub struct RequeueSubmission {
    pub id: Uuid,
    pub lease: Uuid,
}

impl Query for RequeueSubmission {
    type Effect = Write<SubmissionEntity>;
}

impl Execute<PgSource> for RequeueSubmission {
    type Output = bool;
    type Error = sqlx::Error;

    #[tracing::instrument(name = "SQL:RequeueSubmission", skip_all, err)]
    async fn execute(self, conn: &mut PgConnection) -> Result<Self::Output, Self::Error> {
        let done = sqlx::query!(
            r#"UPDATE "stream"."submission" SET "state" = 'queued', "lease_id" = NULL,
                   "lease_expires_at" = NULL, "progress" = ''
               WHERE "id" = $1 AND "lease_id" = $2 AND "state" = 'packaging'"#,
            self.id,
            self.lease,
        )
        .execute(conn)
        .await?;
        Ok(done.rows_affected() > 0)
    }
}

/// The submissions being packaged whose lease expired before `before`,
/// oldest first; at most `limit`.
#[derive(Debug, Clone, Copy)]
pub struct ListExpiredSubmissions {
    /// UTC.
    pub before: PrimitiveDateTime,
    pub limit: i64,
}

impl Query for ListExpiredSubmissions {
    type Effect = Read<SubmissionEntity>;
}

impl Execute<PgSource> for ListExpiredSubmissions {
    type Output = Vec<SubmissionEntity>;
    type Error = sqlx::Error;

    #[tracing::instrument(name = "SQL:ListExpiredSubmissions", skip_all, err)]
    async fn execute(self, conn: &mut PgConnection) -> Result<Self::Output, Self::Error> {
        sqlx::query_as!(
            SubmissionEntity,
            r#"SELECT "id", "episode_id" AS "episode_id: EpisodeId",
                   "member_id" AS "member_id: MemberId", "source" AS "source: SubmissionSource",
                   "label", "size_bytes", "received_bytes", "state" AS "state: SubmissionState",
                   "attempts", "lease_id", "lease_expires_at", "progress",
                   "refusal" AS "refusal: Refusal", "refusal_detail",
                   "failure" AS "failure: Failure", "duration_ms",
                   "tracks" AS "tracks: Json<Vec<Track>>",
                   "chapters" AS "chapters: Json<Vec<Chapter>>", "created_at", "heartbeat_at",
                   "ended_at"
               FROM "stream"."submission"
               WHERE "state" = 'packaging' AND "lease_expires_at" < $1
               ORDER BY "lease_expires_at"
               LIMIT $2"#,
            self.before,
            self.limit,
        )
        .fetch_all(conn)
        .await
    }
}

/// The submissions being received whose last sign of life is before
/// `before`, oldest first; at most `limit`.
#[derive(Debug, Clone, Copy)]
pub struct ListLostReceives {
    /// UTC.
    pub before: PrimitiveDateTime,
    pub limit: i64,
}

impl Query for ListLostReceives {
    type Effect = Read<SubmissionEntity>;
}

impl Execute<PgSource> for ListLostReceives {
    type Output = Vec<SubmissionEntity>;
    type Error = sqlx::Error;

    #[tracing::instrument(name = "SQL:ListLostReceives", skip_all, err)]
    async fn execute(self, conn: &mut PgConnection) -> Result<Self::Output, Self::Error> {
        sqlx::query_as!(
            SubmissionEntity,
            r#"SELECT "id", "episode_id" AS "episode_id: EpisodeId",
                   "member_id" AS "member_id: MemberId", "source" AS "source: SubmissionSource",
                   "label", "size_bytes", "received_bytes", "state" AS "state: SubmissionState",
                   "attempts", "lease_id", "lease_expires_at", "progress",
                   "refusal" AS "refusal: Refusal", "refusal_detail",
                   "failure" AS "failure: Failure", "duration_ms",
                   "tracks" AS "tracks: Json<Vec<Track>>",
                   "chapters" AS "chapters: Json<Vec<Chapter>>", "created_at", "heartbeat_at",
                   "ended_at"
               FROM "stream"."submission"
               WHERE "state" = 'receiving' AND "heartbeat_at" < $1
               ORDER BY "heartbeat_at"
               LIMIT $2"#,
            self.before,
            self.limit,
        )
        .fetch_all(conn)
        .await
    }
}

/// Forget submission `id` while it is in `state`; whether it was.
#[derive(Debug, Clone, Copy)]
pub struct DeleteSubmission {
    pub id: Uuid,
    pub state: SubmissionState,
}

impl Query for DeleteSubmission {
    type Effect = Write<SubmissionEntity>;
}

impl Execute<PgSource> for DeleteSubmission {
    type Output = bool;
    type Error = sqlx::Error;

    #[tracing::instrument(name = "SQL:DeleteSubmission", skip_all, err)]
    async fn execute(self, conn: &mut PgConnection) -> Result<Self::Output, Self::Error> {
        let done = sqlx::query!(
            r#"DELETE FROM "stream"."submission" WHERE "id" = $1 AND "state" = $2"#,
            self.id,
            self.state as SubmissionState,
        )
        .execute(conn)
        .await?;
        Ok(done.rows_affected() > 0)
    }
}

/// A submission as the queue shows it, with its title and episode.
#[derive(Debug, Clone)]
pub struct SubmissionRow {
    pub id: Uuid,
    pub episode_id: EpisodeId,
    pub title_name: String,
    pub episode_number: i32,
    pub source: SubmissionSource,
    pub state: SubmissionState,
    pub size_bytes: i64,
    pub received_bytes: i64,
    pub progress: String,
    pub refusal: Option<Refusal>,
    pub refusal_detail: String,
    pub failure: Option<Failure>,
    /// UTC.
    pub created_at: PrimitiveDateTime,
}

/// The newest submissions, at most `limit`, with their title and episode.
#[derive(Debug, Clone, Copy)]
pub struct ListSubmissions {
    pub limit: i64,
}

impl Query for ListSubmissions {
    type Effect = Read<SubmissionEntity>;
}

impl Execute<PgSource> for ListSubmissions {
    type Output = Vec<SubmissionRow>;
    type Error = sqlx::Error;

    #[tracing::instrument(name = "SQL:ListSubmissions", skip_all, err)]
    async fn execute(self, conn: &mut PgConnection) -> Result<Self::Output, Self::Error> {
        sqlx::query_file_as!(SubmissionRow, "sql/list_submissions.sql", self.limit)
            .fetch_all(conn)
            .await
    }
}

/// Submission `id` as the queue shows it, with its title and episode.
#[derive(Debug, Clone, Copy)]
pub struct FindSubmissionRow {
    pub id: Uuid,
}

impl Query for FindSubmissionRow {
    type Effect = Read<SubmissionEntity>;
}

impl Execute<PgSource> for FindSubmissionRow {
    type Output = Option<SubmissionRow>;
    type Error = sqlx::Error;

    #[tracing::instrument(name = "SQL:FindSubmissionRow", skip_all, err)]
    async fn execute(self, conn: &mut PgConnection) -> Result<Self::Output, Self::Error> {
        sqlx::query_file_as!(SubmissionRow, "sql/find_submission_row.sql", self.id)
            .fetch_optional(conn)
            .await
    }
}
