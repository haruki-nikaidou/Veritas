//! The `ai_background_task.task` table: tool runs, from queued to ended.

use crate::model::job::Job;
use crate::model::{Failure, Tool};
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

/// Where a task is in its life.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TaskState {
    /// Waiting for a runner.
    Queued,
    /// Leased to a runner.
    Running,
    Succeeded,
    Failed,
    Cancelled,
}

impl TaskState {
    /// The state named `name`.
    pub fn parse(name: &str) -> Option<Self> {
        [
            Self::Queued,
            Self::Running,
            Self::Succeeded,
            Self::Failed,
            Self::Cancelled,
        ]
        .into_iter()
        .find(|state| state.as_str() == name)
    }

    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Queued => "queued",
            Self::Running => "running",
            Self::Succeeded => "succeeded",
            Self::Failed => "failed",
            Self::Cancelled => "cancelled",
        }
    }

    /// Whether the task has ended.
    pub const fn ended(self) -> bool {
        matches!(self, Self::Succeeded | Self::Failed | Self::Cancelled)
    }
}

impl Type<Postgres> for TaskState {
    fn type_info() -> PgTypeInfo {
        <&str as Type<Postgres>>::type_info()
    }

    fn compatible(ty: &PgTypeInfo) -> bool {
        <&str as Type<Postgres>>::compatible(ty)
    }
}

impl Encode<'_, Postgres> for TaskState {
    fn encode_by_ref(&self, buf: &mut PgArgumentBuffer) -> Result<IsNull, BoxDynError> {
        <&str as Encode<Postgres>>::encode(self.as_str(), buf)
    }
}

impl<'r> Decode<'r, Postgres> for TaskState {
    fn decode(value: PgValueRef<'r>) -> Result<Self, BoxDynError> {
        let text = <&str as Decode<Postgres>>::decode(value)?;
        Self::parse(text).ok_or_else(|| format!("unknown task state {text:?}").into())
    }
}

impl Type<Postgres> for Tool {
    fn type_info() -> PgTypeInfo {
        <&str as Type<Postgres>>::type_info()
    }

    fn compatible(ty: &PgTypeInfo) -> bool {
        <&str as Type<Postgres>>::compatible(ty)
    }
}

impl Encode<'_, Postgres> for Tool {
    fn encode_by_ref(&self, buf: &mut PgArgumentBuffer) -> Result<IsNull, BoxDynError> {
        <&str as Encode<Postgres>>::encode(self.as_str(), buf)
    }
}

impl<'r> Decode<'r, Postgres> for Tool {
    fn decode(value: PgValueRef<'r>) -> Result<Self, BoxDynError> {
        let text = <&str as Decode<Postgres>>::decode(value)?;
        Self::parse(text).ok_or_else(|| format!("unknown task tool {text:?}").into())
    }
}

impl Type<Postgres> for Failure {
    fn type_info() -> PgTypeInfo {
        <&str as Type<Postgres>>::type_info()
    }

    fn compatible(ty: &PgTypeInfo) -> bool {
        <&str as Type<Postgres>>::compatible(ty)
    }
}

impl Encode<'_, Postgres> for Failure {
    fn encode_by_ref(&self, buf: &mut PgArgumentBuffer) -> Result<IsNull, BoxDynError> {
        <&str as Encode<Postgres>>::encode(self.as_str(), buf)
    }
}

impl<'r> Decode<'r, Postgres> for Failure {
    fn decode(value: PgValueRef<'r>) -> Result<Self, BoxDynError> {
        let text = <&str as Decode<Postgres>>::decode(value)?;
        Self::parse(text).ok_or_else(|| format!("unknown task failure {text:?}").into())
    }
}

/// A redeemed read grant: what the task reads under `in/<name>/`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TaskInput {
    pub name: String,
    pub scope: String,
    /// The file's key, or the directory's key prefix.
    pub base: String,
    pub directory: bool,
}

/// A file of the task's output directory.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TaskOutput {
    /// Relative to the output directory.
    pub path: String,
    pub size_bytes: u64,
}

