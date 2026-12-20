//! # `ai_background_task`: tool runs that outlive the reply that queued them
//!
//! An AI application queues a run of one tool (`ffmpeg`, `ffprobe`,
//! `mkvmerge`, `mkvextract`, `bdinfo`) over files a member granted, and the
//! task runner, a program on a machine with those tools, claims it, runs the
//! tool in a sandbox and stores what it wrote. The crate has two halves:
//!
//! - feature `server`: the task table, the services, the gRPC handlers and
//!   the cron job that requeues tasks whose runner went away, which
//!   `app-server` runs;
//! - feature `runner`: the program's loop (`bin/ai-background-task-runner`),
//!   its sandbox and its built-in `bdinfo` tool.
//!
//! [`model`] is what both halves speak, and has no feature.
//!
//! Inputs and the output directory come from `service_storage` grants,
//! redeemed when a task is queued; the end of a task is reported through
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
