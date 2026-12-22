//! `tasks`: long tool runs on files the script hands, done by the task
//! runner.

use super::{answer, args, bare, method, no_such_method};
use ai_background_task::entities::db::task::{TaskEntity, TaskState};
use ai_background_task::error::Error as TaskError;
use ai_background_task::model::job::Job;
use ai_background_task::services::task::{CancelTask, GetTask, ListTasks, QueueTask, TaskService};
use ai_toolset::{ReadVfd, WriteVfd};
use automation_script::{HostError, HostFuture, HostObject, MethodSpec};
use kanau::processor::Processor;
use membership::entities::db::member::MemberId;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use service_storage::services::grant::Grant;
use uuid::Uuid;

#[derive(Deserialize, JsonSchema)]
struct InputArgs {
    /// The name the job calls this input by: 1 to 32 of a-z, 0-9, `_` and
    /// `-`.
    name: String,
    /// The FileVFD or DirectoryVFD the job reads.
    file: ReadVfd<Grant>,
}

#[derive(Deserialize, JsonSchema)]
struct QueueArgs {
    /// What to do. There is no command line: a field its type does not
    /// declare is refused.
    job: Job,
    /// The files the job reads.
    #[serde(default)]
    inputs: Vec<InputArgs>,
    /// An empty DirectoryVFD, where everything the job writes is stored.
    output: WriteVfd<Grant>,
}

#[derive(Deserialize, JsonSchema)]
struct IdArgs {
    /// The task's ID.
    id: String,
}

/// Where a task is in its life.
#[derive(Serialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
enum State {
    Queued,
    Running,
    Succeeded,
    Failed,
    Cancelled,
}

impl From<TaskState> for State {
    fn from(state: TaskState) -> Self {
        match state {
            TaskState::Queued => Self::Queued,
            TaskState::Running => Self::Running,
            TaskState::Succeeded => Self::Succeeded,
            TaskState::Failed => Self::Failed,
            TaskState::Cancelled => Self::Cancelled,
        }
    }
}

#[derive(Serialize, JsonSchema)]
struct QueuedTask {
    id: String,
    state: State,
}

#[derive(Serialize, JsonSchema)]
struct ListedTask {
    id: String,
    tool: &'static str,
    state: State,
    created_at: String,
}

/// A file the job wrote.
#[derive(Serialize, JsonSchema)]
struct OutputFile {
    /// Relative to the output directory.
    path: String,
    size_bytes: u64,
}

#[derive(Serialize, JsonSchema)]
struct Task {
    id: String,
    tool: &'static str,
    state: State,
    progress: String,
    /// The end of what the tool logged.
    log_tail: String,
    exit_code: Option<i32>,
    /// Why it failed.
    failure: Option<&'static str>,
    outputs: Vec<OutputFile>,
    created_at: String,
    started_at: Option<String>,
    ended_at: Option<String>,
}

#[derive(Serialize, JsonSchema)]
struct Cancelled {
    /// Whether it was queued or running.
    cancelled: bool,
}

/// The `tasks` global of one member.
pub struct TasksHost {
    tasks: TaskService,
    member: MemberId,
}

impl TasksHost {
    pub const fn new(tasks: TaskService, member: MemberId) -> Self {
        Self { tasks, member }
    }

