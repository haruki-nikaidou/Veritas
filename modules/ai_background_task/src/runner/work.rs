//! One task, from its inputs to its stored outputs.

use super::sandbox;
use super::uplink::{Runtime, find_program};
use crate::model::{
    Failure, MAX_LOG_TAIL_BYTES, MAX_PROGRESS_CHARS, REPORT_EVERY, Tool, is_input_name,
};
use app_protobuf::ai_background_task::api as pb;
use object_store::path::Path as BucketPath;
use pb::finish_task_request::Outcome;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Duration;
use tokio::io::{AsyncRead, AsyncReadExt, AsyncWriteExt};
use tokio::task::AbortHandle;
use tokio_util::sync::CancellationToken;
use tonic::Code;

/// The most of each of the tool's streams kept in `out/`.
const MAX_STREAM_LOG_BYTES: u64 = 8 * 1024 * 1024;
/// The longest line of standard error kept while it is being read.
const MAX_LINE_BYTES: usize = 4096;
/// How many times a finish is sent before it is given up.
const FINISH_ATTEMPTS: u32 = 5;
const FINISH_RETRY: Duration = Duration::from_secs(2);

/// What the reporter sends: the latest progress line and the end of the
/// tool's standard error.
#[derive(Default)]
struct Shared {
    progress: Mutex<String>,
    log_tail: Mutex<Vec<u8>>,
}

/// `mutex`'s value, whether or not a holder panicked.
fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

impl Shared {
    fn set_progress(&self, text: String) {
        *lock(&self.progress) = text;
    }

    fn progress(&self) -> String {
        lock(&self.progress).clone()
    }

    fn log_tail(&self) -> String {
        String::from_utf8_lossy(&lock(&self.log_tail)).into_owned()
    }

    /// Keep the end of standard error, and its last non-empty line as the
    /// progress.
    fn feed_stderr(&self, chunk: &[u8], line: &mut Vec<u8>) {
        {
            let mut tail = lock(&self.log_tail);
            tail.extend_from_slice(chunk);
            if let Some(excess) = tail.len().checked_sub(MAX_LOG_TAIL_BYTES) {
                tail.drain(..excess);
            }
        }
        for &byte in chunk {
            if byte == b'\r' || byte == b'\n' {
                let text = String::from_utf8_lossy(line);
                let text = text.trim();
                if !text.is_empty() {
                    self.set_progress(text.chars().take(MAX_PROGRESS_CHARS).collect());
                }
                line.clear();
            } else if line.len() < MAX_LINE_BYTES {
                line.push(byte);
            }
        }
    }
}

/// Removes the task's directory however the task ends.
struct RemoveOnDrop(PathBuf);

impl Drop for RemoveOnDrop {
    fn drop(&mut self) {
        if let Err(error) = std::fs::remove_dir_all(&self.0)
            && error.kind() != std::io::ErrorKind::NotFound
        {
            tracing::warn!(%error, dir = %self.0.display(), "a task's files stay on disk");
        }
    }
}

/// Stops the reporter however the task ends.
struct AbortOnDrop(AbortHandle);

impl Drop for AbortOnDrop {
    fn drop(&mut self) {
        self.0.abort();
    }
}

/// What stops a task besides its own end.
struct Stops<'a> {
    /// The member cancelled it.
    cancelled: &'a CancellationToken,
    /// The lease is no longer this runner's.
    lost: &'a CancellationToken,
    /// The runner is stopping.
    shutdown: &'a CancellationToken,
}

/// Why a step did not finish.
enum Stopped {
    /// Tell the server this outcome.
    Finish(Outcome),
    /// Drop the task without a word: the lease is gone or the runner stops.
    Drop,
}

fn failed(failure: Failure, exit_code: Option<i32>) -> Stopped {
    let failure = pb::Failure::try_from(failure).unwrap_or(pb::Failure::Unspecified);
    Stopped::Finish(Outcome::Failed(pb::Failed {
        failure: failure.into(),
        exit_code,
    }))
}

