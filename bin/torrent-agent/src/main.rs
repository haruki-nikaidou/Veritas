//! # `torrent-agent`
//!
//! The program that runs beside qBittorrent. It polls qBittorrent's Web API
//! on localhost, dials out to `app-server`'s `api` gRPC listener as a
//! service account holding `torrents.agent`, and holds one stream there:
//! state goes up, commands come down. Nothing connects to it.
//!
//! Wiring only: the agent itself is `torrent::agent`.

#![deny(clippy::unwrap_used)]
#![deny(clippy::expect_used)]
#![deny(clippy::panic)]
#![warn(clippy::arithmetic_side_effects)]

use bucket_client::BucketArgs;
use clap::{Parser, ValueEnum};
use std::process::ExitCode;
use std::time::Duration;
use tokio_util::sync::CancellationToken;
use torrent::agent::{AgentConfig, QbitClient};
use tracing::level_filters::LevelFilter;
use tracing_subscriber::EnvFilter;
use tracing_subscriber::layer::SubscriberExt;
use tracing_subscriber::util::SubscriberInitExt;
use url::Url;

/// qBittorrent is not polled more often than this.
const MIN_POLL_INTERVAL: Duration = Duration::from_millis(250);

#[derive(Debug, Parser)]
#[command(
    version,
    about = "Links one qBittorrent to the Veritas torrent manager"
)]
struct Settings {
    /// app-server's `api` gRPC listener, e.g. `https://grpc.example.com`.
    #[arg(long, env = "VERITAS_API_URL")]
    api_url: Url,

    /// A secret (`svc_…`) of a service account holding `torrents.agent`.
    #[arg(long, env = "TORRENT_AGENT_SECRET", hide_env_values = true)]
    secret: String,

    /// qBittorrent's Web API. It must let clients on localhost in without
    /// authentication.
    #[arg(long, env = "QBITTORRENT_URL", default_value = "http://127.0.0.1:8080")]
    qbittorrent_url: Url,

    /// Milliseconds between two polls of qBittorrent; at least 250.
    #[arg(long, env = "POLL_INTERVAL_MS", default_value_t = 1000)]
    poll_interval_ms: u64,

    /// The storage bucket copies of a torrent's files go to. Without it,
    /// the agent works as before and fails every copy.
    #[command(flatten)]
    bucket: BucketArgs,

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

#[tokio::main]
async fn main() -> ExitCode {
    let settings = Settings::parse();
    if let Err(error) = init_logging(settings.log_format) {
        eprintln!("torrent-agent: setting up logging: {error:#}");
        return ExitCode::FAILURE;
    }

    let shutdown = CancellationToken::new();
    tokio::spawn(cancel_on_signal(shutdown.clone()));

    let store = match settings
        .bucket
        .settings()
        .map(|bucket| bucket_client::connect(&bucket))
    {
        None => None,
        Some(Ok(store)) => Some(store),
        Some(Err(error)) => {
            tracing::error!(%error, "the storage bucket cannot be used");
            return ExitCode::from(2);
        }
    };
    let config = AgentConfig {
        api_url: settings.api_url,
        secret: settings.secret,
        poll_interval: Duration::from_millis(settings.poll_interval_ms).max(MIN_POLL_INTERVAL),
        store,
    };
    let qbit = match QbitClient::new(&settings.qbittorrent_url) {
        Ok(qbit) => qbit,
        Err(error) => {
            tracing::error!(%error, "cannot build the qBittorrent client");
            return ExitCode::FAILURE;
        }
    };
    torrent::agent::run(config, qbit, shutdown).await;
    tracing::info!("torrent-agent stopped");
    ExitCode::SUCCESS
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
