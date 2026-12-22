//! One submission, from the submitted file to its stored HLS files.

use super::probe::{Container, Plan, Probe, check_key_frames, plan, sniff};
use super::uplink::{Client, Runtime};
use super::{split, thumbnail};
use crate::model::{
    Chapter, Failure, MAX_PROGRESS_CHARS, MAX_THUMBNAIL_BYTES, REPORT_EVERY, Refusal,
    THUMBNAIL_FILE, Track, track_file,
};
use app_protobuf::stream::api as pb;
use object_store::path::Path as BucketPath;
use pb::finish_submission_request::Outcome;
use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::process::{Output, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Duration;
use tokio::io::AsyncReadExt;
use tokio::task::AbortHandle;
use tokio_util::sync::CancellationToken;
use tonic::Code;
use tracing::Instrument;

/// How many times a finish is sent before it is given up.
const FINISH_ATTEMPTS: u32 = 5;
const FINISH_RETRY: Duration = Duration::from_secs(2);
/// How many bytes of a file tell its container.
const HEAD_BYTES: u64 = 12;
/// The most of a tool's standard error logged when it fails.
const MAX_LOGGED_STDERR: usize = 2000;

/// A file split into HLS: what the server is told.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Packaged {
    pub duration_ms: u64,
    /// The video, then the audio tracks by position.
    pub tracks: Vec<Track>,
    pub chapters: Vec<Chapter>,
    /// Whether a frame of the video is beside its HLS files.
    pub thumbnail: bool,
}

impl From<Packaged> for pb::Packaged {
    fn from(packaged: Packaged) -> Self {
        Self {
            duration_ms: i64::try_from(packaged.duration_ms).unwrap_or(i64::MAX),
            tracks: packaged.tracks.into_iter().map(Into::into).collect(),
            chapters: packaged.chapters.into_iter().map(Into::into).collect(),
            thumbnail: packaged.thumbnail,
        }
    }
}

/// Why a file was not packaged.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Rejected {
    /// The file is not one the platform takes, and the refusal's detail.
    Refused(Refusal, String),
    /// The work stopped.
    Failed(Failure),
}

impl From<(Refusal, String)> for Rejected {
    fn from((refusal, detail): (Refusal, String)) -> Self {
        Self::Refused(refusal, detail)
    }
}

/// Check `source` and split it into HLS under `out`: per track
/// `<file>.m3u8` and `<file>.m4s`, and a thumbnail when the video has a frame
/// that is not blank. `progress` gets the step being taken.
pub async fn package(
    source: &Path,
    out: &Path,
    progress: &(dyn Fn(String) + Send + Sync),
) -> Result<Packaged, Rejected> {
    progress("checking the streams".to_owned());
    let head = read_head(source).await.map_err(|error| {
        tracing::error!(%error, "the submitted file cannot be read");
        Rejected::Failed(Failure::Agent)
    })?;
    let container = sniff(&head).ok_or(Rejected::Refused(Refusal::Container, String::new()))?;
    let demuxer = container.demuxer();

    let probed = run_tool(
        "ffprobe",
        [
            "-v".into(),
            "error".into(),
            "-f".into(),
            demuxer.into(),
            "-show_format".into(),
            "-show_streams".into(),
            "-show_chapters".into(),
            "-of".into(),
            "json".into(),
            source.as_os_str().to_owned(),
        ],
    )
    .await?;
    let unreadable = || Rejected::Refused(Refusal::Unreadable, String::new());
    if !probed.status.success() {
        log_failure("ffprobe", &probed);
        return Err(unreadable());
    }
    let probe: Probe = serde_json::from_slice(&probed.stdout).map_err(|_| unreadable())?;
    let plan = plan(&probe)?;

    progress("checking key frames".to_owned());
    let packets = run_tool(
        "ffprobe",
        [
            "-v".into(),
            "error".into(),
            "-f".into(),
            demuxer.into(),
            "-select_streams".into(),
            plan.video_index.to_string().into(),
            "-show_entries".into(),
            "packet=pts_time,flags".into(),
            "-of".into(),
            "csv=p=0".into(),
            source.as_os_str().to_owned(),
        ],
    )
    .await?;
    if !packets.status.success() {
        log_failure("ffprobe", &packets);
        return Err(unreadable());
    }
    check_key_frames(&String::from_utf8_lossy(&packets.stdout))?;

    progress("splitting".to_owned());
    if let Err(error) = tokio::fs::create_dir_all(out).await {
        tracing::error!(%error, "the output directory cannot be made");
        return Err(Rejected::Failed(Failure::Agent));
    }
    let split = run_tool("ffmpeg", split::arguments(container, source, out, &plan)).await?;
    if !split.status.success() {
        log_failure("ffmpeg", &split);
        return Err(Rejected::Refused(Refusal::NotSplittable, String::new()));
    }

    progress("taking a thumbnail".to_owned());
    let thumbnail = take_thumbnail(container, source, out, &plan).await;

    let mut tracks = Vec::with_capacity(plan.audio.len().saturating_add(1));
    for mut track in std::iter::once(plan.video).chain(plan.audio) {
        let file = out.join(format!("{}.m4s", track_file(track.kind, track.position)));
        let size = match tokio::fs::metadata(&file).await {
            Ok(metadata) => metadata.len(),
            Err(error) => {
                tracing::error!(%error, file = %file.display(), "ffmpeg did not write a track");
                return Err(Rejected::Failed(Failure::Agent));
            }
        };
        track.size_bytes = size;
        track.bits_per_second = size
            .saturating_mul(8000)
            .checked_div(plan.duration_ms)
            .unwrap_or(0);
        tracks.push(track);
    }
    Ok(Packaged {
        duration_ms: plan.duration_ms,
        tracks,
        chapters: plan.chapters,
        thumbnail,
    })
}

