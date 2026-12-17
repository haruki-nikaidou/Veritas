//! The arguments and results of the script objects that `mcp`'s DTOs don't
//! cover.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

/// What the caller may do now.
#[derive(Debug, Serialize)]
pub struct Permissions {
    /// Root passes every check.
    pub root: bool,
    /// Secret passes every read check.
    pub secret: bool,
    /// Organization-wide permission names, sorted.
    pub organization: Vec<String>,
    pub groups: Vec<GroupPermissions>,
}

/// The permissions held in a group and the groups under it.
#[derive(Debug, Serialize)]
pub struct GroupPermissions {
    pub group_id: String,
    pub permissions: Vec<String>,
}

/// The torrents.
#[derive(Debug, Serialize)]
pub struct Torrents {
    /// `false`: the list is the last one the agent reported.
    pub agent_connected: bool,
    /// Newest first.
    pub torrents: Vec<Torrent>,
}

#[derive(Debug, Serialize)]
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

#[derive(Debug, Serialize)]
pub struct Added {
    pub added: bool,
}

#[derive(Debug, Serialize)]
pub struct Done {
    pub ok: bool,
}