/// A row of `ai_background_task.task`, without its `job`: only the claim
/// reads that ([`ClaimedTask`]).
///
/// `lease_id` and `lease_expires_at` are set exactly while `state` is
/// [`Running`](TaskState::Running); `ended_at` exactly once it has ended;
/// `failure` exactly when it [`Failed`](TaskState::Failed). Two queued or
/// running tasks of a member never share `output_scope` and `output_base`.
/// A task that has not ended has a job; one queued before typed jobs has
/// none and has ended.
#[derive(Debug, Clone)]
pub struct TaskEntity {
    pub id: Uuid,
    pub member_id: MemberId,
    pub tool: Tool,
    pub inputs: Json<Vec<TaskInput>>,
    pub output_scope: String,
    /// A directory prefix: empty or ending in `/`.
    pub output_base: String,
    pub label: String,
    pub state: TaskState,
    pub cancel_requested: bool,
    pub attempts: i32,
    pub lease_id: Option<Uuid>,
    /// UTC.
    pub lease_expires_at: Option<PrimitiveDateTime>,
    pub progress: String,
    pub log_tail: String,
    pub exit_code: Option<i32>,
    pub failure: Option<Failure>,
    /// Reserved while running, stored once succeeded.
    pub outputs: Json<Vec<TaskOutput>>,
    /// UTC.
    pub created_at: PrimitiveDateTime,
    /// UTC.
    pub started_at: Option<PrimitiveDateTime>,
    /// UTC.
    pub ended_at: Option<PrimitiveDateTime>,
}

impl Entity for TaskEntity {}

/// Queue a task at `at`. A queued or running task writing into the same
/// directory is a unique violation of `task_active_output`; an unknown
/// member a foreign key violation.
#[derive(Debug, Clone)]
pub struct InsertTask {
    pub id: Uuid,
    pub member: MemberId,
    /// What the task does; its tool is the task's.
    pub job: Job,
    pub inputs: Vec<TaskInput>,
    pub output_scope: String,
    pub output_base: String,
    pub label: String,
    /// UTC.
    pub at: PrimitiveDateTime,
}

impl Query for InsertTask {
    type Effect = Write<TaskEntity>;
}

impl Execute<PgSource> for InsertTask {
    type Output = TaskEntity;
    type Error = sqlx::Error;

    #[tracing::instrument(name = "SQL:InsertTask", skip_all, err)]
    async fn execute(self, conn: &mut PgConnection) -> Result<Self::Output, Self::Error> {
        sqlx::query_as!(
            TaskEntity,
            r#"INSERT INTO "ai_background_task"."task" ("id", "member_id", "tool", "job",
                   "inputs", "output_scope", "output_base", "label", "created_at")
               VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9)
               RETURNING "id", "member_id" AS "member_id: MemberId", "tool" AS "tool: Tool",
                   "inputs" AS "inputs: Json<Vec<TaskInput>>", "output_scope",
                   "output_base", "label", "state" AS "state: TaskState", "cancel_requested",
                   "attempts", "lease_id", "lease_expires_at", "progress", "log_tail",
                   "exit_code", "failure" AS "failure: Failure",
                   "outputs" AS "outputs: Json<Vec<TaskOutput>>", "created_at", "started_at",
                   "ended_at""#,
            self.id,
            self.member as MemberId,
            self.job.tool() as Tool,
            Json(&self.job) as _,
            Json(&self.inputs) as _,
            self.output_scope,
            self.output_base,
            self.label,
            self.at,
        )
        .fetch_one(conn)
        .await
    }
}

/// `member`'s task `id`.
#[derive(Debug, Clone, Copy)]
pub struct FindTask {
    pub id: Uuid,
    pub member: MemberId,
}

impl Query for FindTask {
    type Effect = Read<TaskEntity>;
}

impl Execute<PgSource> for FindTask {
    type Output = Option<TaskEntity>;
    type Error = sqlx::Error;

