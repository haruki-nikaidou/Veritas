//! Two layers that take different events from one subscriber.
//!
//! `tracing-subscriber` has filters per layer for this, but they lose spans:
//! they keep in a thread-local what the last `enabled` decided, and one that
//! no span or event follows (`tracing::enabled!`, which sqlx asks on every
//! query) is taken for the decision of the next span. So [`LogLines`] decides
//! once for the whole subscriber what either layer wants, and each layer
//! leaves out the events it doesn't.
//!
//! Both get the same spans, those from `INFO` up whatever `RUST_LOG` says.
//! What runs inside a span the exporter was not shown would find no trace to
//! go on with ([`detached`](crate::detached)), and a more verbose level would
//! export the spans of the exporter's own connection, which make more.

use std::any::TypeId;
use tracing::level_filters::LevelFilter;
use tracing::span::{Attributes, Id, Record};
use tracing::subscriber::Interest;
use tracing::{Event, Level, Metadata, Subscriber};
use tracing_subscriber::EnvFilter;
use tracing_subscriber::layer::{Context, Layer};
use tracing_subscriber::registry::LookupSpan;

/// Whether a span or an event goes to the collector: everything from `INFO`
/// up, but the events of `rig`, one of which carries a model provider's own
/// text, which can echo a prompt.
fn exported(meta: &Metadata<'_>) -> bool {
    *meta.level() <= Level::INFO && (meta.is_span() || !meta.target().starts_with("rig"))
}

/// The exporter's layer `L`, without the events that are not [`exported`].
pub(super) struct Exported<L>(pub(super) L);

impl<S: Subscriber, L: Layer<S>> Layer<S> for Exported<L> {
    fn on_layer(&mut self, subscriber: &mut S) {
        self.0.on_layer(subscriber);
    }

    fn on_new_span(&self, attrs: &Attributes<'_>, id: &Id, ctx: Context<'_, S>) {
        self.0.on_new_span(attrs, id, ctx);
    }

    fn on_record(&self, id: &Id, values: &Record<'_>, ctx: Context<'_, S>) {
        self.0.on_record(id, values, ctx);
    }

    fn on_follows_from(&self, id: &Id, follows: &Id, ctx: Context<'_, S>) {
        self.0.on_follows_from(id, follows, ctx);
    }

    fn on_event(&self, event: &Event<'_>, ctx: Context<'_, S>) {
        if exported(event.metadata()) {
            self.0.on_event(event, ctx);
        }
    }

    fn on_enter(&self, id: &Id, ctx: Context<'_, S>) {
        self.0.on_enter(id, ctx);
    }

    fn on_exit(&self, id: &Id, ctx: Context<'_, S>) {
        self.0.on_exit(id, ctx);
    }

    fn on_close(&self, id: Id, ctx: Context<'_, S>) {
        self.0.on_close(id, ctx);
    }

    fn on_id_change(&self, old: &Id, new: &Id, ctx: Context<'_, S>) {
        self.0.on_id_change(old, new, ctx);
    }

    // A span's context is read by downcasting to the exporter's layer.
    // SAFETY: the pointer is the wrapped layer's own answer, which lives as
    // long as `self`.
    unsafe fn downcast_raw(&self, id: TypeId) -> Option<*const ()> {
        unsafe { self.0.downcast_raw(id) }
    }
}

/// The log's layer `L`, writing the events `RUST_LOG` lets through. The
/// outermost layer: it also lets in what is only [`exported`].
pub(super) struct LogLines<L> {
    filter: EnvFilter,
    lines: L,
}

impl<L> LogLines<L> {
    pub(super) const fn new(filter: EnvFilter, lines: L) -> Self {
        Self { filter, lines }
    }
}

