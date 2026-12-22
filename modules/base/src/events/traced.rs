//! Events that carry the trace they were published in.
//!
//! wakuwaku owns the headers of an Iggy message, so the
//! [`TraceContext`] travels behind the event's body: [`Publisher`] appends
//! it, and [`Continue`](crate::hooks::Continue) reads it back and runs the
//! handler in the publisher's trace. While OpenTelemetry is off nothing is
//! appended, and a body without one (published then, or by an older
//! version) is read as it is.
//!
//! The context is not part of the event: a handler never sees it, so it
//! can't end up in PostgreSQL with the event's data.

// The one place wakuwaku's own publisher is wrapped.
#![allow(clippy::disallowed_types)]

use kanau::message::{MessageDe, MessageSer};
use std::cmp::Ordering;
use std::sync::Arc;
use telemetry::{SpanName, TraceContext};
use wakuwaku::deps::iggy::prelude::IggyClient;
use wakuwaku::iggy::error::Error;
use wakuwaku::iggy::events::EventAlgebraicProperties;
use wakuwaku::iggy::partition::algebra::Algebra;
use wakuwaku::iggy::{Event, EventAtomicOrdering, EventBody, EventSemigroup, EventTypeTag};

/// Ends a body that carries a context. Some of its bytes never occur in
/// UTF-8, so no text at the end of an event reads as it.
const MARKER: [u8; 8] = *b"\xC0trace\xF5\xC1";

/// What a context adds to a body: itself, then [`MARKER`].
const TRAILER: usize = TraceContext::LENGTH + MARKER.len();

/// The event `T`, and the span that published it.
///
/// Two are equal when their events are: which span published an event is no
/// part of what happened, so it never keeps wakuwaku from reducing a run.
#[derive(Debug, Clone)]
pub struct Traced<T> {
    pub event: T,
    pub trace: Option<TraceContext>,
}

impl<T> Traced<T> {
    /// `event`, published by the current span.
    fn now(event: T) -> Self {
        Self {
            event,
            trace: TraceContext::current(),
        }
    }
}

impl<T: PartialEq> PartialEq for Traced<T> {
    fn eq(&self, other: &Self) -> bool {
        self.event == other.event
    }
}

impl<T: Eq> Eq for Traced<T> {}

impl<T: PartialOrd> PartialOrd for Traced<T> {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        self.event.partial_cmp(&other.event)
    }
}

impl<T: Ord> Ord for Traced<T> {
    fn cmp(&self, other: &Self) -> Ordering {
        self.event.cmp(&other.event)
    }
}

/// The combined event goes on with the first trace.
impl<T: EventSemigroup> EventSemigroup for Traced<T> {
    fn combine(self, other: Self) -> Self {
        Self {
            event: self.event.combine(other.event),
            trace: self.trace.or(other.trace),
        }
    }
}

impl<T: MessageSer> MessageSer for Traced<T> {
    type SerError = T::SerError;

    fn to_bytes(self) -> Result<Box<[u8]>, T::SerError> {
        let body = self.event.to_bytes()?;
        let Some(trace) = self.trace else {
            return Ok(body);
        };
        let mut body = body.into_vec();
        body.reserve_exact(TRAILER);
        body.extend_from_slice(&trace.to_bytes());
        body.extend_from_slice(&MARKER);
        Ok(body.into_boxed_slice())
    }
}

/// The body of an event, and the context behind it.
fn split(bytes: &[u8]) -> (&[u8], Option<TraceContext>) {
    bytes
        .strip_suffix(&MARKER)
        .and_then(|rest| rest.split_last_chunk())
        .map_or((bytes, None), |(body, trace)| {
            (body, TraceContext::from_bytes(trace))
        })
}

impl<T: MessageDe> MessageDe for Traced<T> {
    type DeError = T::DeError;

    fn from_bytes(bytes: &[u8]) -> Result<Self, T::DeError> {
        let (body, trace) = split(bytes);
        Ok(Self {
            event: T::from_bytes(body)?,
            trace,
        })
    }
}

impl<T: EventBody> EventBody for Traced<T> {}