    #[tracing::instrument(name = "SQL:FindTask", skip_all, err)]
    async fn execute(self, conn: &mut PgConnection) -> Result<Self::Output, Self::Error> {
        sqlx::query_as!(
            TaskEntity,
            r#"SELECT "id", "member_id" AS "member_id: MemberId", "tool" AS "tool: Tool",
                   "inputs" AS "inputs: Json<Vec<TaskInput>>", "output_scope",
                   "output_base", "label", "state" AS "state: TaskState", "cancel_requested",
                   "attempts", "lease_id", "lease_expires_at", "progress", "log_tail",
                   "exit_code", "failure" AS "failure: Failure",
                   "outputs" AS "outputs: Json<Vec<TaskOutput>>", "created_at", "started_at",
                   "ended_at"
               FROM "ai_background_task"."task"
               WHERE "id" = $1 AND "member_id" = $2"#,
            self.id,
            self.member as MemberId,
        )
        .fetch_optional(conn)
        .await
    }
}

/// Task `id`, whoever's it is.
#[derive(Debug, Clone, Copy)]
pub struct FindTaskById {
    pub id: Uuid,
}

impl Query for FindTaskById {
    type Effect = Read<TaskEntity>;
}

impl Execute<PgSource> for FindTaskById {
    type Output = Option<TaskEntity>;
    type Error = sqlx::Error;

    #[tracing::instrument(name = "SQL:FindTaskById", skip_all, err)]
    async fn execute(self, conn: &mut PgConnection) -> Result<Self::Output, Self::Error> {
        sqlx::query_as!(
            TaskEntity,
            r#"SELECT "id", "member_id" AS "member_id: MemberId", "tool" AS "tool: Tool",
                   "inputs" AS "inputs: Json<Vec<TaskInput>>", "output_scope",
                   "output_base", "label", "state" AS "state: TaskState", "cancel_requested",
                   "attempts", "lease_id", "lease_expires_at", "progress", "log_tail",
                   "exit_code", "failure" AS "failure: Failure",
                   "outputs" AS "outputs: Json<Vec<TaskOutput>>", "created_at", "started_at",
                   "ended_at"
               FROM "ai_background_task"."task"
               WHERE "id" = $1"#,
            self.id,
        )
        .fetch_optional(conn)
        .await
    }
}

/// `member`'s newest tasks, at most `limit`.
#[derive(Debug, Clone, Copy)]
pub struct ListTasks {
    pub member: MemberId,
    pub limit: i64,
}

impl Query for ListTasks {
    type Effect = Read<TaskEntity>;
}

impl Execute<PgSource> for ListTasks {
    type Output = Vec<TaskEntity>;
    type Error = sqlx::Error;

    #[tracing::instrument(name = "SQL:ListTasks", skip_all, err)]
    async fn execute(self, conn: &mut PgConnection) -> Result<Self::Output, Self::Error> {
        sqlx::query_as!(
            TaskEntity,
            r#"SELECT "id", "member_id" AS "member_id: MemberId", "tool" AS "tool: Tool",
                   "inputs" AS "inputs: Json<Vec<TaskInput>>", "output_scope",
                   "output_base", "label", "state" AS "state: TaskState", "cancel_requested",
                   "attempts", "lease_id", "lease_expires_at", "progress", "log_tail",
                   "exit_code", "failure" AS "failure: Failure",
                   "outputs" AS "outputs: Json<Vec<TaskOutput>>", "created_at", "started_at",
                   "ended_at"
               FROM "ai_background_task"."task"
               WHERE "member_id" = $1
               ORDER BY "created_at" DESC
               LIMIT $2"#,
            self.member as MemberId,
            self.limit,
        )
        .fetch_all(conn)
        .await
    }
}

/// What a claim learns of the task it leased.
#[derive(Debug, Clone)]
pub struct ClaimedTask {
    pub id: Uuid,
    pub member_id: MemberId,
    pub job: Json<Job>,
    pub inputs: Json<Vec<TaskInput>>,
}

/// Lease the oldest queued task to `lease` at `at` until `expires_at`;
/// `None` when nothing is queued. Concurrent claims never take one task
/// twice.
#[derive(Debug, Clone, Copy)]
pub struct ClaimTask {
    pub lease: Uuid,
    /// UTC.
    pub at: PrimitiveDateTime,
    /// UTC.
    pub expires_at: PrimitiveDateTime,
}

