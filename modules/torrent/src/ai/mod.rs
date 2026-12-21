//! What AI may do here: this module's [`Toolbox`](ai_toolset::Toolbox),
//! which `app-server` hands to the MCP endpoint and to agents' scripts.
//!
//! An operation is an adapter like a gRPC handler, run as the caller the
//! transport authenticated: decode the argument, prove the caller's
//! permission, call the service, encode the result.
//!
//! - [`Torrents`] (`torrents`): the torrents of the torrent manager.

pub mod dto;
mod torrents;

pub use torrents::Torrents;