impl Stops<'_> {
    /// Run `step` unless the task is stopped first.
    async fn guard<T>(&self, step: impl Future<Output = T>) -> Result<T, Stopped> {
        tokio::select! {
            value = step => Ok(value),
            () = self.cancelled.cancelled() => Err(Stopped::Finish(Outcome::Cancelled(()))),
            () = self.lost.cancelled() => Err(Stopped::Drop),
            () = self.shutdown.cancelled() => Err(Stopped::Drop),
        }
    }
}

/// Run `task` to its end and tell the server, unless the lease is lost or
/// the runner stops first (then the lease expires and the task is
/// requeued).
pub(crate) async fn run_task(runtime: &Runtime, task: pb::Task, shutdown: &CancellationToken) {
    // The ID names a directory: only what a UUID is made of.
    if task.id.is_empty()
        || !task
            .id
            .bytes()
            .all(|byte| byte.is_ascii_hexdigit() || byte == b'-')
    {
        tracing::error!(task = %task.id, "the server sent a task ID that is not a UUID");
        return;
    }
    tracing::info!(task = %task.id, "running a task");
    let dir = runtime.root.join(&task.id);
    let _remove = RemoveOnDrop(dir.clone());
    let shared = Arc::new(Shared::default());
    let (cancelled, lost) = (CancellationToken::new(), CancellationToken::new());
    let reporter = tokio::spawn(report(
        runtime.client.clone(),
        task.id.clone(),
        task.lease_id.clone(),
        shared.clone(),
        cancelled.clone(),
        lost.clone(),
    ));
    let reporter = AbortOnDrop(reporter.abort_handle());
    let stops = Stops {
        cancelled: &cancelled,
        lost: &lost,
        shutdown,
    };
    let outcome = match execute(runtime, &task, &dir, &shared, &stops).await {
        Ok(()) => Outcome::Succeeded(()),
        Err(Stopped::Finish(outcome)) => outcome,
        Err(Stopped::Drop) => {
            tracing::info!(task = %task.id, "dropped a task");
            return;
        }
    };
    drop(reporter);
    finish(runtime, &task, outcome, shared.log_tail()).await;
}

/// Report every [`REPORT_EVERY`] until stopped; mark `cancelled` when the
/// member cancels, `lost` when the lease is gone.
async fn report(
    mut client: super::uplink::Client,
    task_id: String,
    lease_id: String,
    shared: Arc<Shared>,
    cancelled: CancellationToken,
    lost: CancellationToken,
) {
    let mut ticker = tokio::time::interval(REPORT_EVERY);
    loop {
        ticker.tick().await;
        let reported = client
            .report_progress(pb::ReportProgressRequest {
                task_id: task_id.clone(),
                lease_id: lease_id.clone(),
                progress: shared.progress(),
                log_tail: shared.log_tail(),
            })
            .await;
        match reported {
            Ok(response) => {
                if response.into_inner().cancel {
                    cancelled.cancel();
                }
            }
            Err(status) if status.code() == Code::Aborted => {
                lost.cancel();
                return;
            }
            Err(status) => tracing::warn!(%status, "a progress report failed"),
        }
    }
}

