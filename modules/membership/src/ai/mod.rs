//! What AI may do here: this module's [`Toolset`](ai_toolset::Toolset)s,
//! which `app-server` hands to the MCP endpoint and to agents' scripts.
//!
//! An operation is an adapter like a gRPC handler, run as the caller the
//! transport authenticated: decode the argument, prove the caller's
//! permission, call the service, encode the result.
//!
//! - [`Directory`] (`directory`): the caller, its groups and their members.
//! - [`Permissions`] (`permissions`): what the caller may do.

mod directory;
pub mod dto;
mod permissions;

pub use directory::Directory;
pub use permissions::Permissions;
