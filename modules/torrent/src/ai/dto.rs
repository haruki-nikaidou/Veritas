//! The arguments and results of the operations.

use ai_toolset::WriteVfd;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use service_storage::services::grant::Grant;
use std::collections::BTreeMap;

/// The torrents.
#[derive(Debug, Serialize, JsonSchema)]
pub struct Torrents {
    /// `false`: the list is the last one the agent reported.
    pub agent_connected: bool,
    /// `list`: newest first; `search`: best match first.
    pub torrents: Vec<Torrent>,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct Torrent {
    pub info_hash: String,
    /// The torrent's name in qBittorrent.
    pub name: String,
    /// The title members gave it; unset: none.
    pub title: Option<String>,
    /// The torrent manager's category members filed it under; unset: none.
    pub category: Option<String>,
    /// Free-form names and values members gave it.
    pub attributes: BTreeMap<String, String>,
    /// qBittorrent's state, e.g. `Downloading`, `StoppedUp`.
    pub state: String,
    /// 0 to 1.
    pub progress: f64,
    /// Bytes selected for download.
    pub size: i64,
    /// qBittorrent's own category; empty: none.
    pub qb_category: String,
    /// qBittorrent's tags.
    pub tags: Vec<String>,
    /// Unix seconds.
    pub added_at: i64,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct SearchArgs {
    /// Words to look for. Typos and the beginning of a word match.
    pub query: String,
    /// At most this many torrents, 1 to 100; unset: 20.
    pub limit: Option<u32>,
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
    /// The DirectoryVFD to copy into.
    pub into: WriteVfd<Grant>,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct CopyStartedDto {
    pub copy_id: String,
    pub files: Vec<CopiedFileDto>,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct CopiedFileDto {
    pub index: u32,
    /// Where it is stored, relative to the directory `into`.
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
