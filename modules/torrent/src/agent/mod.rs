//! The agent: the half of the torrent manager that runs beside qBittorrent.
//!
//! It polls qBittorrent's Web API, folds the partial answers into complete
//! records, and holds one bidirectional gRPC stream to `app-server`: state
//! goes up every poll, commands come down and are answered one at a time.
//! Copies of a torrent's files to the storage bucket run beside, one at a
//! time, across links. [`run`] is the whole of it; `bin/torrent-agent` only
//! wires it.
//!
//! [`run`] takes any [`Qbittorrent`], so a test can stand in for the real
//! [`QbitClient`].

mod copy;
mod merge;
mod preferences;
mod qbit;
mod sync;
mod uplink;

pub use qbit::{Poll, PollError, QbitClient, Version};
pub use sync::{SyncCategory, SyncData, SyncServerState, SyncTorrent};
pub use uplink::{AgentConfig, Qbittorrent, run};
