//! # `telemetry`: spans that mean the same in every process
//!
//! - [`SpanName`]: the name of a span whose type is a generic parameter;
//! - [`record_identity`]: who a span works for;
//! - [`detached`]: the span of a task that outlives its caller;
//! - [`TraceContext`]: a span's place in its trace, to carry it to another
//!   process in an Iggy message or a Redis value. Never store one in
//!   PostgreSQL: a row outlives every trace;
//! - `setup` (feature `setup`, for the binaries): the subscriber, and the
//!   OTLP exporter that `OTEL_ENABLED` turns on.
//!
//! A span is written with `#[tracing::instrument(name = "…", skip_all, err)]`.
//! Its name is a prefix, then the type name of the input:
//!
//! | Span                         | Prefix                                   |
//! |------------------------------|------------------------------------------|
//! | a PostgreSQL query           | `SQL:FindMember`                         |
//! | a transaction                | `SQL-Transaction:CreateMemberFlow`       |
//! | a Redis query                | `Redis:TakeTicket`                       |
//! | a service operation          | `Service:CreateMember`                   |
//! | an event handler             | `Hook:MemberSuspended`                   |
//! | a cron job                   | `Cron:ExpireSessionsJob`                 |
//! | publishing, consuming events | `Publish:MemberSuspended`, `Consume:…`   |
//! | a gRPC handler               | `grpc:MemberService.CreateMember`        |
//! | an HTTP handler              | `restful:/token`, `restful:/a/:id`       |
//! | an MCP tool call             | `mcp:torrents_list`                      |
//! | an AI operation              | `Tool:torrents_list`                     |

#![deny(clippy::unwrap_used)]
#![deny(clippy::expect_used)]
#![deny(clippy::panic)]
#![warn(clippy::arithmetic_side_effects)]

mod context;
mod name;
#[cfg(feature = "setup")]
pub mod setup;

pub use context::TraceContext;
pub use name::SpanName;

use std::fmt::Display;
use tracing::Span;

/// `span`, made with `parent: None`, as a child of the current span that may
/// outlive it: for a task that goes on after its caller has answered.
///
/// `tracing` keeps a span open until its children are closed, so an ordinary
/// child would add the task's time to the caller's.
pub fn detached(span: Span) -> Span {
    TraceContext::follow(&span, TraceContext::current());
    span
}

/// The span field that says who the work is done for.
pub const IDENTITY: &str = "identity";

/// Record `identity`, the member or service account the current span works
/// for, once it is known. The span must declare the field:
/// `fields(identity = tracing::field::Empty)`; on any other it does nothing.
pub fn record_identity(identity: impl Display) {
    Span::current().record(IDENTITY, tracing::field::display(identity));
}
