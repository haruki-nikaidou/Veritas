//! The runner's loop: ask `app-server` for a task, run it, ask again.

use super::work::run_task;
use app_protobuf::ai_background_task::api as pb;
use object_store::ObjectStore;
use pb::runner_service_client::RunnerServiceClient;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;
use tokio_util::sync::CancellationToken;
use tonic::metadata::{Ascii, MetadataValue};
use tonic::service::Interceptor;
use tonic::service::interceptor::InterceptedService;
use tonic::transport::{Channel, ClientTlsConfig, Endpoint};
use tonic::{Request, Status};
use url::Url;

/// The longest wait between two claims after failures.
const BACKOFF_MAX: Duration = Duration::from_secs(30);

/// The directory under the work directory the runner owns.
const WORK_ROOT: &str = "veritas-task-runner";

pub struct RunnerConfig {
    /// `app-server`'s `api` gRPC listener; `https` is dialled with TLS.
    pub api_url: Url,
    /// The secret of a service account holding `ai_background_task.runner`.
    pub secret: String,
    /// The bucket inputs are read from and outputs written to.
    pub store: Arc<dyn ObjectStore>,
    /// Where tasks' files are kept while they run.
    pub work_dir: PathBuf,
    /// How long to wait after an answer without a task.
    pub poll_interval: Duration,
    /// More paths a tool may read, e.g. fonts outside the usual places.
    pub ro_binds: Vec<PathBuf>,
}

/// Why the runner cannot run.
#[derive(Debug, thiserror::Error)]
pub enum RunnerError {
    #[error("bwrap is not installed")]
    NoSandbox,
    #[error("the work directory cannot be prepared: {0}")]
    WorkDir(#[source] std::io::Error),
    #[error("the API URL cannot be dialled: {0}")]
    Endpoint(#[source] tonic::transport::Error),
    #[error("the runner secret cannot be sent in a header")]
    Secret,
}

/// Sends the runner's secret with every call.
#[derive(Clone)]
pub struct Bearer(MetadataValue<Ascii>);

impl Interceptor for Bearer {
    fn call(&mut self, mut request: Request<()>) -> Result<Request<()>, Status> {
        request
            .metadata_mut()
            .insert("authorization", self.0.clone());
        Ok(request)
    }
}

/// The client of the runner's calls.
pub type Client = RunnerServiceClient<InterceptedService<Channel, Bearer>>;

/// `name`'s absolute path through `PATH`, resolved to the real file.
pub(crate) fn find_program(name: &str) -> Option<PathBuf> {
    let path = std::env::var_os("PATH")?;
    std::env::split_paths(&path)
        .map(|dir| dir.join(name))
        .find(|candidate| candidate.is_file())
        .and_then(|found| std::fs::canonicalize(found).ok())
}

/// Everything a task needs besides itself.
pub(crate) struct Runtime {
    pub client: Client,
    pub store: Arc<dyn ObjectStore>,
    pub bwrap: PathBuf,
    pub root: PathBuf,
    pub ro_binds: Vec<PathBuf>,
}

/// Runs until `shutdown`: claim a task, run it, claim again. One task at a
/// time. A failed claim is retried after a wait doubling to 30 seconds.
pub async fn run(config: RunnerConfig, shutdown: CancellationToken) -> Result<(), RunnerError> {
    let bwrap = find_program("bwrap").ok_or(RunnerError::NoSandbox)?;
    let root = config.work_dir.join(WORK_ROOT);
    // What a stopped runner left.
    match tokio::fs::remove_dir_all(&root).await {
        Ok(()) => {}
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
        Err(error) => return Err(RunnerError::WorkDir(error)),
    }
    tokio::fs::create_dir_all(&root)
        .await
        .map_err(RunnerError::WorkDir)?;
    let mut token = MetadataValue::try_from(format!("Bearer {}", config.secret))
        .map_err(|_| RunnerError::Secret)?;
    token.set_sensitive(true);
    let mut endpoint = Endpoint::from_shared(config.api_url.to_string())
        .map_err(RunnerError::Endpoint)?
        .connect_timeout(Duration::from_secs(10))
        .http2_keep_alive_interval(Duration::from_secs(20))
        .keep_alive_timeout(Duration::from_secs(10))
        .keep_alive_while_idle(true);
    if config.api_url.scheme() == "https" {
        endpoint = endpoint
            .tls_config(ClientTlsConfig::new().with_enabled_roots())
            .map_err(RunnerError::Endpoint)?;
    }
    let runtime = Runtime {
        client: RunnerServiceClient::with_interceptor(endpoint.connect_lazy(), Bearer(token)),
        store: config.store,
        bwrap,
        root,
        ro_binds: config.ro_binds,
    };
    tracing::info!(
        server = %config.api_url.origin().ascii_serialization(),
        "asking for tasks"
    );

    let mut backoff = config.poll_interval;
    loop {
        let mut client = runtime.client.clone();
        let claimed = tokio::select! {
            () = shutdown.cancelled() => return Ok(()),
            claimed = client.claim_task(pb::ClaimTaskRequest {
                runner_version: env!("CARGO_PKG_VERSION").to_owned(),
            }) => claimed,
        };
        let wait = match claimed {
            Ok(response) => {
                backoff = config.poll_interval;
                match response.into_inner().task {
                    Some(task) => {
                        run_task(&runtime, task, &shutdown).await;
                        continue;
                    }
                    None => config.poll_interval,
                }
            }
            Err(status) => {
                tracing::warn!(%status, retry_in = ?backoff, "claiming a task failed");
                let wait = backoff;
                backoff = backoff.saturating_mul(2).min(BACKOFF_MAX);
                wait
            }
        };
        tokio::select! {
            () = shutdown.cancelled() => return Ok(()),
            () = tokio::time::sleep(wait) => {}
        }
    }
}
