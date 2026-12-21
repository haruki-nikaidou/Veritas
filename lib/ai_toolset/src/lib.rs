//! # `ai_toolset`: what a module offers AI
//!
//! A module exposes its operations to AI the way it exposes them to gRPC
//! clients: as thin adapters over its services, in its `ai` directory. This
//! crate is the contract between those adapters and the transports that
//! carry them to a model:
//!
//! - a [`Toolset`] is one named group of operations (`torrents`), each
//!   described by an [`OpSpec`];
//! - `mcp` serves every operation as the MCP tool
//!   `<toolset>_<operation>` (`torrents_add`);
//! - `ai_agent` gives agents' scripts each toolset as a global object
//!   (`torrents.add({…})`).
//!
//! `app-server` collects the toolsets into one [`Toolsets`] and hands it to
//! both. A module never names a transport, and a transport never names a
//! module.
//!
//! ## The permission gate
//!
//! An operation proves the caller's permission itself, as a gRPC handler
//! does. [`Toolset::permitted`] is the gate before that: the operations a
//! caller may use now. A transport shows a model only those, so the model's
//! context holds no operation it would be refused. The gate hides; the
//! proof inside the operation is what protects.
//!
//! ```ignore
//! impl Toolset for Torrents {
//!     fn namespace(&self) -> &'static str {
//!         "torrents"
//!     }
//!
//!     fn permitted<'a>(&'a self, caller: &'a Caller) -> ToolFuture<'a, Vec<&'static str>> {
//!         Box::pin(async move {
//!             let mut ops = Vec::new();
//!             if base::ai::permits::<_, Base>(&self.resolver, caller, Organization).await? {
//!                 ops.push("list");
//!             }
//!             Ok(ops)
//!         })
//!     }
//!
//!     fn call<'a>(&'a self, caller: &'a Caller, op: &'a str, args: Value) -> ToolFuture<'a, Value> {
//!         Box::pin(async move {
//!             match op {
//!                 "list" => self.list(caller).await,
//!                 _ => Err(ToolError::no_such_operation()),
//!             }
//!         })
//!     }
//!     // …
//! }
//! ```

#![deny(clippy::unwrap_used)]
#![deny(clippy::expect_used)]
#![deny(clippy::panic)]
#![warn(clippy::arithmetic_side_effects)]

mod spec;
mod toolset;
mod vfd;

pub use spec::{Effect, OpSpec, Schema};
pub use toolset::{ToolError, ToolFuture, Toolset, Toolsets, decode, encode};
pub use vfd::{ReadVfd, VFD_KEY, WriteVfd};
