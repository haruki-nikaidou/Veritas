//! # `automation_script`: a sandboxed JavaScript runtime over host objects
//!
//! Runs JavaScript (boa) on a dedicated thread per session. The only globals
//! are `console` and the [`HostObject`]s handed to [`ScriptSession::spawn`]:
//! no file, network, process or module access.

#![deny(clippy::unwrap_used)]
#![deny(clippy::expect_used)]
#![deny(clippy::panic)]
#![warn(clippy::arithmetic_side_effects)]

mod host;
mod session;

pub use host::{HostError, HostFuture, HostObject, MethodSpec, api_reference};
pub use session::{EvalOutput, Limits, ScriptError, ScriptSession};