/// Write the first frame that is not blank, of those at
/// [`thumbnail::POSITIONS`], to `out`; whether there was one. A video is
/// watched as well without a thumbnail, so nothing here fails the work.
#[tracing::instrument(name = "Service:TakeThumbnail", skip_all)]
async fn take_thumbnail(container: Container, source: &Path, out: &Path, plan: &Plan) -> bool {
    let image = out.join(THUMBNAIL_FILE);
    for percent in thumbnail::POSITIONS {
        let at_ms = plan.duration_ms.saturating_mul(percent) / 100;
        let arguments = thumbnail::arguments(container, source, plan.video_index, at_ms, &image);
        let Ok(taken) = run_tool("ffmpeg", arguments).await else {
            break;
        };
        if !taken.status.success() {
            log_failure("ffmpeg", &taken);
            continue;
        }
        let fits = tokio::fs::metadata(&image)
            .await
            .is_ok_and(|image| (1..=MAX_THUMBNAIL_BYTES).contains(&image.len()));
        if fits && !thumbnail::is_blank(&taken.stdout) {
            return true;
        }
    }
    tracing::warn!("no frame of the video makes a thumbnail");
    // The last one tried must not be uploaded.
    if let Err(error) = tokio::fs::remove_file(&image).await
        && error.kind() != std::io::ErrorKind::NotFound
    {
        tracing::warn!(%error, "an unused thumbnail stays among the HLS files");
    }
    false
}

/// The first [`HEAD_BYTES`] of `file`, fewer when it is shorter.
async fn read_head(file: &Path) -> std::io::Result<Vec<u8>> {
    let mut head = Vec::new();
    tokio::fs::File::open(file)
        .await?
        .take(HEAD_BYTES)
        .read_to_end(&mut head)
        .await?;
    Ok(head)
}

/// Run `program` to its end; killed when the future is dropped.
#[tracing::instrument(name = "Service:RunTool", skip_all, fields(program))]
async fn run_tool(
    program: &'static str,
    arguments: impl IntoIterator<Item = OsString>,
) -> Result<Output, Rejected> {
    tokio::process::Command::new(program)
        .args(arguments)
        .stdin(Stdio::null())
        .kill_on_drop(true)
        .output()
        .await
        .map_err(|error| {
            tracing::error!(%error, program, "a tool did not start");
            Rejected::Failed(Failure::Agent)
        })
}

fn log_failure(program: &'static str, output: &Output) {
    let stderr = String::from_utf8_lossy(&output.stderr);
    let stderr: String = stderr.chars().take(MAX_LOGGED_STDERR).collect();
    tracing::warn!(program, status = %output.status, %stderr, "a tool failed");
}

/// The latest progress line, which the reporter sends.
#[derive(Default)]
struct Shared {
    progress: Mutex<String>,
}

/// `mutex`'s value, whether or not a holder panicked.
fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

impl Shared {
    fn set_progress(&self, text: String) {
        *lock(&self.progress) = text.chars().take(MAX_PROGRESS_CHARS).collect();
    }

    fn progress(&self) -> String {
        lock(&self.progress).clone()
    }
}

/// Removes the submission's directory however the work ends.
struct RemoveOnDrop(PathBuf);

impl Drop for RemoveOnDrop {
    fn drop(&mut self) {
        if let Err(error) = std::fs::remove_dir_all(&self.0)
            && error.kind() != std::io::ErrorKind::NotFound
        {
            tracing::warn!(%error, dir = %self.0.display(), "a submission's files stay on disk");
        }
    }
}

/// Stops the reporter however the work ends.
struct AbortOnDrop(AbortHandle);

impl Drop for AbortOnDrop {
    fn drop(&mut self) {
        self.0.abort();
    }
}

