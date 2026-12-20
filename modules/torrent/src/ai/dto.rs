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

#[derive(Debug, Deserialize, JsonSchema)]
pub struct InfoHashArgs {
    pub info_hash: String,
}

/// The files of a torrent.
#[derive(Debug, Serialize, JsonSchema)]
pub struct TorrentFiles {
    pub files: Vec<TorrentFileDto>,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct TorrentFileDto {
    /// What `copy` takes.
    pub index: u32,
    /// Its path in the torrent, `/`-separated.
    pub path: String,
    /// Bytes.
    pub size: i64,
    /// Downloaded whole: only such a file can be copied.
    pub complete: bool,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct CopyArgs {
    pub info_hash: String,
    /// Indexes from `files`, at most 2000.
    pub files: Vec<u32>,
    /// A write grant from `files.grant` naming a directory.
    pub grant: String,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct CopyStartedDto {
    pub copy_id: String,
    pub files: Vec<CopiedFileDto>,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct CopiedFileDto {
    pub index: u32,
    /// Where it is stored, relative to the granted directory.
    pub path: String,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct CopyIdArgs {
    pub copy_id: String,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct CopyStatus {
    /// `running`, `succeeded` or `failed`.
    pub state: String,
    pub bytes_done: i64,
    pub bytes_total: i64,
    /// Why it failed; unset unless failed.
    pub failure: Option<String>,
}