/// Every step of the task; `Ok` once its outputs are stored.
async fn execute(
    runtime: &Runtime,
    task: &pb::Task,
    dir: &Path,
    shared: &Arc<Shared>,
    stops: &Stops<'_>,
) -> Result<(), Stopped> {
    let (inputs, out) = (dir.join("in"), dir.join("out"));
    for made in [&inputs, &out] {
        if let Err(error) = tokio::fs::create_dir_all(made).await {
            tracing::error!(%error, "a task's directory cannot be made");
            return Err(failed(Failure::Sandbox, None));
        }
    }

    stops
        .guard(download_inputs(runtime, task, &inputs, shared))
        .await??;

    let Some((program, arguments)) = resolve_tool(task) else {
        return Err(failed(Failure::ToolMissing, None));
    };
    let mut child = match tokio::process::Command::new(&runtime.bwrap)
        .args(sandbox::arguments(
            &program,
            &arguments,
            dir,
            &runtime.ro_binds,
        ))
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .kill_on_drop(true)
        .spawn()
    {
        Ok(child) => child,
        Err(error) => {
            tracing::error!(%error, "the sandbox did not start");
            return Err(failed(Failure::Sandbox, None));
        }
    };
    let stdout = child
        .stdout
        .take()
        .map(|stdout| tokio::spawn(pump(stdout, out.join("stdout.log"), None)));
    let stderr = child
        .stderr
        .take()
        .map(|stderr| tokio::spawn(pump(stderr, out.join("stderr.log"), Some(shared.clone()))));
    let status = match stops.guard(child.wait()).await {
        Ok(status) => status,
        Err(stopped) => {
            if let Err(error) = child.kill().await {
                tracing::warn!(%error, "the tool could not be stopped");
            }
            return Err(stopped);
        }
    };
    for pump in [stdout, stderr].into_iter().flatten() {
        if let Ok(Err(error)) = pump.await {
            tracing::warn!(%error, "the tool's output was not all kept");
        }
    }
    match status {
        Ok(status) if status.success() => {}
        Ok(status) => return Err(failed(Failure::ToolExit, status.code())),
        Err(error) => {
            tracing::error!(%error, "waiting for the tool failed");
            return Err(failed(Failure::Sandbox, None));
        }
    }

    stops
        .guard(store_outputs(runtime, task, &out, shared))
        .await?
}

/// The program and arguments of the task's tool; `None` when the runner
/// does not have it.
fn resolve_tool(task: &pb::Task) -> Option<(PathBuf, Vec<String>)> {
    let tool = pb::Tool::try_from(task.tool)
        .ok()
        .and_then(|tool| Tool::try_from(tool).ok())?;
    if tool == Tool::Bdinfo {
        let program = std::env::current_exe()
            .and_then(std::fs::canonicalize)
            .ok()?;
        let mut arguments = vec!["bdinfo".to_owned()];
        arguments.extend(task.arguments.iter().cloned());
        return Some((program, arguments));
    }
    Some((find_program(tool.as_str())?, task.arguments.clone()))
}

/// Whether `path` stays under the directory it is relative to.
fn is_relative_path(path: &str) -> bool {
    !path.is_empty()
        && path
            .split('/')
            .all(|segment| !segment.is_empty() && segment != "." && segment != "..")
}

/// Download every input object to `in/<name>/<path>`.
async fn download_inputs(
    runtime: &Runtime,
    task: &pb::Task,
    inputs: &Path,
    shared: &Arc<Shared>,
) -> Result<(), Stopped> {
    let total: u64 = task
        .inputs
        .iter()
        .flat_map(|input| &input.objects)
        .map(|object| u64::try_from(object.size_bytes).unwrap_or(0))
        .sum();
    let done = Arc::new(AtomicU64::new(0));
    let moved = {
        let (done, shared) = (done.clone(), shared.clone());
        move |bytes: u64| {
            let now = done
                .fetch_add(bytes, Ordering::Relaxed)
                .saturating_add(bytes);
            shared.set_progress(format!("downloading inputs: {now} of {total} bytes"));
        }
    };
    for input in &task.inputs {
        if !is_input_name(&input.name) {
            return Err(failed(Failure::Input, None));
        }
        for object in &input.objects {
            if !is_relative_path(&object.path) {
                return Err(failed(Failure::Input, None));
            }
            let target = inputs.join(&input.name).join(&object.path);
            let downloaded = bucket_client::download_file(
                runtime.store.as_ref(),
                &BucketPath::from(object.bucket_path.as_str()),
                &target,
                &moved,
            )
            .await;
            if let Err(error) = downloaded {
                tracing::warn!(%error, "an input could not be downloaded");
                return Err(failed(Failure::Input, None));
            }
        }
    }
    Ok(())
}

