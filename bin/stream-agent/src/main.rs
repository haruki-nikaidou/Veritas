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
use clap::{Parser, ValueEnum};
use std::path::PathBuf;
use std::process::ExitCode;
use std::time::Duration;
use stream::agent::AgentConfig;
use tokio_util::sync::CancellationToken;
use tracing::level_filters::LevelFilter;
use tracing_subscriber::EnvFilter;
use tracing_subscriber::layer::SubscriberExt;
use tracing_subscriber::util::SubscriberInitExt;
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

    /// Log line format. The filter comes from `RUST_LOG` (default `info`).
    #[arg(long, env = "LOG_FORMAT", value_enum, default_value_t = LogFormat::Text)]
    log_format: LogFormat,
}

/// How a log line is written.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
enum LogFormat {
    /// Human-readable lines.
    Text,
    /// One JSON object per line, for log collectors.
    Json,
}

fn main() -> ExitCode {
    let args = Cli::parse();
    if let Err(error) = init_logging(args.log_format) {
        eprintln!("stream-agent: setting up logging: {error:#}");
        return ExitCode::FAILURE;
    }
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
    let runtime = match tokio::runtime::Runtime::new() {
        Ok(runtime) => runtime,
        Err(error) => {
            eprintln!("stream-agent: starting the runtime: {error}");
            return ExitCode::FAILURE;
        }
    };
    runtime.block_on(async {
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
    })
}

/// Install the global subscriber. Fails if `RUST_LOG` is not a valid filter.
fn init_logging(format: LogFormat) -> anyhow::Result<()> {
    let filter = EnvFilter::builder()
        .with_default_directive(LevelFilter::INFO.into())
        .from_env()?;
    let registry = tracing_subscriber::registry().with(filter);
    match format {
        LogFormat::Text => registry.with(tracing_subscriber::fmt::layer()).try_init()?,
        LogFormat::Json => registry
            .with(tracing_subscriber::fmt::layer().json())
            .try_init()?,
    }
    Ok(())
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
