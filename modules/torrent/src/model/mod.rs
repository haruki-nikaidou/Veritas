//! What the server and the agent say to each other, as plain data: the
//! domain form of `proto/torrent/api/common.proto` and `agent.proto`, field
//! for field. [`convert`] holds the only conversions to and from protobuf.
//!
//! Times are Unix seconds and speeds bytes per second, as qBittorrent
//! reports them.

pub mod convert;

use std::fmt;
use std::time::Duration;

/// The largest `.torrent` file accepted.
pub const MAX_TORRENT_FILE_BYTES: usize = 8 * 1024 * 1024;
/// The largest gRPC message either side of the link, and the services taking
/// a `.torrent` file, decode.
pub const MAX_MESSAGE_BYTES: usize = 16 * 1024 * 1024;
/// How long the server waits for the agent to answer a command.
pub const COMMAND_TIMEOUT: Duration = Duration::from_secs(30);
/// The server ends a link that sends nothing for this long.
pub const LINK_IDLE_TIMEOUT: Duration = Duration::from_secs(30);
/// How long the server waits for the first message of a link.
pub const HELLO_TIMEOUT: Duration = Duration::from_secs(10);

/// qBittorrent's torrent ID: 40 lowercase hex digits.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[cfg_attr(
    feature = "server",
    derive(serde::Serialize, serde::Deserialize, sqlx::Type),
    serde(transparent),
    sqlx(transparent)
)]
pub struct InfoHash(String);

impl InfoHash {
    /// `hash` lowercased, if it is exactly 40 hex digits.
    pub fn parse(hash: &str) -> Option<Self> {
        (hash.len() == 40 && hash.bytes().all(|byte| byte.is_ascii_hexdigit()))
            .then(|| Self(hash.to_ascii_lowercase()))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for InfoHash {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

/// What a torrent is doing. The two names qBittorrent 4 and 5 give a stopped
/// torrent (`paused…`, `stopped…`) are one state here.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum TorrentState {
    /// qBittorrent's `unknown`, and any state this version does not know.
    #[default]
    Unknown,
    Error,
    MissingFiles,
    Uploading,
    StoppedUp,
    QueuedUp,
    StalledUp,
    CheckingUp,
    ForcedUp,
    Allocating,
    Downloading,
    MetaDl,
    StoppedDl,
    QueuedDl,
    StalledDl,
    CheckingDl,
    ForcedDl,
    CheckingResumeData,
    Moving,
}

/// A torrent as qBittorrent reports it.
#[derive(Debug, Clone, PartialEq)]
pub struct LiveTorrent {
    pub info_hash: InfoHash,
    pub name: String,
    pub state: TorrentState,
    /// 0 to 1.
    pub progress: f64,
    /// Bytes selected for download.
    pub size: i64,
    pub total_size: i64,
    pub downloaded: i64,
    pub uploaded: i64,
    pub amount_left: i64,
    pub download_speed: i64,
    pub upload_speed: i64,
    /// 8640000: unknown.
    pub eta_seconds: i64,
    pub ratio: f64,
    pub seeds_connected: i32,
    pub seeds_total: i32,
    pub leechers_connected: i32,
    pub leechers_total: i32,
    /// qBittorrent's category; empty: none.
    pub category: String,
    /// qBittorrent's tags.
    pub tags: Vec<String>,
    pub save_path: String,
    pub content_path: String,
    pub tracker: String,
    pub added_at: i64,
    /// Zero or less: not completed.
    pub completed_at: i64,
    pub last_activity_at: i64,
    /// Zero or less: unlimited.
    pub download_limit: i64,
    /// Zero or less: unlimited.
    pub upload_limit: i64,
    /// Queue position; zero or less: not queued.
    pub priority: i32,
    pub force_start: bool,
    pub sequential_download: bool,
    pub private: bool,
    pub availability: f64,
}

/// The totals of the qBittorrent instance.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct TransferInfo {
    pub download_speed: i64,
    pub upload_speed: i64,
    pub downloaded_session: i64,
    pub uploaded_session: i64,
    /// 0: unlimited.
    pub download_limit: i64,
    /// 0: unlimited.
    pub upload_limit: i64,
    pub alt_speed_enabled: bool,
    pub free_space: i64,
    /// `connected`, `firewalled` or `disconnected`.
    pub connection_status: String,
    pub dht_nodes: i64,
}

/// A category of qBittorrent: not one of the torrent manager's own.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct QbCategory {
    pub name: String,
    pub save_path: String,
}