/// Copy `from` into the file `to`, at most [`MAX_STREAM_LOG_BYTES`] of it;
/// standard error also goes to `shared`.
async fn pump(
    mut from: impl AsyncRead + Unpin,
    to: PathBuf,
    shared: Option<Arc<Shared>>,
) -> std::io::Result<()> {
    let mut file = tokio::fs::File::create(&to).await?;
    let mut buffer = vec![0_u8; 64 * 1024];
    let mut line = Vec::new();
    let mut written = 0_u64;
    let mut truncated = false;
    loop {
        let read = from.read(&mut buffer).await?;
        if read == 0 {
            break;
        }
        let chunk = buffer.get(..read).unwrap_or_default();
        if let Some(shared) = &shared {
            shared.feed_stderr(chunk, &mut line);
        }
        let room = MAX_STREAM_LOG_BYTES.saturating_sub(written);
        let kept = chunk
            .get(..usize::try_from(room).unwrap_or(usize::MAX).min(chunk.len()))
            .unwrap_or_default();
        file.write_all(kept).await?;
        written = written.saturating_add(kept.len() as u64);
        if kept.len() < chunk.len() && !truncated {
            file.write_all(b"\n[truncated]\n").await?;
            truncated = true;
        }
    }
    file.flush().await
}

/// A regular file a tool wrote under `out/`.
#[derive(Debug, PartialEq, Eq, PartialOrd, Ord)]
struct OutputFile {
    /// Relative to `out/`.
    name: String,
    size: u64,
    path: PathBuf,
}

/// A file under `out/` whose name is not UTF-8.
struct NotUtf8;

/// The regular files under `out`, sorted by name; symbolic links are
/// skipped.
fn outputs_of(out: &Path) -> std::io::Result<Result<Vec<OutputFile>, NotUtf8>> {
    let mut found = Vec::new();
    let mut pending = vec![(out.to_path_buf(), String::new())];
    while let Some((dir, prefix)) = pending.pop() {
        for entry in std::fs::read_dir(&dir)? {
            let entry = entry?;
            let kind = entry.file_type()?;
            let Some(name) = entry.file_name().to_str().map(str::to_owned) else {
                return Ok(Err(NotUtf8));
            };
            let rel = format!("{prefix}{name}");
            if kind.is_dir() {
                pending.push((entry.path(), format!("{rel}/")));
            } else if kind.is_file() {
                found.push(OutputFile {
                    name: rel,
                    size: entry.metadata()?.len(),
                    path: entry.path(),
                });
            }
        }
    }
    found.sort();
    Ok(Ok(found))
}

