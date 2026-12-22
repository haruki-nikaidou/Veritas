//! The process's subscriber: log lines on stdout and, when `OTEL_ENABLED`
//! asks for it, spans to an OpenTelemetry collector.
//!
//! The exporter speaks OTLP over gRPC and reads OpenTelemetry's own
//! variables: `OTEL_EXPORTER_OTLP_ENDPOINT` (default
//! `http://localhost:4317`), `OTEL_EXPORTER_OTLP_HEADERS`,
//! `OTEL_TRACES_SAMPLER`, `OTEL_SERVICE_NAME`, `OTEL_RESOURCE_ATTRIBUTES`, …

mod split;

use anyhow::Context;
use clap::ValueEnum;
use clap::builder::BoolishValueParser;
use opentelemetry::trace::TracerProvider;
use opentelemetry_sdk::Resource;
use opentelemetry_sdk::trace::SdkTracerProvider;
use split::{Exported, LogLines};
use tracing::Subscriber;
use tracing::level_filters::LevelFilter;
use tracing_subscriber::layer::SubscriberExt;
use tracing_subscriber::registry::LookupSpan;
use tracing_subscriber::util::SubscriberInitExt;
use tracing_subscriber::{EnvFilter, Layer};

/// How a log line is written.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum LogFormat {
    /// Human-readable lines.
    Text,
    /// One JSON object per line, for log collectors.
    Json,
}

/// The settings of logging and tracing, the same in every binary.
#[derive(Debug, Clone, clap::Args)]
pub struct TelemetryArgs {
    /// Log line format. The filter comes from `RUST_LOG` (default `info`).
    #[arg(long, env = "LOG_FORMAT", value_enum, default_value_t = LogFormat::Text)]
    pub log_format: LogFormat,

    /// Export spans over OTLP/gRPC. The exporter reads the standard `OTEL_*`
    /// variables, e.g. `OTEL_EXPORTER_OTLP_ENDPOINT`.
    #[arg(
        long,
        env = "OTEL_ENABLED",
        default_value = "false",
        default_missing_value = "true",
        num_args = 0..=1,
        value_parser = BoolishValueParser::new()
    )]
    pub otel_enabled: bool,
}

/// The installed telemetry.
#[must_use = "spans still queued are lost unless `shutdown` sends them"]
pub struct Telemetry {
    provider: Option<SdkTracerProvider>,
}

impl Telemetry {
    /// Send the spans still queued, waiting a few seconds at most. Call it
    /// last, on a thread that may block, while the runtime [`init`] ran in
    /// is alive.
    pub fn shutdown(self) {
        if let Some(provider) = self.provider
            && let Err(error) = provider.shutdown()
        {
            tracing::warn!(%error, "some spans were not exported");
        }
    }
}

/// Install the global subscriber of the process `service`. Fails if
/// `RUST_LOG` is not a valid filter, the exporter's settings are not valid,
/// or a subscriber is already installed.
///
/// Must be called within a Tokio runtime, which the exporter's connection
/// runs on.
pub fn init(service: &'static str, args: &TelemetryArgs) -> anyhow::Result<Telemetry> {
    let filter = EnvFilter::builder()
        .with_default_directive(LevelFilter::INFO.into())
        .from_env()?;
    if !args.otel_enabled {
        tracing_subscriber::registry()
            .with(lines(args.log_format))
            .with(filter)
            .try_init()?;
        return Ok(Telemetry { provider: None });
    }
    let provider = provider(service).context("setting up the OpenTelemetry exporter")?;
    let spans = tracing_opentelemetry::layer()
        .with_tracer(provider.tracer(service))
        .with_threads(false);
    tracing_subscriber::registry()
        .with(Exported(spans))
        .with(LogLines::new(filter, lines(args.log_format)))
        .try_init()?;
    Ok(Telemetry {
        provider: Some(provider),
    })
}

/// The layer that writes log lines, over any subscriber.
fn lines<S>(format: LogFormat) -> Box<dyn Layer<S> + Send + Sync>
where
    S: Subscriber + for<'span> LookupSpan<'span>,
{
    match format {
        LogFormat::Text => tracing_subscriber::fmt::layer().boxed(),
        LogFormat::Json => tracing_subscriber::fmt::layer().json().boxed(),
    }
}

fn provider(service: &'static str) -> anyhow::Result<SdkTracerProvider> {
    let exporter = opentelemetry_otlp::SpanExporter::builder()
        .with_tonic()
        .build()?;
    let resource = Resource::builder();
    let resource = match std::env::var_os("OTEL_SERVICE_NAME") {
        Some(_) => resource,
        None => resource.with_service_name(service),
    };
    Ok(SdkTracerProvider::builder()
        .with_batch_exporter(exporter)
        .with_resource(resource.build())
        .build())
}

#[cfg(test)]
mod tests {
    use super::*;
    use clap::Parser;

    #[derive(Parser)]
    struct Cli {
        #[command(flatten)]
        telemetry: TelemetryArgs,
    }

    #[test]
    fn export_is_off_unless_asked_for() {
        let enabled = |args: &[&str]| {
            Cli::try_parse_from(args)
                .map(|cli| cli.telemetry.otel_enabled)
                .ok()
        };
        assert_eq!(enabled(&["x"]), Some(false));
        assert_eq!(enabled(&["x", "--otel-enabled"]), Some(true));
        assert_eq!(enabled(&["x", "--otel-enabled=0"]), Some(false));
        assert_eq!(enabled(&["x", "--otel-enabled=perhaps"]), None);
    }
}
