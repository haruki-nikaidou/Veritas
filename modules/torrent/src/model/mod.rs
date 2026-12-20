//! What the server and the agent say to each other, as plain data: the
//! domain form of `proto/torrent/api/common.proto` and `agent.proto`, field
//! for field. [`convert`] holds the only conversions to and from protobuf.
//!
//! Times are Unix seconds and speeds bytes per second, as qBittorrent
//! reports them.

pub mod convert;

use std::fmt;
use std::time::Duration;
use uuid::Uuid;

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
/// The most files one copy takes.
pub const MAX_COPY_FILES: usize = 2000;
/// How often the agent reports the bytes a copy uploaded.
pub const COPY_PROGRESS_EVERY: Duration = Duration::from_secs(5);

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

/// How qBittorrent lays out the files of a torrent it adds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ContentLayout {
    /// As the torrent lays them out.
    Original,
    /// Always in a folder named after the torrent.
    Subfolder,
    /// Never in a folder of the torrent's own.
    NoSubfolder,
}

/// The transports qBittorrent connects to peers with.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PeerProtocol {
    TcpAndUtp,
    Tcp,
    Utp,
}

/// Whether qBittorrent encrypts its connections to peers.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Encryption {
    /// Encrypt when the peer can; else connect in the clear.
    Prefer,
    /// Only encrypted connections.
    Require,
    Disable,
}

/// What qBittorrent does with a torrent that reached a share limit.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ShareLimitAction {
    Stop,
    /// Remove the torrent, keeping its files.
    Remove,
    RemoveWithFiles,
    SuperSeeding,
}

/// The preferences of qBittorrent the torrent manager shows and changes; its
/// Web UI, authentication and external programs are never among them.
///
/// Every field is optional: `None` in an answer, qBittorrent did not report
/// it (or reported a value with no counterpart here); `None` in a change, it
/// stays as it is. Speeds are bytes per second, 0 unlimited; a count of -1
/// is unlimited. A share limit is set with its `_enabled` flag, and only
/// read while enabled.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct QbPreferences {
    // Downloads.
    /// Not empty.
    pub save_path: Option<String>,
    /// Keep incomplete torrents in `temp_path`.
    pub temp_path_enabled: Option<bool>,
    pub temp_path: Option<String>,
    /// Add torrents without starting them.
    pub add_stopped: Option<bool>,
    pub add_to_top_of_queue: Option<bool>,
    /// Allocate the whole size of the files at once.
    pub preallocate_all: Option<bool>,
    /// Append `.!qB` to incomplete files.
    pub incomplete_files_ext: Option<bool>,
    /// New torrents take their category's save path.
    pub auto_tmm_enabled: Option<bool>,
    pub content_layout: Option<ContentLayout>,

    // Connection.
    /// 1 to 65535.
    pub listen_port: Option<i32>,
    /// UPnP / NAT-PMP port forwarding.
    pub upnp: Option<bool>,
    pub peer_protocol: Option<PeerProtocol>,
    pub max_connections: Option<i32>,
    pub max_connections_per_torrent: Option<i32>,
    pub max_uploads: Option<i32>,
    pub max_uploads_per_torrent: Option<i32>,

    // Speed.
    pub download_limit: Option<i64>,
    pub upload_limit: Option<i64>,
    pub alt_download_limit: Option<i64>,
    pub alt_upload_limit: Option<i64>,
    /// The limits apply to µTP too.
    pub limit_utp_rate: Option<bool>,
    /// The limits count transport overhead.
    pub limit_tcp_overhead: Option<bool>,
    /// The limits apply to peers on the LAN.
    pub limit_lan_peers: Option<bool>,

    // BitTorrent.
    pub dht: Option<bool>,
    pub pex: Option<bool>,
    /// Local peer discovery.
    pub lsd: Option<bool>,
    pub encryption: Option<Encryption>,
    pub anonymous_mode: Option<bool>,
    pub queueing_enabled: Option<bool>,
    pub max_active_downloads: Option<i32>,
    pub max_active_uploads: Option<i32>,
    pub max_active_torrents: Option<i32>,
    pub dont_count_slow_torrents: Option<bool>,
    pub max_ratio_enabled: Option<bool>,
    /// 0 or more.
    pub max_ratio: Option<f64>,
    pub max_seeding_time_enabled: Option<bool>,
    /// 0 or more.
    pub max_seeding_time_minutes: Option<i32>,
    pub share_limit_action: Option<ShareLimitAction>,
    /// Add `add_trackers` to new torrents.
    pub add_trackers_enabled: Option<bool>,
    /// One tracker URL per line.
    pub add_trackers: Option<String>,
}

/// What the server asks of the agent.
#[derive(Debug, Clone, PartialEq)]
pub enum Command {
    Add {
        source: TorrentSource,
        options: AddOptions,
    },
    Manage(ManageAction),
    GetDetail(InfoHash),
    GetPeers(InfoHash),
    GetPreferences,
    /// Change the preferences that are set; the rest stay as they are.
    SetPreferences(QbPreferences),
    /// Upload files of a torrent to the bucket; answered at once, ended by
    /// an [`AgentMessage::CopyResult`].
    Copy(CopyOrder),
}

/// A file of a torrent to upload.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CopyFile {
    /// Its index in the torrent.
    pub index: u32,
    /// Where it goes in the bucket.
    pub bucket_path: String,
    /// Its size, as the server last saw it.
    pub size: i64,
}

/// Files of one completed torrent to upload, in order.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CopyOrder {
    pub copy_id: Uuid,
    pub info_hash: InfoHash,
    pub files: Vec<CopyFile>,
}

/// Why the agent could not finish a copy.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CopyFailure {
    /// The agent has no key to the storage bucket.
    NoStorage,
    /// A file is not where qBittorrent says, or not under the torrent's
    /// folder.
    FileMissing,
    /// A file has another size than ordered.
    FileChanged,
    Upload,
}

/// A [`Command`] on the link, with the ID its answer repeats.
#[derive(Debug, Clone, PartialEq)]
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
    /// The answer to [`Command::GetPreferences`].
    Preferences(QbPreferences),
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
    Result {
        id: u64,
        outcome: CommandOutcome,
    },
    /// The bytes copy `copy_id` uploaded so far.
    CopyProgress {
        copy_id: Uuid,
        bytes_done: i64,
    },
    /// How copy `copy_id` ended.
    CopyResult {
        copy_id: Uuid,
        outcome: Result<(), CopyFailure>,
    },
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