/// Reserve and upload everything under `out`.
async fn store_outputs(
    runtime: &Runtime,
    task: &pb::Task,
    out: &Path,
    shared: &Arc<Shared>,
) -> Result<(), Stopped> {
    let listed = {
        let out = out.to_path_buf();
        tokio::task::spawn_blocking(move || outputs_of(&out)).await
    };
    let outputs = match listed {
        Ok(Ok(Ok(outputs))) => outputs,
        Ok(Ok(Err(NotUtf8))) => return Err(failed(Failure::OutputName, None)),
        Ok(Err(error)) => {
            tracing::error!(%error, "the outputs cannot be listed");
            return Err(failed(Failure::OutputUpload, None));
        }
        Err(error) => {
            tracing::error!(%error, "listing the outputs failed");
            return Err(failed(Failure::OutputUpload, None));
        }
    };
    let reserved = runtime
        .client
        .clone()
        .reserve_outputs(pb::ReserveOutputsRequest {
            task_id: task.id.clone(),
            lease_id: task.lease_id.clone(),
            outputs: outputs
                .iter()
                .map(|output| pb::Output {
                    path: output.name.clone(),
                    size_bytes: i64::try_from(output.size).unwrap_or(i64::MAX),
                })
                .collect(),
        })
        .await;
    let reserved = match reserved {
        Ok(response) => response.into_inner().outputs,
        Err(status) => {
            tracing::warn!(%status, "the outputs were not reserved");
            return Err(match status.code() {
                Code::ResourceExhausted => failed(Failure::StorageLimit, None),
                Code::InvalidArgument => failed(Failure::OutputName, None),
                Code::AlreadyExists => failed(Failure::OutputTaken, None),
                Code::Aborted => Stopped::Drop,
                _ => failed(Failure::OutputUpload, None),
            });
        }
    };
    let total: u64 = outputs.iter().map(|output| output.size).sum();
    let done = Arc::new(AtomicU64::new(0));
    let moved = {
        let (done, shared) = (done.clone(), shared.clone());
        move |bytes: u64| {
            let now = done
                .fetch_add(bytes, Ordering::Relaxed)
                .saturating_add(bytes);
            shared.set_progress(format!("storing outputs: {now} of {total} bytes"));
        }
    };
    for reservation in reserved {
        let Some(output) = outputs
            .iter()
            .find(|output| output.name == reservation.path)
        else {
            return Err(failed(Failure::OutputUpload, None));
        };
        let uploaded = bucket_client::upload_file(
            runtime.store.as_ref(),
            &BucketPath::from(reservation.bucket_path.as_str()),
            &output.path,
            &moved,
        )
        .await;
        if let Err(error) = uploaded {
            tracing::warn!(%error, "an output could not be uploaded");
            return Err(failed(Failure::OutputUpload, None));
        }
    }
    Ok(())
}

/// Tell the server how the task ended, retrying a call that did not reach
/// it.
async fn finish(runtime: &Runtime, task: &pb::Task, outcome: Outcome, log_tail: String) {
    let request = pb::FinishTaskRequest {
        task_id: task.id.clone(),
        lease_id: task.lease_id.clone(),
        outcome: Some(outcome),
        log_tail,
    };
    for attempt in 1..=FINISH_ATTEMPTS {
        match runtime.client.clone().finish_task(request.clone()).await {
            Ok(_) => {
                tracing::info!(task = %task.id, "finished a task");
                return;
            }
            Err(status)
                if attempt < FINISH_ATTEMPTS
                    && matches!(
                        status.code(),
                        Code::Unavailable
                            | Code::Unknown
                            | Code::DeadlineExceeded
                            | Code::Internal
                            | Code::Cancelled
                    ) =>
            {
                tracing::warn!(%status, attempt, "finishing a task failed; retrying");
                tokio::time::sleep(FINISH_RETRY).await;
            }
            Err(status) => {
                tracing::error!(%status, task = %task.id, "finishing a task failed");
                return;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn standard_error_gives_the_last_line_and_its_end() {
        let shared = Shared::default();
        let mut line = Vec::new();
        shared.feed_stderr(b"frame=  10 fps=1\rframe=  20", &mut line);
        assert_eq!(shared.progress(), "frame=  10 fps=1");
        shared.feed_stderr(b" fps=2\r\n\n", &mut line);
        assert_eq!(shared.progress(), "frame=  20 fps=2");
        let long = vec![b'x'; MAX_LOG_TAIL_BYTES * 2];
        shared.feed_stderr(&long, &mut line);
        assert_eq!(shared.log_tail().len(), MAX_LOG_TAIL_BYTES);
    }

    #[test]
    fn input_paths_stay_under_their_directory() {
        assert!(is_relative_path("BDMV/STREAM/00002.m2ts"));
        for path in ["", "/etc/passwd", "../x", "a/../../x", "a//b", "./a"] {
            assert!(!is_relative_path(path), "{path:?}");
        }
    }
}