/// What stops the work besides its own end.
struct Stops<'a> {
    /// The lease is no longer this agent's.
    lost: &'a CancellationToken,
    /// The agent is stopping.
    shutdown: &'a CancellationToken,
}

/// Why a step did not finish.
enum Stopped {
    /// Tell the server this outcome.
    Finish(Outcome),
    /// Drop the submission without a word: the lease is gone or the agent
    /// stops.
    Drop,
}

impl From<Rejected> for Stopped {
    fn from(rejected: Rejected) -> Self {
        Self::Finish(match rejected {
            Rejected::Refused(refusal, detail) => Outcome::Refused(pb::Refused {
                refusal: pb::Refusal::from(refusal).into(),
                detail,
            }),
            Rejected::Failed(failure) => Outcome::Failed(pb::Failure::from(failure).into()),
        })
    }
}

fn failed(failure: Failure) -> Stopped {
    Rejected::Failed(failure).into()
}

impl Stops<'_> {
    /// Run `step` unless the work is stopped first.
    async fn guard<T>(&self, step: impl Future<Output = T>) -> Result<T, Stopped> {
        tokio::select! {
            value = step => Ok(value),
            () = self.lost.cancelled() => Err(Stopped::Drop),
            () = self.shutdown.cancelled() => Err(Stopped::Drop),
        }
    }
}

/// Package `work` and tell the server how it ended, unless the lease is
/// lost or the agent stops first (then the lease expires and the
/// submission is requeued).
#[tracing::instrument(
    name = "Service:PackageWork",
    parent = None,
    skip_all,
    fields(submission = %work.submission_id)
)]
pub(crate) async fn package_work(runtime: &Runtime, work: pb::Work, shutdown: &CancellationToken) {
    // The ID names a directory: only what a UUID is made of.
    if work.submission_id.is_empty()
        || !work
            .submission_id
            .bytes()
            .all(|byte| byte.is_ascii_hexdigit() || byte == b'-')
    {
        tracing::error!(submission = %work.submission_id, "the server sent a submission ID that is not a UUID");
        return;
    }
    tracing::info!(submission = %work.submission_id, "packaging a submission");
    let dir = runtime.root.join(&work.submission_id);
    let _remove = RemoveOnDrop(dir.clone());
    let shared = Arc::new(Shared::default());
    let lost = CancellationToken::new();
    let reporter = tokio::spawn(
        report(
            runtime.client.clone(),
            work.submission_id.clone(),
            work.lease_id.clone(),
            shared.clone(),
            lost.clone(),
        )
        .in_current_span(),
    );
    let reporter = AbortOnDrop(reporter.abort_handle());
    let stops = Stops {
        lost: &lost,
        shutdown,
    };
    let outcome = match execute(runtime, &work, &dir, &shared, &stops).await {
        Ok(packaged) => Outcome::Packaged(packaged.into()),
        Err(Stopped::Finish(outcome)) => outcome,
        Err(Stopped::Drop) => {
            tracing::info!(submission = %work.submission_id, "dropped a submission");
            return;
        }
    };
    drop(reporter);
    finish(runtime, &work, outcome).await;
}

/// Report every [`REPORT_EVERY`] until stopped; cancel `lost` when the
/// lease is gone.
async fn report(
    mut client: Client,
    submission_id: String,
    lease_id: String,
    shared: Arc<Shared>,
    lost: CancellationToken,
) {
    let mut ticker = tokio::time::interval(REPORT_EVERY);
    loop {
        ticker.tick().await;
        let reported = client
            .report_progress(pb::ReportProgressRequest {
                submission_id: submission_id.clone(),
                lease_id: lease_id.clone(),
                progress: shared.progress(),
            })
            .await;
        match reported {
            Ok(_) => {}
            Err(status) if status.code() == Code::Aborted => {
                lost.cancel();
                return;
            }
            Err(status) => tracing::warn!(%status, "a progress report failed"),
        }
    }
}

/// Every step of the work; the packaged file once its HLS files are stored.
async fn execute(
    runtime: &Runtime,
    work: &pb::Work,
    dir: &Path,
    shared: &Arc<Shared>,
    stops: &Stops<'_>,
) -> Result<Packaged, Stopped> {
    if let Err(error) = tokio::fs::create_dir_all(dir).await {
        tracing::error!(%error, "a submission's directory cannot be made");
        return Err(failed(Failure::Agent));
    }
    let (source, out) = (dir.join("source"), dir.join("out"));

    stops
        .guard(download(runtime, work, &source, shared))
        .await??;

    let progress = {
        let shared = shared.clone();
        move |text: String| shared.set_progress(text)
    };
    let packaged = stops.guard(package(&source, &out, &progress)).await??;

    stops.guard(store(runtime, work, &out, shared)).await??;
    Ok(packaged)
}

