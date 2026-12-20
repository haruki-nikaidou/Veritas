//! # `torrent`: the torrent manager
//!
//! A web UI's backend for one qBittorrent instance, in two halves that share
//! this crate:
//!
//! - feature `server`: the tables, the search index, the services, the gRPC
//!   handlers and the AI toolset `app-server` runs (and `manage-tool`
//!   provisions), and the copies of a torrent's files into a member's
//!   storage;
//! - feature `agent`: the program beside qBittorrent (`bin/torrent-agent`),
//!   which polls it, holds one bidirectional stream to `app-server`, and
//!   uploads the files a copy names to the storage bucket.
//!
//! [`model`] is what both halves speak, and has no feature: the agent build
//! pulls in neither the database nor the other modules.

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
pub mod config;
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