impl<S, L> Layer<S> for LogLines<L>
where
    S: Subscriber + for<'span> LookupSpan<'span>,
    L: Layer<S>,
{
    fn on_layer(&mut self, subscriber: &mut S) {
        self.lines.on_layer(subscriber);
    }

    fn register_callsite(&self, meta: &'static Metadata<'static>) -> Interest {
        // The filter learns of the callsite either way.
        let logged = Layer::<S>::register_callsite(&self.filter, meta);
        if exported(meta) {
            Interest::always()
        } else if meta.is_span() {
            Interest::never()
        } else {
            logged
        }
    }

    fn enabled(&self, meta: &Metadata<'_>, ctx: Context<'_, S>) -> bool {
        exported(meta) || (meta.is_event() && Layer::enabled(&self.filter, meta, ctx))
    }

    fn max_level_hint(&self) -> Option<LevelFilter> {
        Layer::<S>::max_level_hint(&self.filter).map(|logged| logged.max(LevelFilter::INFO))
    }

    fn on_new_span(&self, attrs: &Attributes<'_>, id: &Id, ctx: Context<'_, S>) {
        Layer::on_new_span(&self.filter, attrs, id, ctx.clone());
        self.lines.on_new_span(attrs, id, ctx);
    }

    fn on_record(&self, id: &Id, values: &Record<'_>, ctx: Context<'_, S>) {
        Layer::on_record(&self.filter, id, values, ctx.clone());
        self.lines.on_record(id, values, ctx);
    }

    fn on_event(&self, event: &Event<'_>, ctx: Context<'_, S>) {
        if Layer::enabled(&self.filter, event.metadata(), ctx.clone()) {
            self.lines.on_event(event, ctx);
        }
    }

    fn on_enter(&self, id: &Id, ctx: Context<'_, S>) {
        Layer::on_enter(&self.filter, id, ctx.clone());
        self.lines.on_enter(id, ctx);
    }

    fn on_exit(&self, id: &Id, ctx: Context<'_, S>) {
        Layer::on_exit(&self.filter, id, ctx.clone());
        self.lines.on_exit(id, ctx);
    }

    fn on_close(&self, id: Id, ctx: Context<'_, S>) {
        Layer::on_close(&self.filter, id.clone(), ctx.clone());
        self.lines.on_close(id, ctx);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use opentelemetry::trace::TracerProvider;
    use opentelemetry_sdk::trace::{InMemorySpanExporter, SdkTracerProvider, SpanData};
    use std::sync::{Arc, Mutex};
    use tracing::subscriber::with_default;
    use tracing_subscriber::layer::SubscriberExt;

    #[derive(Clone, Default)]
    struct Written(Arc<Mutex<Vec<u8>>>);

    impl std::io::Write for Written {
        fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
            self.0.lock().unwrap().extend_from_slice(bytes);
            Ok(bytes.len())
        }

        fn flush(&mut self) -> std::io::Result<()> {
            Ok(())
        }
    }

    /// The spans exported and the lines logged under `RUST_LOG=filter` while
    /// `work` runs.
    fn run(filter: &str, work: impl FnOnce()) -> (Vec<SpanData>, String) {
        let exporter = InMemorySpanExporter::default();
        let provider = SdkTracerProvider::builder()
            .with_simple_exporter(exporter.clone())
            .build();
        let spans = tracing_opentelemetry::layer().with_tracer(provider.tracer("test"));
        let written = Written::default();
        let writer = written.clone();
        let lines = tracing_subscriber::fmt::layer()
            .with_ansi(false)
            .with_writer(move || writer.clone());
        let subscriber = tracing_subscriber::registry()
            .with(Exported(spans))
            .with(LogLines::new(EnvFilter::new(filter), lines));
        with_default(subscriber, work);
        let text = String::from_utf8(written.0.lock().unwrap().clone()).unwrap();
        (exporter.get_finished_spans().unwrap(), text)
    }

    #[test]
    fn asking_whether_a_level_is_enabled_loses_no_span() {
        for filter in ["info", "debug", "trace", "warn"] {
            let (spans, _) = run(filter, || {
                for _ in 0..3 {
                    let _asked = tracing::enabled!(target: "sqlx::query", Level::DEBUG);
                    let _asked = tracing::enabled!(target: "sqlx::query", Level::TRACE);
                    let _span = tracing::info_span!("query").entered();
                }
            });
            assert_eq!(spans.len(), 3, "RUST_LOG={filter}");
        }
    }

    #[test]
    fn a_verbose_log_exports_no_more_spans() {
        let (spans, lines) = run("trace", || {
            let _outer = tracing::info_span!("work").entered();
            let _inner = tracing::trace_span!("h2").entered();
            tracing::trace!("logged");
        });
        assert_eq!(spans.len(), 1);
        assert!(lines.contains("logged"));
    }

    #[test]
    fn a_quiet_log_keeps_the_spans() {
        let (spans, lines) = run("warn", || {
            let _span = tracing::info_span!("work").entered();
            tracing::info!("not logged");
            tracing::warn!("logged");
        });
        assert_eq!(spans.len(), 1);
        assert_eq!(spans[0].events.len(), 2);
        assert!(!lines.contains("not logged") && lines.contains("logged"));
    }

    #[test]
    fn debug_and_provider_text_is_logged_but_not_exported() {
        let (spans, lines) = run("debug", || {
            let _span = tracing::info_span!("work").entered();
            tracing::debug!("in full");
            tracing::warn!(target: "rig_core::providers", "the provider said");
        });
        assert!(spans[0].events.is_empty());
        assert!(lines.contains("in full") && lines.contains("the provider said"));
    }
}