/// The same event to Iggy: its topic, key, tag, ordering and algebra are
/// `T`'s.
impl<T> Event for Traced<T>
where
    T: EventBody + Event<Target = T>,
    T::Algebra: Algebra<Self>,
{
    const TYPE_TAG: EventTypeTag = T::TYPE_TAG;
    type Key = T::Key;
    type Algebra = T::Algebra;

    fn key(&self) -> T::Key {
        self.event.key()
    }

    fn atomic_ordering(&self) -> EventAtomicOrdering {
        self.event.atomic_ordering()
    }

    fn algebraic_properties(&self) -> EventAlgebraicProperties {
        self.event.algebraic_properties()
    }
}

/// Publishes events with the trace they happen in. Services use this one,
/// never `wakuwaku::iggy::Publisher`, whose events start a trace of their
/// own.
#[derive(Debug, Clone)]
pub struct Publisher(wakuwaku::iggy::Publisher);

impl Publisher {
    /// A publisher writing to the Iggy stream `stream`.
    pub fn new(client: Arc<IggyClient>, stream: &str) -> Result<Self, Error> {
        wakuwaku::iggy::Publisher::new(client, stream).map(Self)
    }

    /// See [`wakuwaku::iggy::Publisher::publish`].
    #[tracing::instrument(
        name = "Publish",
        skip_all,
        err,
        fields(otel.name = %SpanName::<T>::new("Publish:"), otel.kind = "producer")
    )]
    pub async fn publish<T>(&self, event: T) -> Result<(), Error>
    where
        T: EventBody + Event<Target = T>,
        T::Algebra: Algebra<Traced<T>>,
    {
        self.0.publish(Traced::now(event)).await
    }

    /// See [`wakuwaku::iggy::Publisher::publish_batch`].
    #[tracing::instrument(
        name = "Publish",
        skip_all,
        err,
        fields(otel.name = %SpanName::<T>::new("Publish:"), otel.kind = "producer")
    )]
    pub async fn publish_batch<T>(&self, events: impl IntoIterator<Item = T>) -> Result<(), Error>
    where
        T: EventBody + Event<Target = T>,
        T::Algebra: Algebra<Traced<T>>,
    {
        let trace = TraceContext::current();
        // Taken before the first await: a caller's borrowing iterator would
        // keep its future from being `Send`.
        let events: Vec<Traced<T>> = events
            .into_iter()
            .map(|event| Traced { event, trace })
            .collect();
        self.0.publish_batch(events).await
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::events::audit::{AuditAction, AuditRecord, AuditRecorded};

    fn event() -> AuditRecorded {
        AuditRecord::new(AuditAction::new("base.test.happened")).into()
    }

    fn trace() -> TraceContext {
        TraceContext::from_bytes(&[1; TraceContext::LENGTH]).unwrap()
    }

    fn bytes(trace: Option<TraceContext>) -> Box<[u8]> {
        let event = event();
        Traced { event, trace }.to_bytes().unwrap()
    }

    #[test]
    fn a_context_comes_back_with_its_event() {
        let event = event();
        let sent = Traced {
            event: event.clone(),
            trace: Some(trace()),
        };
        let read = Traced::<AuditRecorded>::from_bytes(&sent.to_bytes().unwrap()).unwrap();
        assert_eq!(read.event, event);
        assert_eq!(read.trace, Some(trace()));
    }

    #[test]
    fn without_a_context_the_bytes_are_the_events_own() {
        let event = event();
        let own = event.clone().to_bytes().unwrap();
        let traced = Traced {
            event: event.clone(),
            trace: None,
        };
        assert_eq!(traced.to_bytes().unwrap(), own);
        let read = Traced::<AuditRecorded>::from_bytes(&own).unwrap();
        assert_eq!((read.event, read.trace), (event, None));
    }

    #[test]
    fn a_cut_off_trailer_is_part_of_the_body() {
        let sent = bytes(Some(trace()));
        let cut = &sent[..sent.len() - 1];
        assert_eq!(split(cut), (cut, None));
        assert_eq!(split(&MARKER), (MARKER.as_slice(), None));
    }
}
