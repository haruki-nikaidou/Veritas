//! The runner's side of [`TaskService`]: claiming a task, reporting on it,
//! reserving its outputs and finishing it. Every operation takes a
//! [`RunnerGuard`]; a lease that is no longer the runner's is
//! [`Error::LeaseLost`].

use crate::entities::db::task::{
    ClaimTask, EndTask, FindTaskById, ReportTask, SetTaskOutputs, TaskEntity, TaskOutput, TaskState,
};
use crate::entities::redis::runner::{RUNNER_KEY, RUNNER_SEEN, RunnerSeen};
use crate::error::Error;
use crate::model::job::Job;
use crate::model::{Failure, LEASE, MAX_LOG_TAIL_BYTES, MAX_OUTPUTS, MAX_PROGRESS_CHARS};
use crate::services::RunnerGuard;
use crate::services::now_utc;
use crate::services::task::TaskService;
use kanau::processor::Processor;
use service_storage::services::transfer::{
    ConfirmUpload, LocateObjects, Located, Location, ReleaseUpload, RenewUploads, ReserveUpload,
};
use time::PrimitiveDateTime;
use uuid::Uuid;

/// A task leased to the runner, with where its inputs are.
#[derive(Debug, Clone)]
pub struct TaskOrder {
    pub id: Uuid,
    pub lease: Uuid,
    pub job: Job,
    /// Each input's name and its objects, `rel` relative to `in/<name>/`.
    pub inputs: Vec<(String, Vec<Located>)>,
}

/// How a runner says a task ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Outcome {
    /// The tool exited with 0 and every output is uploaded.
    Succeeded,
    Failed {
        failure: Failure,
        exit_code: Option<i32>,
    },
    /// The member cancelled it.
    Cancelled,
}

/// The end of a lease, from now.
fn lease_end() -> PrimitiveDateTime {
    now_utc().saturating_add(time::Duration::seconds(
        i64::try_from(LEASE.as_secs()).unwrap_or(i64::MAX),
    ))
}

/// `text` cut to its first `max` characters.
fn first_chars(text: String, max: usize) -> String {
    match text.char_indices().nth(max) {
        Some((cut, _)) => text.get(..cut).unwrap_or_default().to_owned(),
        None => text,
    }
}

/// `text` cut to its last `max` bytes, on a character boundary.
pub(crate) fn last_bytes(text: String, max: usize) -> String {
    let Some(mut start) = text.len().checked_sub(max) else {
        return text;
    };
    while !text.is_char_boundary(start) {
        start = start.saturating_add(1);
    }
    text.get(start..).unwrap_or_default().to_owned()
}

impl TaskService {
    /// End `task`, held by `lease`, as `state`; tell its end. An end that
    /// was already recorded (a retried call) is told again.
    #[allow(clippy::too_many_arguments)]
    pub(crate) async fn end(
        &self,
        task: Uuid,
        lease: Uuid,
        state: TaskState,
        failure: Option<Failure>,
        exit_code: Option<i32>,
        log_tail: String,
        outputs: Vec<TaskOutput>,
    ) -> Result<(), Error> {
        let ended = self
            .db
            .process(EndTask {
                id: task,
                lease,
                state,
                exit_code,
                failure,
                log_tail: last_bytes(log_tail, MAX_LOG_TAIL_BYTES),
                outputs,
                at: now_utc(),
            })
            .await?;
        if let Some(ended) = ended {
            return self.report_end(&ended).await;
        }
        match self.db.process(FindTaskById { id: task }).await? {
            Some(found) if found.state.ended() => self.report_end(&found).await,
            _ => Err(Error::LeaseLost),
        }
    }

    /// Mark the runner as connected. A failure is logged: the call goes on.
    async fn mark_runner_seen(&self) {
        if let Err(error) = self
            .redis
            .process(RUNNER_SEEN.put(RUNNER_KEY, RunnerSeen))
            .await
        {
            tracing::warn!(%error, "a runner's call was not noted");
        }
    }

    /// The running task `id` held by `lease`.
    async fn held(&self, id: Uuid, lease: Uuid) -> Result<TaskEntity, Error> {
        match self.db.process(FindTaskById { id }).await? {
            Some(task) if task.state == TaskState::Running && task.lease_id == Some(lease) => {
                Ok(task)
            }
            _ => Err(Error::LeaseLost),
        }
    }
}