    async fn call(&self, method: &str, arguments: Vec<Value>) -> Result<Value, HostError> {
        match method {
            "queue" => {
                let QueueArgs {
                    job,
                    inputs,
                    output,
                } = args(arguments)?;
                let task = self
                    .tasks
                    .process(QueueTask {
                        member: self.member,
                        job,
                        inputs: inputs
                            .into_iter()
                            .map(|input| (input.name, input.file.0))
                            .collect(),
                        output: output.0,
                    })
                    .await
                    .map_err(thrown)?;
                answer(QueuedTask {
                    id: task.id.to_string(),
                    state: task.state.into(),
                })
            }
            "get" => {
                let IdArgs { id } = args(arguments)?;
                let task = self
                    .tasks
                    .process(GetTask {
                        member: self.member,
                        id: task_id(&id)?,
                    })
                    .await
                    .map_err(thrown)?;
                answer(detail(task))
            }
            "list" => {
                let tasks = self
                    .tasks
                    .process(ListTasks {
                        member: self.member,
                    })
                    .await
                    .map_err(thrown)?;
                let listed: Vec<ListedTask> = tasks
                    .into_iter()
                    .map(|task| ListedTask {
                        id: task.id.to_string(),
                        tool: task.tool.as_str(),
                        state: task.state.into(),
                        created_at: base::ai::rfc3339(task.created_at),
                    })
                    .collect();
                answer(listed)
            }
            "cancel" => {
                let IdArgs { id } = args(arguments)?;
                let cancelled = self
                    .tasks
                    .process(CancelTask {
                        member: self.member,
                        id: task_id(&id)?,
                    })
                    .await
                    .map_err(thrown)?;
                answer(Cancelled { cancelled })
            }
            other => Err(no_such_method(other)),
        }
    }
}

/// A task's failure as the script sees it; an internal one without its
/// reason.
fn thrown(error: TaskError) -> HostError {
    match error {
        TaskError::Internal(base::Error::InvalidInput) => HostError::new(
            "invalid task: at most 8 inputs with distinct names of a-z 0-9 _ -, and an output \
             DirectoryVFD",
        ),
        TaskError::Internal(base::Error::NotFound) => HostError::new("no such task"),
        TaskError::Internal(base::Error::PermissionsDenied) => {
            HostError::new("a file belongs to another member")
        }
        TaskError::Internal(error) => {
            tracing::warn!(%error, "a task operation failed");
            HostError::new("internal error")
        }
        other => HostError::new(other.to_string()),
    }
}

fn task_id(id: &str) -> Result<Uuid, HostError> {
    Uuid::parse_str(id).map_err(|_| HostError::new("no such task"))
}

/// `task` as `tasks.get` answers it.
fn detail(task: TaskEntity) -> Task {
    Task {
        id: task.id.to_string(),
        tool: task.tool.as_str(),
        state: task.state.into(),
        progress: task.progress,
        log_tail: task.log_tail,
        exit_code: task.exit_code,
        failure: task.failure.map(|failure| failure.sentence()),
        outputs: task
            .outputs
            .0
            .into_iter()
            .map(|output| OutputFile {
                path: output.path,
                size_bytes: output.size_bytes,
            })
            .collect(),
        created_at: base::ai::rfc3339(task.created_at),
        started_at: task.started_at.map(base::ai::rfc3339),
        ended_at: task.ended_at.map(base::ai::rfc3339),
    }
}

impl HostObject for TasksHost {
    fn name(&self) -> &'static str {
        "tasks"
    }

    fn description(&self) -> &'static str {
        "Long tool runs (ffmpeg, ffprobe, mkvmerge, mkvextract, bdinfo, and frames, which takes \
         pictures of a video) on files you hand it as VFDs, done by the task runner after your \
         reply ends. A run is a typed job, never a command line: it names its files as \
         `{input, path}` under its inputs, and what it writes is stored in the output directory. \
         There is no network."
    }

    fn methods(&self) -> Vec<MethodSpec> {
        vec![
            method::<QueueArgs, QueuedTask>(
                "queue",
                "Queue a run of `job`. Each of `inputs` is a FileVFD or DirectoryVFD under the \
                 name the job calls it by; `output` is an empty DirectoryVFD, where everything \
                 the job writes is stored, with a tool's stdout.log and stderr.log. You are told \
                 when it ends.",
            ),
            method::<IdArgs, Task>("get", "Task `id`."),
            bare::<Vec<ListedTask>>("list", "The newest 50 tasks."),
            method::<IdArgs, Cancelled>(
                "cancel",
                "Cancel task `id`: a queued one at once, a running one within seconds.",
            ),
        ]
    }

    fn call<'a>(&'a self, method: &'a str, args: Vec<Value>) -> HostFuture<'a> {
        Box::pin(self.call(method, args))
    }
}
