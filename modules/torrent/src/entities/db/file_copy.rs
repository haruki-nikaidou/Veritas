//! The `torrent.file_copy` table: copies of a torrent's files into a
//! member's storage, from ordered to ended.

use crate::model::{CopyFailure, InfoHash};
use membership::entities::db::member::MemberId;
use serde::{Deserialize, Serialize};
use sqlx::encode::IsNull;
use sqlx::error::BoxDynError;
use sqlx::postgres::{PgArgumentBuffer, PgTypeInfo, PgValueRef};
use sqlx::types::Json;
use sqlx::{Decode, Encode, PgConnection, Postgres, Type};
use time::PrimitiveDateTime;
use uuid::Uuid;
use wakuwaku::entity::sqlx::backend::PgSource;
use wakuwaku::entity::{Entity, Execute, Query, Read, Write};

/// Where a copy is in its life.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum CopyState {
    /// The agent is uploading.
    Running,
    Succeeded,
    Failed,
}

impl CopyState {
    pub fn parse(name: &str) -> Option<Self> {
        [Self::Running, Self::Succeeded, Self::Failed]
            .into_iter()
            .find(|state| state.as_str() == name)
    }

    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Running => "running",
            Self::Succeeded => "succeeded",
            Self::Failed => "failed",
        }
    }
}

/// Why a copy failed: what the agent reported, or what the server saw.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum CopyFailureReason {
    NoStorage,
    FileMissing,
    FileChanged,
    Upload,
    /// The agent stopped reporting.
    AgentLost,
    /// The agent never took the copy.
    NotTaken,
}

impl CopyFailureReason {
    pub fn parse(name: &str) -> Option<Self> {
        [
            Self::NoStorage,
            Self::FileMissing,
            Self::FileChanged,
            Self::Upload,
            Self::AgentLost,
            Self::NotTaken,
        ]
        .into_iter()
        .find(|reason| reason.as_str() == name)
    }

    pub const fn as_str(self) -> &'static str {
        match self {
            Self::NoStorage => "no_storage",
            Self::FileMissing => "file_missing",
            Self::FileChanged => "file_changed",
            Self::Upload => "upload",
            Self::AgentLost => "agent_lost",
            Self::NotTaken => "not_taken",
        }
    }

    /// The reason as a member and a model read it.
    pub const fn sentence(self) -> &'static str {
        match self {
            Self::NoStorage => "the torrent agent has no key to the storage bucket",
            Self::FileMissing => "a file is not where qBittorrent says",
            Self::FileChanged => "a file changed or is incomplete",
            Self::Upload => "an upload failed",
            Self::AgentLost => "the torrent agent stopped copying",
            Self::NotTaken => "the torrent agent did not take the copy",
        }
    }
}

impl From<CopyFailure> for CopyFailureReason {
    fn from(failure: CopyFailure) -> Self {
        match failure {
            CopyFailure::NoStorage => Self::NoStorage,
            CopyFailure::FileMissing => Self::FileMissing,
            CopyFailure::FileChanged => Self::FileChanged,
            CopyFailure::Upload => Self::Upload,
        }
    }
}

/// `text` columns holding an enum's `as_str`.
macro_rules! text_enum {
    ($name:ident, $what:literal) => {
        impl Type<Postgres> for $name {
            fn type_info() -> PgTypeInfo {
                <&str as Type<Postgres>>::type_info()
            }

            fn compatible(ty: &PgTypeInfo) -> bool {
                <&str as Type<Postgres>>::compatible(ty)
            }
        }

        impl Encode<'_, Postgres> for $name {
            fn encode_by_ref(&self, buf: &mut PgArgumentBuffer) -> Result<IsNull, BoxDynError> {
                <&str as Encode<Postgres>>::encode(self.as_str(), buf)
            }
        }

        impl<'r> Decode<'r, Postgres> for $name {
            fn decode(value: PgValueRef<'r>) -> Result<Self, BoxDynError> {
                let text = <&str as Decode<Postgres>>::decode(value)?;
                Self::parse(text)
                    .ok_or_else(|| format!(concat!("unknown ", $what, " {:?}"), text).into())
            }
        }
    };
}

text_enum!(CopyState, "file copy state");
text_enum!(CopyFailureReason, "file copy failure");

/// A file of a copy.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CopiedFile {
    /// Its index in the torrent.
    pub index: u32,
    /// Where it is stored, under the copy's `base`.
    pub path: String,
    pub size_bytes: u64,
}