/// Lease the oldest queued task to the runner and say where its inputs
/// are; `None` when nothing is queued. A task whose inputs are gone fails
/// at once and `None` is answered.
pub struct Claim {
    pub guard: RunnerGuard,
    pub version: String,
}

impl Processor<Claim> for TaskService {
    type Output = Option<TaskOrder>;
    type Error = Error;

    #[tracing::instrument(name = "Service:Claim", skip_all, err, fields(identity = %input.guard.subject().caller.subject(), runner_version = %input.version, task = tracing::field::Empty))]
    async fn process(&self, input: Claim) -> Result<Option<TaskOrder>, Error> {
        self.mark_runner_seen().await;
        let lease = Uuid::now_v7();
        let Some(task) = self
            .db
            .process(ClaimTask {
                lease,
                at: now_utc(),
                expires_at: lease_end(),
            })
            .await?
        else {
            return Ok(None);
        };
        tracing::Span::current().record("task", tracing::field::display(task.id));
        let mut inputs = Vec::with_capacity(task.inputs.len());
        for input in task.inputs.iter() {
            let located = self
                .transfers
                .process(LocateObjects {
                    location: Location {
                        member: task.member_id,
                        scope: input.scope.clone(),
                        base: input.base.clone(),
                        directory: input.directory,
                    },
                })
                .await;
            match located {
                Ok(objects) => inputs.push((input.name.clone(), objects)),
                Err(error) => {
                    tracing::warn!(%error, task = %task.id, "an input of a task is gone");
                    self.end(
                        task.id,
                        lease,
                        TaskState::Failed,
                        Some(Failure::Input),
                        None,
                        String::new(),
                        Vec::new(),
                    )
                    .await?;
                    return Ok(None);
                }
            }
        }
        Ok(Some(TaskOrder {
            id: task.id,
            lease,
            job: task.job.0,
            inputs,
        }))
    }
}

/// Record the progress of a held task and extend its lease; whether the
/// member asked to cancel it.
pub struct Report {
    pub guard: RunnerGuard,
    pub task: Uuid,
    pub lease: Uuid,
    pub progress: String,
    pub log_tail: String,
}

impl Processor<Report> for TaskService {
    type Output = bool;
    type Error = Error;

    #[tracing::instrument(name = "Service:Report", skip_all, err, fields(identity = %input.guard.subject().caller.subject(), task = %input.task))]
    async fn process(&self, input: Report) -> Result<bool, Error> {
        // A runner claims nothing while it runs a task.
        self.mark_runner_seen().await;
        let reported = self
            .db
            .process(ReportTask {
                id: input.task,
                lease: input.lease,
                progress: first_chars(input.progress, MAX_PROGRESS_CHARS),
                log_tail: last_bytes(input.log_tail, MAX_LOG_TAIL_BYTES),
                expires_at: lease_end(),
            })
            .await?
            .ok_or(Error::LeaseLost)?;
        if !reported.outputs.is_empty() {
            // Uploads may take longer than the stale-upload job waits.
            self.transfers
                .process(RenewUploads {
                    location: Location {
                        member: reported.member_id,
                        scope: reported.output_scope,
                        base: reported.output_base,
                        directory: true,
                    },
                })
                .await?;
        }
        Ok(reported.cancel_requested)
    }
}

/// Reserve every output of a held task, `(path, size)` with `path`
/// relative to the output directory: all or none. Answers each path with
/// where the runner uploads it.
pub struct ReserveOutputs {
    pub guard: RunnerGuard,
    pub task: Uuid,
    pub lease: Uuid,
    pub outputs: Vec<(String, u64)>,
}

impl Processor<ReserveOutputs> for TaskService {
    type Output = Vec<(String, String)>;
    type Error = Error;