/// Whether, and how eagerly, a file of a torrent is downloaded.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum FilePriority {
    DoNotDownload,
    #[default]
    Normal,
    High,
    Maximal,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Tracker {
    pub url: String,
    pub tier: i32,
    /// qBittorrent's 0 to 4.
    pub status: i32,
    pub message: String,
    pub peers: i32,
    pub seeds: i32,
    pub leechers: i32,
    pub downloaded: i32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct TorrentFile {
    pub index: u32,
    pub name: String,
    pub size: i64,
    pub progress: f64,
    pub priority: FilePriority,
    pub availability: f64,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct TorrentProperties {
    pub save_path: String,
    pub comment: String,
    pub created_by: String,
    pub created_at: i64,
    pub piece_size: i64,
    pub pieces_have: i32,
    pub pieces_total: i32,
    pub total_wasted: i64,
    pub time_elapsed_seconds: i64,
    pub seeding_time_seconds: i64,
    pub connections: i32,
    pub connections_limit: i32,
    pub download_speed_avg: i64,
    pub upload_speed_avg: i64,
    pub reannounce_seconds: i64,
}

/// What qBittorrent says about one torrent when asked.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct TorrentDetail {
    pub properties: TorrentProperties,
    pub trackers: Vec<Tracker>,
    pub files: Vec<TorrentFile>,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Peer {
    /// `ip:port`.
    pub address: String,
    pub client: String,
    pub country_code: String,
    pub connection: String,
    pub flags: String,
    pub progress: f64,
    pub download_speed: i64,
    pub upload_speed: i64,
    pub downloaded: i64,
    pub uploaded: i64,
    pub relevance: f64,
}

/// Where a torrent to add comes from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TorrentSource {
    /// The http(s) URL of a `.torrent` file, or a `magnet:` URI. qBittorrent
    /// fetches it.
    Url(String),
    /// A `.torrent` file.
    File { filename: String, data: Vec<u8> },
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct AddOptions {
    /// Empty: qBittorrent's default.
    pub save_path: String,
    /// qBittorrent's category; empty: none.
    pub category: String,
    pub tags: Vec<String>,
    /// Add without starting.
    pub stopped: bool,
    pub skip_checking: bool,
    pub sequential_download: bool,
    /// Empty: keep the torrent's name.
    pub rename: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum QueueMove {
    Top,
    Up,
    Down,
    Bottom,
}

/// One change to qBittorrent. `hashes` names the torrents acted on: exactly
/// one for `Rename` and `SetFilePriority`, none for `SetAltSpeed`,
/// `CreateCategory` and `RemoveCategory`, one or more otherwise.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ManageAction {
    pub hashes: Vec<InfoHash>,
    pub kind: ManageKind,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ManageKind {
    Start,
    Stop,
    ForceStart(bool),
    Recheck,
    Reannounce,
    Delete {
        delete_files: bool,
    },
    Rename(String),
    SetLocation(String),
    /// qBittorrent's category; empty clears it.
    SetCategory(String),
    AddTags(Vec<String>),
    RemoveTags(Vec<String>),
    /// 0: unlimited.
    SetLimits {
        download_limit: i64,
        upload_limit: i64,
    },
    SetFilePriority {
        indexes: Vec<u32>,
        priority: FilePriority,
    },
    MoveInQueue(QueueMove),
    SetAltSpeed(bool),
    CreateCategory(QbCategory),
    RemoveCategory(String),
}

/// What the server asks of the agent.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Command {
    Add {
        source: TorrentSource,
        options: AddOptions,
    },
    Manage(ManageAction),
    GetDetail(InfoHash),
    GetPeers(InfoHash),
}

/// A [`Command`] on the link, with the ID its answer repeats.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IssuedCommand {
    pub id: u64,
    pub command: Command,
}

/// The agent's answer to a [`Command`].
#[derive(Debug, Clone, PartialEq)]
pub enum CommandOutcome {
    Done,
    Detail(TorrentDetail),
    Peers(Vec<Peer>),
    /// qBittorrent refused or is unreachable: its own words.
    Error(String),
}

/// What the agent saw at one poll of qBittorrent.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct StateUpdate {
    /// `false`: every other field is unset.
    pub qbittorrent_reachable: bool,
    pub qbittorrent_version: String,
    /// `torrents` is every torrent; anything else is gone.
    pub full: bool,
    /// Complete records of the new or changed torrents.
    pub torrents: Vec<LiveTorrent>,
    pub removed: Vec<InfoHash>,
    /// `None`: unchanged.
    pub transfer: Option<TransferInfo>,
    /// `None`: unchanged; else every category.
    pub categories: Option<Vec<QbCategory>>,
    /// `None`: unchanged; else every tag.
    pub tags: Option<Vec<String>>,
}

/// The first message of a link.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct AgentHello {
    pub agent_version: String,
}

/// What the agent sends on the link.
#[derive(Debug, Clone, PartialEq)]
pub enum AgentMessage {
    Hello(AgentHello),
    State(StateUpdate),
    Result { id: u64, outcome: CommandOutcome },
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn forty_hex_digits_are_an_info_hash_lowercased() {
        let hash = InfoHash::parse("0123456789ABCDEFabcdef0123456789abcdef01");
        assert_eq!(
            hash.as_ref().map(InfoHash::as_str),
            Some("0123456789abcdefabcdef0123456789abcdef01")
        );
    }

    #[test]
    fn anything_else_is_not_an_info_hash() {
        for hash in [
            "",
            &"a".repeat(39),
            &"a".repeat(41),
            &format!("{}g", "a".repeat(39)),
            // 40 bytes, but not ASCII hex digits.
            &format!("{}é", "a".repeat(38)),
        ] {
            assert_eq!(InfoHash::parse(hash), None, "{hash}");
        }
    }
}
