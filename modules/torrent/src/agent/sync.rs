//! An answer of qBittorrent's `sync/maindata`, read as leniently as it is
//! written: after the first answer any field may be missing, and other
//! versions of qBittorrent add fields and torrent states. Nothing here is
//! required, and what is not named is ignored.

use serde::Deserialize;
use std::collections::HashMap;

/// One answer. Without `full_update` it holds only what changed since the
/// answer before it.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct SyncData {
    /// Sent back with the next request.
    pub rid: i64,
    /// This answer is everything, not the changes.
    pub full_update: bool,
    /// By torrent hash.
    pub torrents: HashMap<String, SyncTorrent>,
    pub torrents_removed: Vec<String>,
    /// By category name.
    pub categories: HashMap<String, SyncCategory>,
    pub categories_removed: Vec<String>,
    pub tags: Vec<String>,
    pub tags_removed: Vec<String>,
    pub server_state: Option<SyncServerState>,
}

/// The fields of a torrent the agent passes on, named as qBittorrent names
/// them. `None`: not in this answer.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct SyncTorrent {
    pub name: Option<String>,
    /// qBittorrent's name of the state, e.g. `stalledUP`.
    pub state: Option<String>,
    pub progress: Option<f64>,
    pub size: Option<i64>,
    pub total_size: Option<i64>,
    pub downloaded: Option<i64>,
    pub uploaded: Option<i64>,
    pub amount_left: Option<i64>,
    pub dlspeed: Option<i64>,
    pub upspeed: Option<i64>,
    pub eta: Option<i64>,
    pub ratio: Option<f64>,
    pub num_seeds: Option<i64>,
    pub num_complete: Option<i64>,
    pub num_leechs: Option<i64>,
    pub num_incomplete: Option<i64>,
    pub category: Option<String>,
    /// Joined with `, `.
    pub tags: Option<String>,
    pub save_path: Option<String>,
    pub content_path: Option<String>,
    pub tracker: Option<String>,
    pub added_on: Option<i64>,
    pub completion_on: Option<i64>,
    pub last_activity: Option<i64>,
    pub dl_limit: Option<i64>,
    pub up_limit: Option<i64>,
    pub priority: Option<i64>,
    pub force_start: Option<bool>,
    pub seq_dl: Option<bool>,
    /// qBittorrent sends `null` until it has the torrent's metadata.
    pub private: Option<bool>,
    pub availability: Option<f64>,
}

/// A category. Its name is its key in [`SyncData::categories`]: a change to
/// a category is sent without the name.
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct SyncCategory {
    #[serde(rename = "savePath")]
    pub save_path: Option<String>,
}

/// The totals of the instance. `None`: not in this answer.
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct SyncServerState {
    pub dl_info_speed: Option<i64>,
    pub up_info_speed: Option<i64>,
    pub dl_info_data: Option<i64>,
    pub up_info_data: Option<i64>,
    pub dl_rate_limit: Option<i64>,
    pub up_rate_limit: Option<i64>,
    pub use_alt_speed_limits: Option<bool>,
    pub free_space_on_disk: Option<i64>,
    pub connection_status: Option<String>,
    pub dht_nodes: Option<i64>,
}
