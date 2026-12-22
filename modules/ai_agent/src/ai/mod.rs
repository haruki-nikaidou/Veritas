//! What AI may do with this module's own data: its
//! [`Toolbox`](ai_toolset::Toolbox), which `app-server` hands to the MCP
//! endpoint and to agents' scripts like every other module's. No other
//! module's operation belongs here.
//!
//! - [`Bugs`] (`bugs`): the bug reports agents file about Veritas's tools.

mod bugs;
pub mod dto;

pub use bugs::Bugs;
