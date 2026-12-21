//! The agent's loop: ask `app-server` for a submission, package it, ask
//! again.

use super::work::package_work;
use app_protobuf::stream::api as pb;
use object_store::ObjectStore;
use pb::packaging_service_client::PackagingServiceClient;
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

/// The directory under the work directory the agent owns.
const WORK_ROOT: &str = "veritas-stream-agent";

pub struct AgentConfig {
    /// `app-server`'s `api` gRPC listener; `https` is dialled with TLS.
    pub api_url: Url,
    /// The secret of a service account holding `stream.agent`.
    pub secret: String,
    /// The platform bucket: submitted files are read from it and the HLS
    /// files written to it.
    pub store: Arc<dyn ObjectStore>,
    /// Where submissions' files are kept while they are packaged.
    pub work_dir: PathBuf,
    /// How long to wait after an answer without a submission.
    pub poll_interval: Duration,
}

/// Why the agent cannot run.
#[derive(Debug, thiserror::Error)]
pub enum AgentError {
    #[error("{0} is not installed")]
    ToolMissing(&'static str),
    #[error("the work directory cannot be prepared: {0}")]
    WorkDir(#[source] std::io::Error),
    #[error("the API URL cannot be dialled: {0}")]
    Endpoint(#[source] tonic::transport::Error),
    #[error("the agent secret cannot be sent in a header")]
    Secret,
}

/// Sends the agent's secret with every call.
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

/// The client of the agent's calls.
pub type Client = PackagingServiceClient<InterceptedService<Channel, Bearer>>;

/// `name`'s absolute path through `PATH`, resolved to the real file.
fn find_program(name: &str) -> Option<PathBuf> {
    let path = std::env::var_os("PATH")?;
    std::env::split_paths(&path)
        .map(|dir| dir.join(name))
        .find(|candidate| candidate.is_file())
        .and_then(|found| std::fs::canonicalize(found).ok())
}

/// Everything a submission needs besides itself.
pub(crate) struct Runtime {
    pub client: Client,
    pub store: Arc<dyn ObjectStore>,
    pub root: PathBuf,
}

/// Runs until `shutdown`: claim a submission, package it, claim again. One
/// submission at a time. A failed claim is retried after a wait doubling to
/// 30 seconds.
pub async fn run(config: AgentConfig, shutdown: CancellationToken) -> Result<(), AgentError> {
    for program in ["ffmpeg", "ffprobe"] {
        if find_program(program).is_none() {
            return Err(AgentError::ToolMissing(program));
        }
    }
    let root = config.work_dir.join(WORK_ROOT);
    // What a stopped agent left.
    match tokio::fs::remove_dir_all(&root).await {
        Ok(()) => {}
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
        Err(error) => return Err(AgentError::WorkDir(error)),
    }
    tokio::fs::create_dir_all(&root)
        .await
        .map_err(AgentError::WorkDir)?;
    let mut token = MetadataValue::try_from(format!("Bearer {}", config.secret))
        .map_err(|_| AgentError::Secret)?;
    token.set_sensitive(true);
    let mut endpoint = Endpoint::from_shared(config.api_url.to_string())
        .map_err(AgentError::Endpoint)?
        .connect_timeout(Duration::from_secs(10))
        .http2_keep_alive_interval(Duration::from_secs(20))
        .keep_alive_timeout(Duration::from_secs(10))
        .keep_alive_while_idle(true);
    if config.api_url.scheme() == "https" {
        endpoint = endpoint
            .tls_config(ClientTlsConfig::new().with_enabled_roots())
            .map_err(AgentError::Endpoint)?;
    }
    let runtime = Runtime {
        client: PackagingServiceClient::with_interceptor(endpoint.connect_lazy(), Bearer(token)),
        store: config.store,
        root,
    };
    tracing::info!(
        server = %config.api_url.origin().ascii_serialization(),
        "asking for submissions"
    );

    let mut backoff = config.poll_interval;
    loop {
        let mut client = runtime.client.clone();
        let claimed = tokio::select! {
            () = shutdown.cancelled() => return Ok(()),
            claimed = client.claim_submission(pb::ClaimSubmissionRequest {
                agent_version: env!("CARGO_PKG_VERSION").to_owned(),
            }) => claimed,
        };
        let wait = match claimed {
            Ok(response) => {
                backoff = config.poll_interval;
                match response.into_inner().work {
                    Some(work) => {
                        package_work(&runtime, work, &shutdown).await;
                        continue;
                    }
                    None => config.poll_interval,
                }
            }
            Err(status) => {
                tracing::warn!(%status, retry_in = ?backoff, "claiming a submission failed");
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