/// Download the submitted file to `source`.
async fn download(
    runtime: &Runtime,
    work: &pb::Work,
    source: &Path,
    shared: &Arc<Shared>,
) -> Result<(), Stopped> {
    let size = u64::try_from(work.size_bytes).unwrap_or(0);
    let done = AtomicU64::new(0);
    let moved = |bytes: u64| {
        let now = done
            .fetch_add(bytes, Ordering::Relaxed)
            .saturating_add(bytes);
        shared.set_progress(format!("downloading: {now} of {size} bytes"));
    };
    match bucket_client::download_file(
        runtime.store.as_ref(),
        &BucketPath::from(work.source_path.as_str()),
        source,
        &moved,
    )
    .await
    {
        Ok(_) => Ok(()),
        Err(bucket_client::TransferError::Bucket(object_store::Error::NotFound { .. })) => {
            Err(failed(Failure::SourceMissing))
        }
        Err(error) => {
            tracing::warn!(%error, "the submitted file could not be downloaded");
            Err(failed(Failure::Agent))
        }
    }
}

/// A file ffmpeg wrote under `out/`.
#[derive(Debug, PartialEq, Eq, PartialOrd, Ord)]
struct OutputFile {
    name: String,
    size: u64,
    path: PathBuf,
}

/// The regular files directly under `out`, sorted by name; `None` when a
/// name is not UTF-8.
fn outputs_of(out: &Path) -> std::io::Result<Option<Vec<OutputFile>>> {
    let mut found = Vec::new();
    for entry in std::fs::read_dir(out)? {
        let entry = entry?;
        if !entry.file_type()?.is_file() {
            continue;
        }
        let Some(name) = entry.file_name().to_str().map(str::to_owned) else {
            return Ok(None);
        };
        found.push(OutputFile {
            name,
            size: entry.metadata()?.len(),
            path: entry.path(),
        });
    }
    found.sort();
    Ok(Some(found))
}

/// Upload every file of `out` to `<output_prefix><file name>`.
#[tracing::instrument(name = "Bucket:StoreOutputs", skip_all)]
async fn store(
    runtime: &Runtime,
    work: &pb::Work,
    out: &Path,
    shared: &Arc<Shared>,
) -> Result<(), Stopped> {
    let listed = {
        let out = out.to_path_buf();
        tokio::task::spawn_blocking(move || outputs_of(&out)).await
    };
    let outputs = match listed {
        Ok(Ok(Some(outputs))) => outputs,
        Ok(Ok(None)) => {
            tracing::error!("ffmpeg wrote a file whose name is not UTF-8");
            return Err(failed(Failure::Agent));
        }
        Ok(Err(error)) => {
            tracing::error!(%error, "the HLS files cannot be listed");
            return Err(failed(Failure::Agent));
        }
        Err(error) => {
            tracing::error!(%error, "listing the HLS files failed");
            return Err(failed(Failure::Agent));
        }
    };
    let total: u64 = outputs.iter().map(|output| output.size).sum();
    let done = AtomicU64::new(0);
    let moved = |bytes: u64| {
        let now = done
            .fetch_add(bytes, Ordering::Relaxed)
            .saturating_add(bytes);
        shared.set_progress(format!("storing: {now} of {total} bytes"));
    };
    for output in &outputs {
        let uploaded = bucket_client::upload_file(
            runtime.store.as_ref(),
            &BucketPath::from(format!("{}{}", work.output_prefix, output.name)),
            &output.path,
            &moved,
        )
        .await;
        if let Err(error) = uploaded {
            tracing::warn!(%error, file = %output.name, "an HLS file could not be uploaded");
            return Err(failed(Failure::Upload));
        }
    }
    Ok(())
}

/// Tell the server how the work ended, retrying a call that did not reach
/// it.
async fn finish(runtime: &Runtime, work: &pb::Work, outcome: Outcome) {
    let request = pb::FinishSubmissionRequest {
        submission_id: work.submission_id.clone(),
        lease_id: work.lease_id.clone(),
        outcome: Some(outcome),
    };
    for attempt in 1..=FINISH_ATTEMPTS {
        match runtime
            .client
            .clone()
            .finish_submission(request.clone())
            .await
        {
            Ok(_) => {
                tracing::info!(submission = %work.submission_id, "finished a submission");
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
                tracing::warn!(%status, attempt, "finishing a submission failed; retrying");
                tokio::time::sleep(FINISH_RETRY).await;
            }
            Err(status) if status.code() == Code::Aborted => {
                tracing::info!(submission = %work.submission_id, "the lease was lost before the finish");
                return;
            }
            Err(status) => {
                tracing::error!(%status, submission = %work.submission_id, "finishing a submission failed");
                return;
            }
        }
    }
}
