//! # `stream`: the family's streaming platform
//!
//! A member submits one AV1 video file for an episode of a title, from the
//! browser or as a `service_storage` grant (the home agent does that); the
//! server copies it into the platform's own bucket; the stream agent, a
//! program on a machine with ffmpeg, checks it and splits it into HLS by
//! copying, one playlist per track; members watch it in the stream web app,
//! which goes on where each of them stopped. Titles get their description
//! and cover from AniDB or TMDB. The crate has two halves:
//!
//! - feature `server`: the library, submission and watch tables, the
//!   platform bucket, the metadata providers, the services, the gRPC
//!   handlers, the cron jobs and the AI toolset, which `app-server` runs;
//! - feature `agent`: the stream agent's loop (`bin/stream-agent`), its
//!   checks and its ffmpeg command line.
//!
//! [`model`] is what both halves speak, and has no feature.
//!
//! The end of a granted submission is reported through `service_storage`'s
//! `WorkEnded`, so the module that submitted it is told without this module
//! knowing it.

#![deny(clippy::unwrap_used)]
#![deny(clippy::expect_used)]
#![deny(clippy::panic)]
#![warn(clippy::arithmetic_side_effects)]

pub mod model;

#[cfg(feature = "agent")]
pub mod agent;

#[cfg(feature = "server")]
pub mod ai;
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
#[cfg(feature = "server")]
pub mod utils;
