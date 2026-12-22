//! # `ai_background_task`: tool runs that outlive the reply that queued them
//!
//! An AI application queues a typed job for one tool (`ffmpeg`, `ffprobe`,
//! `mkvmerge`, `mkvextract`, `bdinfo`, `frames`) over files a member
//! granted, and the task runner, a program on a machine with those tools,
//! claims it, builds the tool's command line from the job, runs it in a
//! sandbox and stores what it wrote. Whoever queues a task says what to do
//! and never how: no string it writes is passed to a program as an
//! argument. The crate has two halves:
//!
//! - feature `server`: the task table, the services, the gRPC handlers and
//!   the cron job that requeues tasks whose runner went away, which
//!   `app-server` runs;
//! - feature `runner`: the program's loop (`bin/ai-background-task-runner`),
//!   the command lines, the sandbox and the built-in `bdinfo`, which the
//!   runner calls as a function.
//!
//! [`model`] is what both halves speak, the typed job above all, and has no
//! feature.
//!
//! Inputs and the output directory come from `service_storage` grants (a
//! token, or a file an agent's script handed), redeemed when a task is
//! queued; the end of a task is reported through
//! `service_storage`'s `WorkEnded`, so the module that queued it is told
//! without this module knowing it.

#![deny(clippy::unwrap_used)]
#![deny(clippy::expect_used)]
#![deny(clippy::panic)]
#![warn(clippy::arithmetic_side_effects)]

pub mod model;

#[cfg(feature = "runner")]
pub mod runner;

#[cfg(feature = "server")]
pub mod entities;
#[cfg(feature = "server")]
pub mod error;
#[cfg(feature = "server")]
pub mod hooks;
#[cfg(feature = "server")]
pub mod permissions;
#[cfg(feature = "server")]
pub mod rpc;
#[cfg(feature = "server")]
pub mod services;
