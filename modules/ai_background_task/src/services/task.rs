//! `TaskService`: queuing, reading and cancelling a member's tasks, and
//! telling the end of each through `service_storage`'s `WorkEnded`.

use crate::entities::db::task::{
    CancelQueuedTask, FindTask, InsertTask, ListActiveByLabel, ListTasks as ListTaskRows,
    RequestCancel, TaskEntity, TaskInput, TaskState,
};
use crate::entities::redis::runner::{RUNNER_KEY, RUNNER_SEEN};
use crate::error::Error;
use crate::model::{MAX_ARGUMENT_BYTES, MAX_ARGUMENTS, MAX_INPUTS, Tool, is_input_name};
use crate::services::now_utc;
use base::entities::redis::RedisDb;
use kanau::processor::Processor;
use membership::entities::db::member::MemberId;
use service_storage::services::grant::{
    GrantAccess, GrantService, RedeemGrant, Redeemed, ReportWorkEnded,
};
use service_storage::services::transfer::{
    LocateObjects, Location, ReleaseUpload, TransferService,
};
use std::collections::HashSet;
use uuid::Uuid;
use wakuwaku::entity::sqlx::backend::PgSource;
use wakuwaku::entity::{Db, ReadWrite};

/// The tasks [`ListTasks`] answers.
const LIST_LIMIT: i64 = 50;

/// Queues tasks for members, and serves the runner
/// ([`runner`](super::runner)).
#[derive(Clone)]
pub struct TaskService {
    pub(super) db: Db<PgSource, ReadWrite>,
    pub(super) redis: RedisDb<ReadWrite>,
    grants: GrantService,
    pub(super) transfers: TransferService,
}

impl TaskService {
    pub const fn new(
        db: Db<PgSource, ReadWrite>,
        redis: RedisDb<ReadWrite>,
        grants: GrantService,
        transfers: TransferService,
    ) -> Self {
        Self {
            db,
            redis,
            grants,
            transfers,
        }
    }

    /// The task table, for the hooks.
    pub(crate) const fn db(&self) -> &Db<PgSource, ReadWrite> {
        &self.db
    }

    /// Tell whoever's label the task carries that it ended.
    pub(crate) async fn report_end(&self, task: &TaskEntity) -> Result<(), Error> {
        let text = end_text(task);
        self.grants
            .process(ReportWorkEnded {
                member: task.member_id,
                label: task.label.clone(),
                work_id: task.id,
                source: "ai_background_task",
                succeeded: task.state == TaskState::Succeeded,
                text,
            })
            .await?;
        Ok(())
    }

    /// The task's output directory.
    pub(crate) fn output_location(task: &TaskEntity) -> Location {
        Location {
            member: task.member_id,
            scope: task.output_scope.clone(),
            base: task.output_base.clone(),
            directory: true,
        }
    }

    /// Delete the task's reserved or stored outputs; failures are logged.
    pub(crate) async fn release_outputs(&self, task: &TaskEntity) {
        let location = Self::output_location(task);
        for output in task.outputs.iter() {
            let released = self
                .transfers
                .process(ReleaseUpload {
                    location: location.clone(),
                    rel: output.path.clone(),
                })
                .await;
            if let Err(error) = released {
                tracing::warn!(%error, task = %task.id, "an output of a task stays charged");
            }
        }
    }

    /// Redeem `token` for `access`, as `member`'s own.
    async fn redeem(
        &self,
        member: MemberId,
        token: String,
        access: GrantAccess,
    ) -> Result<Redeemed, Error> {
        let redeemed = self.grants.process(RedeemGrant { token, access }).await?;
        if redeemed.location.member != member {
            return Err(base::Error::PermissionsDenied.into());
        }
        Ok(redeemed)
    }
}

/// What the end of `task` is told as: IDs, the tool, a count and fixed
/// sentences only.
pub(crate) fn end_text(task: &TaskEntity) -> String {
    let (id, tool) = (task.id, task.tool.as_str());
    match (task.state, task.failure) {
        (TaskState::Succeeded, _) => format!(
            "Task {id} ({tool}) succeeded and stored {} files. Read its outputs with tasks.get.",
            task.outputs.len()
        ),
        (TaskState::Cancelled, _) => format!("Task {id} ({tool}) was cancelled."),
        (_, failure) => format!(
            "Task {id} ({tool}) failed: {}. Read the end of its log with tasks.get.",
            failure.map_or("it ended", |failure| failure.sentence())
        ),
    }
}

/// Whether `arguments` are within the limits a tool is given: at most
/// [`MAX_ARGUMENTS`], each at most [`MAX_ARGUMENT_BYTES`] and without NUL.
fn arguments_allowed(arguments: &[String]) -> bool {
    arguments.len() <= MAX_ARGUMENTS
        && arguments
            .iter()
            .all(|argument| argument.len() <= MAX_ARGUMENT_BYTES && !argument.contains('\0'))
}

/// Whether `inputs` are at most [`MAX_INPUTS`] of distinct input names.
fn input_names_allowed<'a>(names: impl ExactSizeIterator<Item = &'a str>) -> bool {
    if names.len() > MAX_INPUTS {
        return false;
    }
    let mut seen = HashSet::new();
    for name in names {
        if !is_input_name(name) || !seen.insert(name) {
            return false;
        }
    }
    true
}

/// Queue a run of `tool` for `member`: `inputs` are `(name, read grant)`,
/// `output` a write grant on an empty directory. `InvalidInput` for
/// arguments or inputs over the limits, a grant that is invalid
/// ([`GrantInvalid`](service_storage::error::Error::GrantInvalid)) or not
/// `member`'s (`PermissionsDenied`), an output that is a file
/// (`InvalidInput`), [`Error::OutputNotEmpty`], [`Error::OutputBusy`].
pub struct QueueTask {
    pub member: MemberId,
    pub tool: Tool,
    pub arguments: Vec<String>,
    pub inputs: Vec<(String, String)>,
    pub output: String,
}

