use opentelemetry::Context;
use opentelemetry::trace::{SpanContext, SpanId, TraceContextExt, TraceFlags, TraceId, TraceState};
use tracing::Span;
use tracing_opentelemetry::OpenTelemetrySpanExt;

/// A span's place in its trace: what another process needs to go on with
/// the trace.
///
/// There is none while OpenTelemetry is off, so nothing is sent then.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TraceContext {
    trace: TraceId,
    span: SpanId,
    flags: TraceFlags,
}

impl TraceContext {
    /// Length of [`to_bytes`](Self::to_bytes).
    pub const LENGTH: usize = 25;

    /// The current span's; `None` outside a span and while OpenTelemetry is
    /// off.
    pub fn current() -> Option<Self> {
        let context = Span::current().context();
        let span = context.span().span_context().clone();
        span.is_valid().then(|| Self {
            trace: span.trace_id(),
            span: span.span_id(),
            flags: span.trace_flags(),
        })
    }

    /// The trace ID, the span ID and the flags.
    pub fn to_bytes(self) -> [u8; Self::LENGTH] {
        let mut bytes = [0; Self::LENGTH];
        let (trace, rest) = bytes.split_at_mut(16);
        let (span, flags) = rest.split_at_mut(8);
        trace.copy_from_slice(&self.trace.to_bytes());
        span.copy_from_slice(&self.span.to_bytes());
        flags.copy_from_slice(&[self.flags.to_u8()]);
        bytes
    }

    /// What [`to_bytes`](Self::to_bytes) wrote; `None` for the zero IDs,
    /// which name no span.
    pub fn from_bytes(bytes: &[u8; Self::LENGTH]) -> Option<Self> {
        let (trace, rest) = bytes.split_first_chunk::<16>()?;
        let (span, flags) = rest.split_first_chunk::<8>()?;
        let trace = TraceId::from_bytes(*trace);
        let span = SpanId::from_bytes(*span);
        (trace != TraceId::INVALID && span != SpanId::INVALID).then(|| Self {
            trace,
            span,
            flags: TraceFlags::new(flags.first().copied().unwrap_or_default()),
        })
    }

    /// Make `span`, not entered yet, go on with the traces of `causes`: the
    /// first is its parent, the others are links.
    pub fn follow(span: &Span, causes: impl IntoIterator<Item = Self>) {
        let mut causes = causes.into_iter();
        let Some(parent) = causes.next() else {
            return;
        };
        let parent = Context::new().with_remote_span_context(parent.remote());
        // Fails only while OpenTelemetry is off or the span is filtered out.
        let _ = span.set_parent(parent);
        for cause in causes {
            span.add_link(cause.remote());
        }
    }

    fn remote(self) -> SpanContext {
        SpanContext::new(self.trace, self.span, self.flags, true, TraceState::NONE)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use opentelemetry::trace::TracerProvider;
    use opentelemetry_sdk::trace::{InMemorySpanExporter, SdkTracerProvider};
    use tracing::subscriber::with_default;
    use tracing_subscriber::layer::SubscriberExt;

    fn context(id: u8) -> TraceContext {
        let mut bytes = [id; TraceContext::LENGTH];
        bytes[TraceContext::LENGTH - 1] = 1;
        TraceContext::from_bytes(&bytes).unwrap()
    }

    #[test]
    fn bytes_round_trip_and_zero_ids_are_no_context() {
        let context = context(7);
        assert_eq!(TraceContext::from_bytes(&context.to_bytes()), Some(context));
        assert_eq!(TraceContext::from_bytes(&[0; TraceContext::LENGTH]), None);
    }

    #[test]
    fn there_is_no_context_without_opentelemetry() {
        with_default(tracing_subscriber::registry(), || {
            let _entered = tracing::info_span!("a").entered();
            assert_eq!(TraceContext::current(), None);
        });
    }

    #[test]
    fn a_span_goes_on_with_its_first_cause_and_links_the_others() {
        let exporter = InMemorySpanExporter::default();
        let provider = SdkTracerProvider::builder()
            .with_simple_exporter(exporter.clone())
            .build();
        let layer = tracing_opentelemetry::layer().with_tracer(provider.tracer("test"));
        with_default(tracing_subscriber::registry().with(layer), || {
            let span = tracing::info_span!("consume");
            TraceContext::follow(&span, [context(1), context(2)]);
            let _entered = span.entered();
            assert_eq!(
                TraceContext::current().map(|current| current.trace),
                Some(context(1).trace)
            );
        });
        let spans = exporter.get_finished_spans().unwrap();
        assert_eq!(spans[0].parent_span_id, context(1).span);
        assert_eq!(
            spans[0].links.links[0].span_context.trace_id(),
            context(2).trace
        );
    }

    #[test]
    fn a_detached_span_is_a_child_its_parent_does_not_wait_for() {
        let exporter = InMemorySpanExporter::default();
        let provider = SdkTracerProvider::builder()
            .with_simple_exporter(exporter.clone())
            .build();
        let layer = tracing_opentelemetry::layer().with_tracer(provider.tracer("test"));
        with_default(tracing_subscriber::registry().with(layer), || {
            let caller = tracing::info_span!("caller").entered();
            let task = crate::detached(tracing::info_span!(parent: None, "task"));
            drop(caller);
            let ended = exporter.get_finished_spans().unwrap();
            assert_eq!(ended.len(), 1);
            drop(task);
            let spans = exporter.get_finished_spans().unwrap();
            assert_eq!(spans[1].parent_span_id, ended[0].span_context.span_id());
        });
    }
}