impl Query for ClaimTask {
    type Effect = Write<TaskEntity>;
}

impl Execute<PgSource> for ClaimTask {
    type Output = Option<ClaimedTask>;
    type Error = sqlx::Error;

    #[tracing::instrument(name = "SQL:ClaimTask", skip_all, err)]
    async fn execute(self, conn: &mut PgConnection) -> Result<Self::Output, Self::Error> {
        sqlx::query_file_as!(
            ClaimedTask,
            "sql/claim_task.sql",
            self.lease,
            self.at,
            self.expires_at,
        )
        .fetch_optional(conn)
        .await
    }
}

/// What a report learns of the task it extended.
#[derive(Debug, Clone)]
pub struct ReportedTask {
    pub cancel_requested: bool,
    pub member_id: MemberId,
    pub output_scope: String,
    pub output_base: String,
    pub outputs: Json<Vec<TaskOutput>>,
}

/// Record the running task's progress and extend its lease to
/// `expires_at`; `None` when `lease` is no longer its.
#[derive(Debug, Clone)]
pub struct ReportTask {
    pub id: Uuid,
    pub lease: Uuid,
    pub progress: String,
    pub log_tail: String,
    /// UTC.
    pub expires_at: PrimitiveDateTime,
}

impl Query for ReportTask {
    type Effect = Write<TaskEntity>;
}

impl Execute<PgSource> for ReportTask {
    type Output = Option<ReportedTask>;
    type Error = sqlx::Error;

    #[tracing::instrument(name = "SQL:ReportTask", skip_all, err)]
    async fn execute(self, conn: &mut PgConnection) -> Result<Self::Output, Self::Error> {
        sqlx::query_as!(
            ReportedTask,
            r#"UPDATE "ai_background_task"."task"
               SET "progress" = $3, "log_tail" = $4, "lease_expires_at" = $5
               WHERE "id" = $1 AND "lease_id" = $2 AND "state" = 'running'
               RETURNING "cancel_requested", "member_id" AS "member_id: MemberId",
                   "output_scope", "output_base", "outputs" AS "outputs: Json<Vec<TaskOutput>>""#,
            self.id,
            self.lease,
            self.progress,
            self.log_tail,
            self.expires_at,
        )
        .fetch_optional(conn)
        .await
    }
}

/// Record the running task's reserved outputs; `false` when `lease` is no
/// longer its.
#[derive(Debug, Clone)]
pub struct SetTaskOutputs {
    pub id: Uuid,
    pub lease: Uuid,
    pub outputs: Vec<TaskOutput>,
}

impl Query for SetTaskOutputs {
    type Effect = Write<TaskEntity>;
}

impl Execute<PgSource> for SetTaskOutputs {
    type Output = bool;
    type Error = sqlx::Error;

    #[tracing::instrument(name = "SQL:SetTaskOutputs", skip_all, err)]
    async fn execute(self, conn: &mut PgConnection) -> Result<Self::Output, Self::Error> {
        let done = sqlx::query!(
            r#"UPDATE "ai_background_task"."task" SET "outputs" = $3
               WHERE "id" = $1 AND "lease_id" = $2 AND "state" = 'running'"#,
            self.id,
            self.lease,
            Json(&self.outputs) as _,
        )
        .execute(conn)
        .await?;
        Ok(done.rows_affected() > 0)
    }
}

/// End the running task held by `lease` as `state` at `at`, clearing the
/// lease; `None` when `lease` is no longer its.
#[derive(Debug, Clone)]
pub struct EndTask {
    pub id: Uuid,
    pub lease: Uuid,
    pub state: TaskState,
    pub exit_code: Option<i32>,
    pub failure: Option<Failure>,
    pub log_tail: String,
    pub outputs: Vec<TaskOutput>,
    /// UTC.
    pub at: PrimitiveDateTime,
}

impl Query for EndTask {
    type Effect = Write<TaskEntity>;
}

impl Execute<PgSource> for EndTask {
    type Output = Option<TaskEntity>;
    type Error = sqlx::Error;

