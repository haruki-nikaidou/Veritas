//! # `automation_script`: a sandboxed JavaScript runtime over host objects
//!
//! Runs JavaScript (boa) on a dedicated thread per session, as a REPL. The
//! only globals are `console`, the [`HostObject`]s and [`Namespace`]s handed
//! to [`ScriptSession::spawn`], with a [`FileSystem`] the VFD classes over
//! it and `show`, which puts a picture in the result, `describe`, which
//! documents them, and `print`, which puts a value in the result: no other
//! file, network, process or module access. A call that reaches the host
//! answers a Promise, and an input may `await` at its top.

#![deny(clippy::unwrap_used)]
#![deny(clippy::expect_used)]
#![deny(clippy::panic)]
#![warn(clippy::arithmetic_side_effects)]

mod calls;
mod convert;
mod declare;
mod files;
mod host;
mod input;
mod jobs;
mod memory;
mod namespace;
mod picture;
mod session;
mod vfd;

pub use files::{Child, FileFuture, FileSystem, Node};
pub use host::{Globals, HostError, HostFuture, HostObject, MethodSpec, api_index};
pub use memory::Allocator;
pub use namespace::{Class, Function, Namespace, Unpack, Unpacked};
pub use picture::Picture;
pub use session::{EvalOutput, Limits, Output, ScriptError, ScriptSession, SessionError};

#[cfg(test)]
#[global_allocator]
static ALLOCATOR: Allocator = Allocator;
