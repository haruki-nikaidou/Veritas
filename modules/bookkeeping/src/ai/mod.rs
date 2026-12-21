//! What AI may do here: this module's [`Toolbox`](ai_toolset::Toolbox),
//! which `app-server` hands to the MCP endpoint and to agents' scripts.
//!
//! An operation is an adapter like a gRPC handler, run as the caller the
//! transport authenticated: decode the argument, prove the caller's
//! permission, call the service, encode the result. Every operation acts on
//! the caller's own books, even for a holder of
//! `bookkeeping.spend_control`.
//!
//! - [`Books`] (`bookkeeping`): the signed-in member's bookkeeping.

mod books;
pub mod dto;

pub use books::Books;
