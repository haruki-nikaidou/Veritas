//! `tasks`: long tool runs on granted files, done by the task runner.

use super::{args, bare, method, no_such_method};
use ai_background_task::entities::db::task::TaskEntity;
use ai_background_task::error::Error as TaskError;
use ai_background_task::model::Tool;
use ai_background_task::services::task::{CancelTask, GetTask, ListTasks, QueueTask, TaskService};
use automation_script::{HostError, HostFuture, HostObject, MethodSpec};
use kanau::processor::Processor;
use membership::entities::db::member::MemberId;
use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::{Value, json};
use uuid::Uuid;

#[derive(Deserialize, JsonSchema)]
struct InputArgs {
    /// The input's directory under `in/`: 1 to 32 of a-z, 0-9, `_` and `-`.
    name: String,
    /// A read grant from files.grant.
    grant: String,
}

#[derive(Deserialize, JsonSchema)]
struct QueueArgs {
    /// `ffmpeg`, `ffprobe`, `mkvmerge`, `mkvextract` or `bdinfo`.
    tool: String,
    /// The tool's arguments; paths are relative to the task's directory
    /// (`in/<name>/…`, `out/…`).
    arguments: Vec<String>,
    #[serde(default)]
    inputs: Vec<InputArgs>,
    /// A write grant from files.grant on an empty directory.
    output: String,
}

#[derive(Deserialize, JsonSchema)]
struct IdArgs {
    /// The task's ID.
    id: String,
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
                    tool,
                    arguments,
                    inputs,
                    output,
                } = args(arguments)?;
                let tool = Tool::parse(&tool).ok_or_else(|| {
                    HostError::new(
                        "no such tool: use ffmpeg, ffprobe, mkvmerge, mkvextract or bdinfo",
                    )
                })?;
                let task = self
                    .tasks
                    .process(QueueTask {
                        member: self.member,
                        tool,
                        arguments,
                        inputs: inputs
                            .into_iter()
                            .map(|input| (input.name, input.grant))
                            .collect(),
                        output,
                    })
                    .await
                    .map_err(thrown)?;
                Ok(json!({ "id": task.id.to_string(), "state": task.state.as_str() }))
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
                Ok(detail(task))
            }
            "list" => {
                let tasks = self
                    .tasks
                    .process(ListTasks {
                        member: self.member,
                    })
                    .await
                    .map_err(thrown)?;
                Ok(Value::Array(
                    tasks
                        .into_iter()
                        .map(|task| {
                            json!({
                                "id": task.id.to_string(),
                                "tool": task.tool.as_str(),
                                "state": task.state.as_str(),
                                "created_at": base::ai::rfc3339(task.created_at),
                            })
                        })
                        .collect(),
                ))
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
                Ok(json!({ "cancelled": cancelled }))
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
            "invalid task: at most 256 arguments of 4096 bytes, 8 inputs with distinct names \
             of a-z 0-9 _ -, and an output grant on a directory",
        ),
        TaskError::Internal(base::Error::NotFound) => HostError::new("no such task"),
        TaskError::Internal(base::Error::PermissionsDenied) => {
            HostError::new("a grant belongs to another member")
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
fn detail(task: TaskEntity) -> Value {
    json!({
        "id": task.id.to_string(),
        "tool": task.tool.as_str(),
        "state": task.state.as_str(),
        "progress": task.progress,
        "log_tail": task.log_tail,
        "exit_code": task.exit_code,
        "failure": task.failure.map(|failure| failure.sentence()),
        "outputs": task
            .outputs
            .iter()
            .map(|output| json!({ "path": output.path, "size_bytes": output.size_bytes }))
            .collect::<Vec<_>>(),
        "created_at": base::ai::rfc3339(task.created_at),
        "started_at": task.started_at.map(base::ai::rfc3339),
        "ended_at": task.ended_at.map(base::ai::rfc3339),
    })
}

impl HostObject for TasksHost {
    fn name(&self) -> &'static str {
        "tasks"
    }

    fn description(&self) -> &'static str {
        "Long tool runs (ffmpeg, ffprobe, mkvmerge, mkvextract, bdinfo) on granted files, done by \
         the task runner after your reply ends. Inputs appear under in/<name>/, results must be \
         written under out/, and there is no network."
    }

    fn methods(&self) -> Vec<MethodSpec> {
        vec![
            method::<QueueArgs>(
                "queue",
                "Queue a run. `inputs` are read grants; `output` is a write grant on an empty \
                 directory, where everything the tool writes under out/ is stored, with \
                 stdout.log and stderr.log. You are told when it ends. Answers `{id, state}`.",
            ),
            method::<IdArgs>(
                "get",
                "Task `id`: `{id, tool, state, progress, log_tail, exit_code, failure, outputs: \
                 [{path, size_bytes}], created_at, started_at, ended_at}`; `outputs[].path` is \
                 relative to the output directory.",
            ),
            bare(
                "list",
                "The newest 50 tasks: `[{id, tool, state, created_at}]`.",
            ),
            method::<IdArgs>(
                "cancel",
                "Cancel task `id`: a queued one at once, a running one within seconds. \
                 Answers `{cancelled}`: whether it was queued or running.",
            ),
        ]
    }

    fn call<'a>(&'a self, method: &'a str, args: Vec<Value>) -> HostFuture<'a> {
        Box::pin(self.call(method, args))
    }
}
