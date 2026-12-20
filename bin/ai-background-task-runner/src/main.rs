//! # `ai-background-task-runner`
//!
//! The program that runs background tasks: it dials out to `app-server`'s
//! `api` gRPC listener as a service account holding
//! `ai_background_task.runner`, claims one task at a time, reads its
//! inputs from and writes its outputs to the storage bucket with its own
//! key, and runs the tool in `bwrap` without network. Nothing connects to
//! it.
//!
//! Wiring only: the runner itself is `ai_background_task::runner`.

#![deny(clippy::unwrap_used)]
#![deny(clippy::expect_used)]
#![deny(clippy::panic)]
#![warn(clippy::arithmetic_side_effects)]

use ai_background_task::runner::{RunnerConfig, bdinfo};
use bucket_client::BucketArgs;
use clap::{Args, Parser, Subcommand, ValueEnum};
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::Duration;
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
    about = "Runs the Veritas home agent's background tasks",
    args_conflicts_with_subcommands = true,
    subcommand_negates_reqs = true
)]
struct Cli {
    #[command(subcommand)]
    command: Option<Command>,
    #[command(flatten)]
    run: RunArgs,
}

#[derive(Debug, Subcommand)]
enum Command {
    /// Claim and run tasks until stopped (the default).
    Run(Box<RunArgs>),
    /// Read a Blu-ray folder into `out/disc.json`; what the `bdinfo` tool
    /// runs inside the sandbox.
    Bdinfo(BdinfoArgs),
}

#[derive(Debug, Args)]
struct RunArgs {
    /// app-server's `api` gRPC listener, e.g. `https://grpc.example.com`.
    #[arg(long, env = "VERITAS_API_URL")]
    api_url: Url,

    /// A secret (`svc_…`) of a service account holding
    /// `ai_background_task.runner`.
    #[arg(long, env = "TASK_RUNNER_SECRET", hide_env_values = true)]
    secret: String,

    #[command(flatten)]
    bucket: BucketArgs,

    /// Where tasks' files are kept while they run.
    #[arg(long, env = "WORK_DIR", default_value_os_t = std::env::temp_dir())]
    work_dir: PathBuf,

    /// Milliseconds between two asks while nothing is queued; at least 250.
    #[arg(long, env = "POLL_INTERVAL_MS", default_value_t = 2000)]
    poll_interval_ms: u64,

    /// More paths a tool may read (repeatable).
    #[arg(
        long = "sandbox-ro-bind",
        env = "SANDBOX_RO_BIND",
        value_delimiter = ':'
    )]
    sandbox_ro_bind: Vec<PathBuf>,

    /// Log line format. The filter comes from `RUST_LOG` (default `info`).
    #[arg(long, env = "LOG_FORMAT", value_enum, default_value_t = LogFormat::Text)]
    log_format: LogFormat,
}

#[derive(Debug, Args)]
struct BdinfoArgs {
    /// Measure every stream, and write the classic report too.
    #[arg(long)]
    full: bool,
    /// Measure only these playlists (with `--full`).
    #[arg(long = "playlist")]
    playlists: Vec<String>,
    /// The disc folder: the one holding `BDMV`.
    disc: PathBuf,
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
    let cli = Cli::parse();
    match cli.command {
        Some(Command::Bdinfo(args)) => {
            match bdinfo::run(&args.disc, args.full, &args.playlists, Path::new("out")) {
                Ok(()) => ExitCode::SUCCESS,
                Err(error) => {
                    eprintln!("bdinfo: {error}");
                    ExitCode::FAILURE
                }
            }
        }
        Some(Command::Run(args)) => run(*args),
        None => run(cli.run),
    }
}

fn run(args: RunArgs) -> ExitCode {
    if let Err(error) = init_logging(args.log_format) {
        eprintln!("ai-background-task-runner: setting up logging: {error:#}");
        return ExitCode::FAILURE;
    }
    let Some(bucket) = args.bucket.settings() else {
        eprintln!("ai-background-task-runner: the storage bucket is not set");
        return ExitCode::from(2);
    };
    let store = match bucket_client::connect(&bucket) {
        Ok(store) => store,
        Err(error) => {
            eprintln!("ai-background-task-runner: the storage bucket cannot be used: {error}");
            return ExitCode::from(2);
        }
    };
    let runtime = match tokio::runtime::Runtime::new() {
        Ok(runtime) => runtime,
        Err(error) => {
            eprintln!("ai-background-task-runner: starting the runtime: {error}");
            return ExitCode::FAILURE;
        }
    };
    runtime.block_on(async {
        let shutdown = CancellationToken::new();
        tokio::spawn(cancel_on_signal(shutdown.clone()));
        let config = RunnerConfig {
            api_url: args.api_url,
            secret: args.secret,
            store,
            work_dir: args.work_dir,
            poll_interval: Duration::from_millis(args.poll_interval_ms).max(MIN_POLL_INTERVAL),
            ro_binds: args.sandbox_ro_bind,
        };
        match ai_background_task::runner::run(config, shutdown).await {
            Ok(()) => {
                tracing::info!("ai-background-task-runner stopped");
                ExitCode::SUCCESS
            }
            Err(error) => {
                tracing::error!(%error, "the runner cannot run");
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