/// A row of `torrent.file_copy`.
///
/// `ended_at` is set exactly once the copy is no longer
/// [`Running`](CopyState::Running), and `failure` exactly when it
/// [`Failed`](CopyState::Failed).
#[derive(Debug, Clone)]
pub struct FileCopyEntity {
    pub id: Uuid,
    pub member_id: MemberId,
    pub info_hash: InfoHash,
    pub scope: String,
    /// A directory prefix: empty or ending in `/`.
    pub base: String,
    /// The write grant's label: who is told the end.
    pub label: String,
    pub files: Json<Vec<CopiedFile>>,
    pub state: CopyState,
    pub bytes_done: i64,
    pub bytes_total: i64,
    pub failure: Option<CopyFailureReason>,
    /// UTC.
    pub created_at: PrimitiveDateTime,
    /// UTC.
    pub renewed_at: PrimitiveDateTime,
    /// UTC.
    pub ended_at: Option<PrimitiveDateTime>,
}

impl Entity for FileCopyEntity {}

/// Record a running copy.
#[derive(Debug, Clone)]
pub struct InsertFileCopy {
    pub id: Uuid,
    pub member: MemberId,
    pub info_hash: InfoHash,
    pub scope: String,
    pub base: String,
    pub label: String,
    pub files: Vec<CopiedFile>,
    pub bytes_total: i64,
    /// UTC.
    pub at: PrimitiveDateTime,
}

impl Query for InsertFileCopy {
    type Effect = Write<FileCopyEntity>;
}

impl Execute<PgSource> for InsertFileCopy {
    type Output = ();
    type Error = sqlx::Error;

    #[tracing::instrument(name = "SQL:InsertFileCopy", skip_all, err)]
    async fn execute(self, conn: &mut PgConnection) -> Result<Self::Output, Self::Error> {
        sqlx::query!(
            r#"INSERT INTO "torrent"."file_copy" ("id", "member_id", "info_hash", "scope", "base",
                   "label", "files", "bytes_total", "created_at", "renewed_at")
               VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $9)"#,
            self.id,
            self.member as MemberId,
            self.info_hash as InfoHash,
            self.scope,
            self.base,
            self.label,
            Json(&self.files) as _,
            self.bytes_total,
            self.at,
        )
        .execute(conn)
        .await?;
        Ok(())
    }
}

/// `member`'s copy `id`.
#[derive(Debug, Clone, Copy)]
pub struct FindFileCopy {
    pub id: Uuid,
    pub member: MemberId,
}

impl Query for FindFileCopy {
    type Effect = Read<FileCopyEntity>;
}

impl Execute<PgSource> for FindFileCopy {
    type Output = Option<FileCopyEntity>;
    type Error = sqlx::Error;

    #[tracing::instrument(name = "SQL:FindFileCopy", skip_all, err)]
    async fn execute(self, conn: &mut PgConnection) -> Result<Self::Output, Self::Error> {
        sqlx::query_as!(
            FileCopyEntity,
            r#"SELECT "id", "member_id" AS "member_id: MemberId", "info_hash" AS "info_hash: InfoHash",
                   "scope", "base", "label", "files" AS "files: Json<Vec<CopiedFile>>",
                   "state" AS "state: CopyState", "bytes_done", "bytes_total",
                   "failure" AS "failure: CopyFailureReason", "created_at", "renewed_at", "ended_at"
               FROM "torrent"."file_copy"
               WHERE "id" = $1 AND "member_id" = $2"#,
            self.id,
            self.member as MemberId,
        )
        .fetch_optional(conn)
        .await
    }
}

/// Copy `id`, while it runs.
#[derive(Debug, Clone, Copy)]
pub struct FindRunningCopy {
    pub id: Uuid,
}

impl Query for FindRunningCopy {
    type Effect = Read<FileCopyEntity>;
}

impl Execute<PgSource> for FindRunningCopy {
    type Output = Option<FileCopyEntity>;
    type Error = sqlx::Error;

    #[tracing::instrument(name = "SQL:FindRunningCopy", skip_all, err)]
    async fn execute(self, conn: &mut PgConnection) -> Result<Self::Output, Self::Error> {
        sqlx::query_as!(
            FileCopyEntity,
            r#"SELECT "id", "member_id" AS "member_id: MemberId", "info_hash" AS "info_hash: InfoHash",
                   "scope", "base", "label", "files" AS "files: Json<Vec<CopiedFile>>",
                   "state" AS "state: CopyState", "bytes_done", "bytes_total",
                   "failure" AS "failure: CopyFailureReason", "created_at", "renewed_at", "ended_at"
               FROM "torrent"."file_copy"
               WHERE "id" = $1 AND "state" = 'running'"#,
            self.id,
        )
        .fetch_optional(conn)
        .await
    }
}

/// The bytes running copy `id` uploaded; its `renewed_at`, `None` when it
/// is not running.
#[derive(Debug, Clone, Copy)]
pub struct ReportFileCopy {
    pub id: Uuid,
    pub bytes_done: i64,
}