    #[tracing::instrument(name = "SQL:EndTask", skip_all, err)]
    async fn execute(self, conn: &mut PgConnection) -> Result<Self::Output, Self::Error> {
        sqlx::query_as!(
            TaskEntity,
            r#"UPDATE "ai_background_task"."task" SET "state" = $3, "exit_code" = $4, "failure" = $5, "log_tail" = $6, "outputs" = $7, "ended_at" = $8, "lease_id" = NULL, "lease_expires_at" = NULL
               WHERE "id" = $1 AND "lease_id" = $2 AND "state" = 'running'
               RETURNING "id", "member_id" AS "member_id: MemberId", "tool" AS "tool: Tool",
                   "inputs" AS "inputs: Json<Vec<TaskInput>>", "output_scope",
                   "output_base", "label", "state" AS "state: TaskState", "cancel_requested",
                   "attempts", "lease_id", "lease_expires_at", "progress", "log_tail",
                   "exit_code", "failure" AS "failure: Failure",
                   "outputs" AS "outputs: Json<Vec<TaskOutput>>", "created_at", "started_at",
                   "ended_at""#,
            self.id,
            self.lease,
            self.state as TaskState,
            self.exit_code,
            self.failure as Option<Failure>,
            self.log_tail,
            Json(&self.outputs) as _,
            self.at,
        )
        .fetch_optional(conn)
        .await
    }
}

/// Cancel `member`'s task `id` at `at` while it is still queued; `None`
/// otherwise.
#[derive(Debug, Clone, Copy)]
pub struct CancelQueuedTask {
    pub id: Uuid,
    pub member: MemberId,
    /// UTC.
    pub at: PrimitiveDateTime,
}

impl Query for CancelQueuedTask {
    type Effect = Write<TaskEntity>;
}

impl Execute<PgSource> for CancelQueuedTask {
    type Output = Option<TaskEntity>;
    type Error = sqlx::Error;

    #[tracing::instrument(name = "SQL:CancelQueuedTask", skip_all, err)]
    async fn execute(self, conn: &mut PgConnection) -> Result<Self::Output, Self::Error> {
        sqlx::query_as!(
            TaskEntity,
            r#"UPDATE "ai_background_task"."task" SET "state" = 'cancelled', "ended_at" = $3
               WHERE "id" = $1 AND "member_id" = $2 AND "state" = 'queued'
               RETURNING "id", "member_id" AS "member_id: MemberId", "tool" AS "tool: Tool",
                   "inputs" AS "inputs: Json<Vec<TaskInput>>", "output_scope",
                   "output_base", "label", "state" AS "state: TaskState", "cancel_requested",
                   "attempts", "lease_id", "lease_expires_at", "progress", "log_tail",
                   "exit_code", "failure" AS "failure: Failure",
                   "outputs" AS "outputs: Json<Vec<TaskOutput>>", "created_at", "started_at",
                   "ended_at""#,
            self.id,
            self.member as MemberId,
            self.at,
        )
        .fetch_optional(conn)
        .await
    }
}

/// Ask the runner of `member`'s running task `id` to stop; whether it is
/// running.
#[derive(Debug, Clone, Copy)]
pub struct RequestCancel {
    pub id: Uuid,
    pub member: MemberId,
}

impl Query for RequestCancel {
    type Effect = Write<TaskEntity>;
}

impl Execute<PgSource> for RequestCancel {
    type Output = bool;
    type Error = sqlx::Error;

    #[tracing::instrument(name = "SQL:RequestCancel", skip_all, err)]
    async fn execute(self, conn: &mut PgConnection) -> Result<Self::Output, Self::Error> {
        let done = sqlx::query!(
            r#"UPDATE "ai_background_task"."task" SET "cancel_requested" = true
               WHERE "id" = $1 AND "member_id" = $2 AND "state" = 'running'"#,
            self.id,
            self.member as MemberId,
        )
        .execute(conn)
        .await?;
        Ok(done.rows_affected() > 0)
    }
}

