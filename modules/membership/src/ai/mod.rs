//! What AI may do here: this module's [`Toolbox`](ai_toolset::Toolbox)es,
//! which `app-server` hands to the MCP endpoint and to agents' scripts.
//!
//! An operation is an adapter like a gRPC handler: it declares the rule it
//! is guarded by and the [`scope`] of what the rule is about, and runs with
//! the proof of that rule, calling the service.
//!
//! - [`Directory`] (`directory`): the caller, its groups and their members.
//! - [`Permissions`] (`permissions`): what the caller may do.

mod directory;
pub mod dto;
mod permissions;
pub mod scope;

pub use directory::Directory;
pub use permissions::Permissions;