    #[tracing::instrument(name = "Service:ReserveOutputs", skip_all, err, fields(identity = %input.guard.subject().caller.subject(), task = %input.task))]
    async fn process(&self, input: ReserveOutputs) -> Result<Vec<(String, String)>, Error> {
        if input.outputs.len() > MAX_OUTPUTS {
            return Err(base::Error::InvalidInput.into());
        }
        let task = self.held(input.task, input.lease).await?;
        let location = Self::output_location(&task);
        let mut reserved = Vec::with_capacity(input.outputs.len());
        let mut failure = None;
        for (path, size_bytes) in &input.outputs {
            let reservation = self
                .transfers
                .process(ReserveUpload {
                    location: location.clone(),
                    rel: path.clone(),
                    size_bytes: *size_bytes,
                })
                .await;
            match reservation {
                Ok(reservation) => reserved.push((path.clone(), reservation.bucket_path)),
                Err(error) => {
                    failure = Some(Error::from(error));
                    break;
                }
            }
        }
        let recorded = match failure {
            Some(_) => false,
            None => {
                self.db
                    .process(SetTaskOutputs {
                        id: task.id,
                        lease: input.lease,
                        outputs: input
                            .outputs
                            .iter()
                            .map(|(path, size_bytes)| TaskOutput {
                                path: path.clone(),
                                size_bytes: *size_bytes,
                            })
                            .collect(),
                    })
                    .await?
            }
        };
        if recorded {
            return Ok(reserved);
        }
        for (path, _) in &reserved {
            let released = self
                .transfers
                .process(ReleaseUpload {
                    location: location.clone(),
                    rel: path.clone(),
                })
                .await;
            if let Err(error) = released {
                tracing::warn!(%error, task = %task.id, "a reserved output stays charged");
            }
        }
        Err(failure.unwrap_or(Error::LeaseLost))
    }
}

/// End a held task as `outcome`. A success whose outputs are not all in the
/// bucket with their reserved sizes ends as failed; whatever does not
/// succeed keeps no output.
pub struct Finish {
    pub guard: RunnerGuard,
    pub task: Uuid,
    pub lease: Uuid,
    pub outcome: Outcome,
    pub log_tail: String,
}

impl Processor<Finish> for TaskService {
    type Output = ();
    type Error = Error;

    #[tracing::instrument(name = "Service:Finish", skip_all, err, fields(identity = %input.guard.subject().caller.subject(), task = %input.task))]
    async fn process(&self, input: Finish) -> Result<(), Error> {
        self.mark_runner_seen().await;
        let Finish {
            task: id,
            lease,
            mut outcome,
            log_tail,
            ..
        } = input;
        let task = match self.db.process(FindTaskById { id }).await? {
            Some(task) if task.state == TaskState::Running && task.lease_id == Some(lease) => task,
            // A retried call whose answer was lost: tell the end again.
            Some(task) if task.state.ended() => return self.report_end(&task).await,
            _ => return Err(Error::LeaseLost),
        };
        if outcome == Outcome::Succeeded {
            let location = Self::output_location(&task);
            for output in task.outputs.iter() {
                let confirmed = self
                    .transfers
                    .process(ConfirmUpload {
                        location: location.clone(),
                        rel: output.path.clone(),
                    })
                    .await;
                if let Err(error) = confirmed {
                    tracing::warn!(%error, task = %id, "an output of a task is not stored");
                    outcome = Outcome::Failed {
                        failure: Failure::OutputUpload,
                        exit_code: None,
                    };
                    break;
                }
            }
        }
        let (state, failure, exit_code, outputs) = match outcome {
            Outcome::Succeeded => (TaskState::Succeeded, None, Some(0), task.outputs.0.clone()),
            Outcome::Failed { failure, exit_code } => {
                self.release_outputs(&task).await;
                (TaskState::Failed, Some(failure), exit_code, Vec::new())
            }
            Outcome::Cancelled => {
                self.release_outputs(&task).await;
                (TaskState::Cancelled, None, None, Vec::new())
            }
        };
        // The end may start a turn at once, which asks whether a runner is
        // connected, and the steps above can outlast the first mark.
        self.mark_runner_seen().await;
        self.end(id, lease, state, failure, exit_code, log_tail, outputs)
            .await
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn text_is_cut_on_character_boundaries() {
        assert_eq!(first_chars("日本語".into(), 2), "日本");
        assert_eq!(first_chars("ab".into(), 5), "ab");
        assert_eq!(last_bytes("ab日".into(), 4), "b日");
        assert_eq!(last_bytes("ab日".into(), 2), "");
        assert_eq!(last_bytes("ab".into(), 5), "ab");
    }
}
