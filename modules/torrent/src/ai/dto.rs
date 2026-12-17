//! The arguments and results of the operations.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

/// The torrents.
#[derive(Debug, Serialize, JsonSchema)]
pub struct Torrents {
    /// `false`: the list is the last one the agent reported.
    pub agent_connected: bool,
    /// Newest first.
    pub torrents: Vec<Torrent>,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct Torrent {
    pub info_hash: String,
    pub name: String,
    /// qBittorrent's state, e.g. `Downloading`, `StoppedUp`.
    pub state: String,
    /// 0 to 1.
    pub progress: f64,
    /// Bytes selected for download.
    pub size: i64,
    /// qBittorrent's category; empty: none.
    pub category: String,
    pub tags: Vec<String>,
    /// Unix seconds.
    pub added_at: i64,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct AddTorrentArgs {
    /// The http(s) URL of a `.torrent` file, or a `magnet:` URI.
    pub url: String,
    /// qBittorrent's category; unset: none.
    pub category: Option<String>,
    pub tags: Option<Vec<String>>,
    /// Add without starting.
    pub stopped: Option<bool>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct HashesArgs {
    /// Info-hashes of the torrents.
    pub hashes: Vec<String>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct RemoveTorrentsArgs {
    /// Info-hashes of the torrents.
    pub hashes: Vec<String>,
    /// Also delete the downloaded files; unset: keep them.
    pub delete_files: Option<bool>,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct Added {
    pub added: bool,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct Done {
    pub ok: bool,
}