/// The running tasks whose lease expired before `before`, oldest first; at
/// most `limit`.
#[derive(Debug, Clone, Copy)]
pub struct ListExpiredTasks {
    /// UTC.
    pub before: PrimitiveDateTime,
    pub limit: i64,
}

impl Query for ListExpiredTasks {
    type Effect = Read<TaskEntity>;
}

impl Execute<PgSource> for ListExpiredTasks {
    type Output = Vec<TaskEntity>;
    type Error = sqlx::Error;

    #[tracing::instrument(name = "SQL:ListExpiredTasks", skip_all, err)]
    async fn execute(self, conn: &mut PgConnection) -> Result<Self::Output, Self::Error> {
        sqlx::query_as!(
            TaskEntity,
            r#"SELECT "id", "member_id" AS "member_id: MemberId", "tool" AS "tool: Tool",
                   "inputs" AS "inputs: Json<Vec<TaskInput>>", "output_scope",
                   "output_base", "label", "state" AS "state: TaskState", "cancel_requested",
                   "attempts", "lease_id", "lease_expires_at", "progress", "log_tail",
                   "exit_code", "failure" AS "failure: Failure",
                   "outputs" AS "outputs: Json<Vec<TaskOutput>>", "created_at", "started_at",
                   "ended_at"
               FROM "ai_background_task"."task"
               WHERE "state" = 'running' AND "lease_expires_at" < $1
               ORDER BY "lease_expires_at"
               LIMIT $2"#,
            self.before,
            self.limit,
        )
        .fetch_all(conn)
        .await
    }
}

/// Queue the running task held by `lease` again, forgetting its lease,
/// progress and outputs; `false` when `lease` is no longer its.
#[derive(Debug, Clone, Copy)]
pub struct RequeueTask {
    pub id: Uuid,
    pub lease: Uuid,
}

impl Query for RequeueTask {
    type Effect = Write<TaskEntity>;
}

impl Execute<PgSource> for RequeueTask {
    type Output = bool;
    type Error = sqlx::Error;

    #[tracing::instrument(name = "SQL:RequeueTask", skip_all, err)]
    async fn execute(self, conn: &mut PgConnection) -> Result<Self::Output, Self::Error> {
        let done = sqlx::query!(
            r#"UPDATE "ai_background_task"."task" SET "state" = 'queued', "lease_id" = NULL, "lease_expires_at" = NULL, "progress" = '', "outputs" = '[]'
               WHERE "id" = $1 AND "lease_id" = $2 AND "state" = 'running'"#,
            self.id,
            self.lease,
        )
        .execute(conn)
        .await?;
        Ok(done.rows_affected() > 0)
    }
}

/// `member`'s queued and running tasks whose label starts with `prefix`.
#[derive(Debug, Clone)]
pub struct ListActiveByLabel {
    pub member: MemberId,
    pub prefix: String,
}

impl Query for ListActiveByLabel {
    type Effect = Read<TaskEntity>;
}

impl Execute<PgSource> for ListActiveByLabel {
    type Output = Vec<TaskEntity>;
    type Error = sqlx::Error;

    #[tracing::instrument(name = "SQL:ListActiveByLabel", skip_all, err)]
    async fn execute(self, conn: &mut PgConnection) -> Result<Self::Output, Self::Error> {
        sqlx::query_as!(
            TaskEntity,
            r#"SELECT "id", "member_id" AS "member_id: MemberId", "tool" AS "tool: Tool",
                   "inputs" AS "inputs: Json<Vec<TaskInput>>", "output_scope",
                   "output_base", "label", "state" AS "state: TaskState", "cancel_requested",
                   "attempts", "lease_id", "lease_expires_at", "progress", "log_tail",
                   "exit_code", "failure" AS "failure: Failure",
                   "outputs" AS "outputs: Json<Vec<TaskOutput>>", "created_at", "started_at",
                   "ended_at"
               FROM "ai_background_task"."task"
               WHERE "member_id" = $1 AND starts_with("label", $2) AND "state" IN ('queued', 'running')"#,
            self.member as MemberId,
            self.prefix,
        )
        .fetch_all(conn)
        .await
    }
}