impl Query for ReportFileCopy {
    type Effect = Write<FileCopyEntity>;
}

impl Execute<PgSource> for ReportFileCopy {
    type Output = Option<PrimitiveDateTime>;
    type Error = sqlx::Error;

    #[tracing::instrument(name = "SQL:ReportFileCopy", skip_all, err)]
    async fn execute(self, conn: &mut PgConnection) -> Result<Self::Output, Self::Error> {
        sqlx::query_scalar!(
            r#"UPDATE "torrent"."file_copy" SET "bytes_done" = $2
               WHERE "id" = $1 AND "state" = 'running'
               RETURNING "renewed_at""#,
            self.id,
            self.bytes_done,
        )
        .fetch_optional(conn)
        .await
    }
}

/// Note that the agent reported on copy `id` at `at`.
#[derive(Debug, Clone, Copy)]
pub struct RenewFileCopy {
    pub id: Uuid,
    /// UTC.
    pub at: PrimitiveDateTime,
}

impl Query for RenewFileCopy {
    type Effect = Write<FileCopyEntity>;
}

impl Execute<PgSource> for RenewFileCopy {
    type Output = ();
    type Error = sqlx::Error;

    #[tracing::instrument(name = "SQL:RenewFileCopy", skip_all, err)]
    async fn execute(self, conn: &mut PgConnection) -> Result<Self::Output, Self::Error> {
        sqlx::query!(
            r#"UPDATE "torrent"."file_copy" SET "renewed_at" = $2 WHERE "id" = $1"#,
            self.id,
            self.at,
        )
        .execute(conn)
        .await?;
        Ok(())
    }
}

/// End running copy `id` at `at`; the ended row, `None` when it had ended
/// already.
#[derive(Debug, Clone, Copy)]
pub struct EndFileCopy {
    pub id: Uuid,
    /// [`Succeeded`](CopyState::Succeeded) or [`Failed`](CopyState::Failed).
    pub state: CopyState,
    /// Set exactly when `state` is failed.
    pub failure: Option<CopyFailureReason>,
    /// UTC.
    pub at: PrimitiveDateTime,
}

impl Query for EndFileCopy {
    type Effect = Write<FileCopyEntity>;
}

impl Execute<PgSource> for EndFileCopy {
    type Output = Option<FileCopyEntity>;
    type Error = sqlx::Error;

    #[tracing::instrument(name = "SQL:EndFileCopy", skip_all, err)]
    async fn execute(self, conn: &mut PgConnection) -> Result<Self::Output, Self::Error> {
        sqlx::query_as!(
            FileCopyEntity,
            r#"UPDATE "torrent"."file_copy" SET "state" = $2, "failure" = $3, "ended_at" = $4
               WHERE "id" = $1 AND "state" = 'running'
               RETURNING "id", "member_id" AS "member_id: MemberId",
                   "info_hash" AS "info_hash: InfoHash", "scope", "base", "label",
                   "files" AS "files: Json<Vec<CopiedFile>>", "state" AS "state: CopyState",
                   "bytes_done", "bytes_total", "failure" AS "failure: CopyFailureReason",
                   "created_at", "renewed_at", "ended_at""#,
            self.id,
            self.state as CopyState,
            self.failure as Option<CopyFailureReason>,
            self.at,
        )
        .fetch_optional(conn)
        .await
    }
}

/// Running copies the agent last reported on before `before`, oldest first.
#[derive(Debug, Clone, Copy)]
pub struct ListLostCopies {
    /// UTC.
    pub before: PrimitiveDateTime,
    pub limit: i64,
}

impl Query for ListLostCopies {
    type Effect = Read<FileCopyEntity>;
}

impl Execute<PgSource> for ListLostCopies {
    type Output = Vec<FileCopyEntity>;
    type Error = sqlx::Error;

    #[tracing::instrument(name = "SQL:ListLostCopies", skip_all, err)]
    async fn execute(self, conn: &mut PgConnection) -> Result<Self::Output, Self::Error> {
        sqlx::query_as!(
            FileCopyEntity,
            r#"SELECT "id", "member_id" AS "member_id: MemberId", "info_hash" AS "info_hash: InfoHash",
                   "scope", "base", "label", "files" AS "files: Json<Vec<CopiedFile>>",
                   "state" AS "state: CopyState", "bytes_done", "bytes_total",
                   "failure" AS "failure: CopyFailureReason", "created_at", "renewed_at", "ended_at"
               FROM "torrent"."file_copy"
               WHERE "state" = 'running' AND "renewed_at" < $1
               ORDER BY "renewed_at" LIMIT $2"#,
            self.before,
            self.limit,
        )
        .fetch_all(conn)
        .await
    }
}
