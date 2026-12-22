//! # `stream-agent`
//!
//! The program that packages videos submitted to the streaming platform:
//! it dials out to `app-server`'s `api` gRPC listener as a service account
//! holding `stream.agent`, claims one submission at a time, reads it from
//! and writes its HLS files to the platform bucket with its own key, and
//! checks and splits it with ffprobe and ffmpeg. Nothing connects to it.
//!
//! Wiring only: the agent itself is `stream::agent`.

#![deny(clippy::unwrap_used)]
#![deny(clippy::expect_used)]
#![deny(clippy::panic)]
#![warn(clippy::arithmetic_side_effects)]

use bucket_client::BucketArgs;
use clap::Parser;
use std::path::PathBuf;
use std::process::ExitCode;
use std::time::Duration;
use stream::agent::AgentConfig;
use telemetry::setup::TelemetryArgs;
use tokio_util::sync::CancellationToken;
use url::Url;

/// The server is not asked more often than this.
const MIN_POLL_INTERVAL: Duration = Duration::from_millis(250);

#[derive(Debug, Parser)]
#[command(
    version,
    about = "Packages videos submitted to the Veritas streaming platform as HLS"
)]
struct Cli {
    /// app-server's `api` gRPC listener, e.g. `https://grpc.example.com`.
    #[arg(long, env = "VERITAS_API_URL")]
    api_url: Url,

    /// A secret (`svc_…`) of a service account holding `stream.agent`.
    #[arg(long, env = "STREAM_AGENT_SECRET", hide_env_values = true)]
    secret: String,

    /// The platform bucket.
    #[command(flatten)]
    bucket: BucketArgs,

    /// Where submissions' files are kept while they are packaged.
    #[arg(long, env = "WORK_DIR", default_value_os_t = std::env::temp_dir())]
    work_dir: PathBuf,

    /// Milliseconds between two asks while nothing is queued; at least 250.
    #[arg(long, env = "POLL_INTERVAL_MS", default_value_t = 2000)]
    poll_interval_ms: u64,

    #[command(flatten)]
    telemetry: TelemetryArgs,
}

fn main() -> ExitCode {
    let args = Cli::parse();
    let runtime = match tokio::runtime::Runtime::new() {
        Ok(runtime) => runtime,
        Err(error) => {
            eprintln!("stream-agent: starting the runtime: {error}");
            return ExitCode::FAILURE;
        }
    };
    // The exporter's connection runs on the runtime.
    let entered = runtime.enter();
    let telemetry = match telemetry::setup::init("stream-agent", &args.telemetry) {
        Ok(telemetry) => telemetry,
        Err(error) => {
            eprintln!("stream-agent: setting up logging: {error:#}");
            return ExitCode::FAILURE;
        }
    };
    drop(entered);
    let Some(bucket) = args.bucket.settings() else {
        eprintln!("stream-agent: the platform bucket is not set");
        return ExitCode::from(2);
    };
    let store = match bucket_client::connect(&bucket) {
        Ok(store) => store,
        Err(error) => {
            eprintln!("stream-agent: the platform bucket cannot be used: {error}");
            return ExitCode::from(2);
        }
    };
    let code = runtime.block_on(async {
        let shutdown = CancellationToken::new();
        tokio::spawn(cancel_on_signal(shutdown.clone()));
        let config = AgentConfig {
            api_url: args.api_url,
            secret: args.secret,
            store,
            work_dir: args.work_dir,
            poll_interval: Duration::from_millis(args.poll_interval_ms).max(MIN_POLL_INTERVAL),
        };
        match stream::agent::run(config, shutdown).await {
            Ok(()) => {
                tracing::info!("stream-agent stopped");
                ExitCode::SUCCESS
            }
            Err(error) => {
                tracing::error!(%error, "the stream agent cannot run");
                ExitCode::FAILURE
            }
        }
    });
    telemetry.shutdown();
    code
}

/// Cancel `shutdown` on SIGTERM or Ctrl-C.
async fn cancel_on_signal(shutdown: CancellationToken) {
    let ctrl_c = async {
        if let Err(error) = tokio::signal::ctrl_c().await {
            tracing::warn!(%error, "cannot listen for Ctrl-C");
            std::future::pending::<()>().await;
        }
    };
    #[cfg(unix)]
    let terminate = async {
        use tokio::signal::unix::{SignalKind, signal};
        match signal(SignalKind::terminate()) {
            Ok(mut terminate) => {
                terminate.recv().await;
            }
            Err(error) => {
                tracing::warn!(%error, "cannot listen for SIGTERM");
                std::future::pending::<()>().await;
            }
        }
    };
    #[cfg(not(unix))]
    let terminate = std::future::pending::<()>();

    tokio::select! {
        () = ctrl_c => {}
        () = terminate => {}
    }
    tracing::info!("shutdown signal received");
    shutdown.cancel();
}