impl Processor<QueueTask> for TaskService {
    type Output = TaskEntity;
    type Error = Error;

    #[tracing::instrument(skip_all, err)]
    async fn process(&self, input: QueueTask) -> Result<TaskEntity, Error> {
        let QueueTask {
            member,
            tool,
            arguments,
            inputs,
            output,
        } = input;
        if !arguments_allowed(&arguments)
            || !input_names_allowed(inputs.iter().map(|(name, _)| name.as_str()))
        {
            return Err(base::Error::InvalidInput.into());
        }
        let mut redeemed = Vec::with_capacity(inputs.len());
        for (name, token) in inputs {
            let location = self
                .redeem(member, token, GrantAccess::Read)
                .await?
                .location;
            redeemed.push(TaskInput {
                name,
                scope: location.scope,
                base: location.base,
                directory: location.directory,
            });
        }
        let output = self.redeem(member, output, GrantAccess::Write).await?;
        if !output.location.directory {
            return Err(base::Error::InvalidInput.into());
        }
        let present = self
            .transfers
            .process(LocateObjects {
                location: output.location.clone(),
            })
            .await?;
        if !present.is_empty() {
            return Err(Error::OutputNotEmpty);
        }
        self.db
            .process(InsertTask {
                id: Uuid::now_v7(),
                member,
                tool,
                arguments,
                inputs: redeemed,
                output_scope: output.location.scope,
                output_base: output.location.base,
                label: output.label,
                at: now_utc(),
            })
            .await
            .map_err(|error| match &error {
                sqlx::Error::Database(db) if db.is_unique_violation() => Error::OutputBusy,
                _ => error.into(),
            })
    }
}

/// `member`'s task `id`; `NotFound` for another member's.
pub struct GetTask {
    pub member: MemberId,
    pub id: Uuid,
}

impl Processor<GetTask> for TaskService {
    type Output = TaskEntity;
    type Error = Error;

    #[tracing::instrument(skip_all, err)]
    async fn process(&self, input: GetTask) -> Result<TaskEntity, Error> {
        Ok(self
            .db
            .process(FindTask {
                id: input.id,
                member: input.member,
            })
            .await?
            .ok_or(base::Error::NotFound)?)
    }
}

/// `member`'s newest 50 tasks.
pub struct ListTasks {
    pub member: MemberId,
}

impl Processor<ListTasks> for TaskService {
    type Output = Vec<TaskEntity>;
    type Error = Error;

    #[tracing::instrument(skip_all, err)]
    async fn process(&self, input: ListTasks) -> Result<Vec<TaskEntity>, Error> {
        Ok(self
            .db
            .process(ListTaskRows {
                member: input.member,
                limit: LIST_LIMIT,
            })
            .await?)
    }
}

/// Cancel `member`'s task `id`: a queued one at once, a running one at its
/// runner's next report. Whether it was queued or running.
pub struct CancelTask {
    pub member: MemberId,
    pub id: Uuid,
}

impl Processor<CancelTask> for TaskService {
    type Output = bool;
    type Error = Error;

    #[tracing::instrument(skip_all, err)]
    async fn process(&self, input: CancelTask) -> Result<bool, Error> {
        let CancelTask { member, id } = input;
        let cancelled = self
            .db
            .process(CancelQueuedTask {
                id,
                member,
                at: now_utc(),
            })
            .await?;
        if let Some(task) = cancelled {
            self.report_end(&task).await?;
            return Ok(true);
        }
        Ok(self.db.process(RequestCancel { id, member }).await?)
    }
}

/// Cancel every queued or running task of `member` whose label starts
/// with `prefix`.
pub struct CancelLabelled {
    pub member: MemberId,
    pub prefix: String,
}

impl Processor<CancelLabelled> for TaskService {
    type Output = ();
    type Error = Error;

    #[tracing::instrument(skip_all, err)]
    async fn process(&self, input: CancelLabelled) -> Result<(), Error> {
        let member = input.member;
        let tasks = self
            .db
            .process(ListActiveByLabel {
                member,
                prefix: input.prefix,
            })
            .await?;
        for task in tasks {
            self.process(CancelTask {
                member,
                id: task.id,
            })
            .await?;
        }
        Ok(())
    }
}

/// Whether a runner asked for a task in the last 30 seconds.
pub struct RunnerOnline;

impl Processor<RunnerOnline> for TaskService {
    type Output = bool;
    type Error = Error;

    #[tracing::instrument(skip_all, err)]
    async fn process(&self, _: RunnerOnline) -> Result<bool, Error> {
        Ok(self
            .redis
            .process(RUNNER_SEEN.get(RUNNER_KEY))
            .await?
            .is_some())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn arguments_stay_within_the_limits() {
        assert!(arguments_allowed(&["-i".into(), "in/a".into()]));
        assert!(!arguments_allowed(&["a\0b".into()]));
        assert!(!arguments_allowed(&["x".repeat(MAX_ARGUMENT_BYTES + 1)]));
        assert!(!arguments_allowed(&vec![String::new(); MAX_ARGUMENTS + 1]));
    }

    #[test]
    fn input_names_are_distinct_words() {
        assert!(input_names_allowed(["disc", "subs"].into_iter()));
        assert!(!input_names_allowed(["disc", "disc"].into_iter()));
        assert!(!input_names_allowed(["../x"].into_iter()));
        assert!(!input_names_allowed(
            ["a", "b", "c", "d", "e", "f", "g", "h", "i"].into_iter()
        ));
    }
}
