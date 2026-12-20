//! The model to and from protobuf (`app.torrent.api`). These are the only
//! conversions: the gRPC handlers and the agent both use them.
//!
//! Encoding never fails. Decoding fails with [`InvalidMessage`] on a missing
//! oneof, an unknown enum value (an optional one included, when set) or a
//! string that is not an info-hash; a message with only plain fields
//! decodes with `From`.

use super::{
    AddOptions, AgentHello, AgentMessage, Command, CommandOutcome, ContentLayout, CopyFailure,
    CopyFile, CopyOrder, Encryption, FilePriority, InfoHash, IssuedCommand, LiveTorrent,
    ManageAction, ManageKind, Peer, PeerProtocol, QbCategory, QbPreferences, QueueMove,
    ShareLimitAction, StateUpdate, TorrentDetail, TorrentFile, TorrentProperties, TorrentSource,
    TorrentState, Tracker, TransferInfo,
};
use app_protobuf::torrent::api as pb;
use uuid::Uuid;

/// A message that does not say what its type requires.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[error("malformed torrent message")]
pub struct InvalidMessage;

/// Both directions for a message whose fields are plain and named alike.
macro_rules! mirror {
    ($domain:ident, $pb:ident { $($field:ident),+ $(,)? }) => {
        impl From<$domain> for pb::$pb {
            fn from(value: $domain) -> Self {
                Self { $($field: value.$field),+ }
            }
        }

        impl From<pb::$pb> for $domain {
            fn from(value: pb::$pb) -> Self {
                Self { $($field: value.$field),+ }
            }
        }
    };
}

/// Both directions for an enum whose variants pair up one to one.
macro_rules! mirror_enum {
    ($domain:ident, $pb:ident { $($variant:ident => $pb_variant:ident),+ $(,)? }) => {
        impl From<$domain> for pb::$pb {
            fn from(value: $domain) -> Self {
                match value {
                    $($domain::$variant => Self::$pb_variant),+
                }
            }
        }

        impl From<$domain> for i32 {
            fn from(value: $domain) -> Self {
                pb::$pb::from(value).into()
            }
        }

        impl TryFrom<i32> for $domain {
            type Error = InvalidMessage;

            fn try_from(value: i32) -> Result<Self, InvalidMessage> {
                match pb::$pb::try_from(value).map_err(|_| InvalidMessage)? {
                    $(pb::$pb::$pb_variant => Ok(Self::$variant),)+
                    #[allow(unreachable_patterns)]
                    _ => Err(InvalidMessage),
                }
            }
        }
    };
}

mirror!(
    TransferInfo,
    TransferInfo {
        download_speed,
        upload_speed,
        downloaded_session,
        uploaded_session,
        download_limit,
        upload_limit,
        alt_speed_enabled,
        free_space,
        connection_status,
        dht_nodes,
    }
);
mirror!(QbCategory, QbCategory { name, save_path });
mirror!(
    Tracker,
    Tracker {
        url,
        tier,
        status,
        message,
        peers,
        seeds,
        leechers,
        downloaded,
    }
);
mirror!(
    TorrentProperties,
    TorrentProperties {
        save_path,
        comment,
        created_by,
        created_at,
        piece_size,
        pieces_have,
        pieces_total,
        total_wasted,
        time_elapsed_seconds,
        seeding_time_seconds,
        connections,
        connections_limit,
        download_speed_avg,
        upload_speed_avg,
        reannounce_seconds,
    }
);
mirror!(
    Peer,
    Peer {
        address,
        client,
        country_code,
        connection,
        flags,
        progress,
        download_speed,
        upload_speed,
        downloaded,
        uploaded,
        relevance,
    }
);
mirror!(
    AddOptions,
    AddOptions {
        save_path,
        category,
        tags,
        stopped,
        skip_checking,
        sequential_download,
        rename,
    }
);
mirror!(AgentHello, AgentHello { agent_version });

mirror_enum!(
    TorrentState,
    TorrentState {
        Unknown => Unspecified,
        Error => Error,
        MissingFiles => MissingFiles,
        Uploading => Uploading,
        StoppedUp => StoppedUp,
        QueuedUp => QueuedUp,
        StalledUp => StalledUp,
        CheckingUp => CheckingUp,
        ForcedUp => ForcedUp,
        Allocating => Allocating,
        Downloading => Downloading,
        MetaDl => MetaDl,
        StoppedDl => StoppedDl,
        QueuedDl => QueuedDl,
        StalledDl => StalledDl,
        CheckingDl => CheckingDl,
        ForcedDl => ForcedDl,
        CheckingResumeData => CheckingResumeData,
        Moving => Moving,
    }
);
mirror_enum!(
    FilePriority,
    FilePriority {
        DoNotDownload => DoNotDownload,
        Normal => Normal,
        High => High,
        Maximal => Maximal,
    }
);
// `QUEUE_MOVE_UNSPECIFIED` has no counterpart: it fails to decode.
mirror_enum!(
    QueueMove,
    QueueMove {
        Top => Top,
        Up => Up,
        Down => Down,
        Bottom => Bottom,
    }
);
// The `*_UNSPECIFIED` values of the four below have no counterpart either.
mirror_enum!(
    ContentLayout,
    ContentLayout {
        Original => Original,
        Subfolder => Subfolder,
        NoSubfolder => NoSubfolder,
    }
);
mirror_enum!(
    PeerProtocol,
    PeerProtocol {
        TcpAndUtp => TcpAndUtp,
        Tcp => Tcp,
        Utp => Utp,
    }
);
mirror_enum!(
    Encryption,
    Encryption {
        Prefer => Prefer,
        Require => Require,
        Disable => Disable,
    }
);
mirror_enum!(
    ShareLimitAction,
    ShareLimitAction {
        Stop => Stop,
        Remove => Remove,
        RemoveWithFiles => RemoveWithFiles,
        SuperSeeding => SuperSeeding,
    }
);

/// Both directions for [`QbPreferences`]: its plain fields move as they are,
/// its optional enums decode with the `TryFrom<i32>` of `mirror_enum!`.
macro_rules! preferences {
    (plain { $($plain:ident),+ $(,)? } enums { $($enum:ident),+ $(,)? }) => {
        impl From<QbPreferences> for pb::QbPreferences {
            fn from(value: QbPreferences) -> Self {
                Self {
                    $($plain: value.$plain,)+
                    $($enum: value.$enum.map(i32::from),)+
                }
            }
        }

        impl TryFrom<pb::QbPreferences> for QbPreferences {
            type Error = InvalidMessage;

            fn try_from(value: pb::QbPreferences) -> Result<Self, InvalidMessage> {
                Ok(Self {
                    $($plain: value.$plain,)+
                    $($enum: value.$enum.map(TryInto::try_into).transpose()?,)+
                })
            }
        }
    };
}

preferences!(
    plain {
        save_path,
        temp_path_enabled,
        temp_path,
        add_stopped,
        add_to_top_of_queue,
        preallocate_all,
        incomplete_files_ext,
        auto_tmm_enabled,
        listen_port,
        upnp,
        max_connections,
        max_connections_per_torrent,
        max_uploads,
        max_uploads_per_torrent,
        download_limit,
        upload_limit,
        alt_download_limit,
        alt_upload_limit,
        limit_utp_rate,
        limit_tcp_overhead,
        limit_lan_peers,
        dht,
        pex,
        lsd,
        anonymous_mode,
        queueing_enabled,
        max_active_downloads,
        max_active_uploads,
        max_active_torrents,
        dont_count_slow_torrents,
        max_ratio_enabled,
        max_ratio,
        max_seeding_time_enabled,
        max_seeding_time_minutes,
        add_trackers_enabled,
        add_trackers,
    }
    enums {
        content_layout,
        peer_protocol,
        encryption,
        share_limit_action,
    }
);

fn info_hash(hash: &str) -> Result<InfoHash, InvalidMessage> {
    InfoHash::parse(hash).ok_or(InvalidMessage)
}

fn info_hashes(hashes: &[String]) -> Result<Vec<InfoHash>, InvalidMessage> {
    hashes.iter().map(|hash| info_hash(hash)).collect()
}

fn strings(hashes: Vec<InfoHash>) -> Vec<String> {
    hashes.into_iter().map(|hash| hash.0).collect()
}

/// The fields of a torrent that are the same type on both sides, moved from
/// `$from` into a `$to` that also gets the fields given in the braces.
macro_rules! torrent {
    ($from:ident => $to:ident { $($field:ident: $value:expr),+ $(,)? }) => {
        $to {
            $($field: $value,)+
            name: $from.name,
            progress: $from.progress,
            size: $from.size,
            total_size: $from.total_size,
            downloaded: $from.downloaded,
            uploaded: $from.uploaded,
            amount_left: $from.amount_left,
            download_speed: $from.download_speed,
            upload_speed: $from.upload_speed,
            eta_seconds: $from.eta_seconds,
            ratio: $from.ratio,
            seeds_connected: $from.seeds_connected,
            seeds_total: $from.seeds_total,
            leechers_connected: $from.leechers_connected,
            leechers_total: $from.leechers_total,
            category: $from.category,
            tags: $from.tags,
            save_path: $from.save_path,
            content_path: $from.content_path,
            tracker: $from.tracker,
            added_at: $from.added_at,
            completed_at: $from.completed_at,
            last_activity_at: $from.last_activity_at,
            download_limit: $from.download_limit,
            upload_limit: $from.upload_limit,
            priority: $from.priority,
            force_start: $from.force_start,
            sequential_download: $from.sequential_download,
            private: $from.private,
            availability: $from.availability,
        }
    };
}

impl From<LiveTorrent> for pb::Torrent {
    fn from(torrent: LiveTorrent) -> Self {
        torrent!(torrent => Self {
            info_hash: torrent.info_hash.0,
            state: torrent.state.into(),
        })
    }
}

impl TryFrom<pb::Torrent> for LiveTorrent {
    type Error = InvalidMessage;

    fn try_from(torrent: pb::Torrent) -> Result<Self, InvalidMessage> {
        Ok(torrent!(torrent => Self {
            info_hash: info_hash(&torrent.info_hash)?,
            state: torrent.state.try_into()?,
        }))
    }
}

impl From<TorrentFile> for pb::TorrentFile {
    fn from(file: TorrentFile) -> Self {
        Self {
            index: file.index,
            name: file.name,
            size: file.size,
            progress: file.progress,
            priority: file.priority.into(),
            availability: file.availability,
        }
    }
}

impl TryFrom<pb::TorrentFile> for TorrentFile {
    type Error = InvalidMessage;

    fn try_from(file: pb::TorrentFile) -> Result<Self, InvalidMessage> {
        Ok(Self {
            index: file.index,
            name: file.name,
            size: file.size,
            progress: file.progress,
            priority: file.priority.try_into()?,
            availability: file.availability,
        })
    }
}

impl From<TorrentDetail> for pb::TorrentDetail {
    fn from(detail: TorrentDetail) -> Self {
        Self {
            properties: Some(detail.properties.into()),
            trackers: detail.trackers.into_iter().map(Into::into).collect(),
            files: detail.files.into_iter().map(Into::into).collect(),
        }
    }
}

impl TryFrom<pb::TorrentDetail> for TorrentDetail {
    type Error = InvalidMessage;

    fn try_from(detail: pb::TorrentDetail) -> Result<Self, InvalidMessage> {
        Ok(Self {
            properties: detail.properties.unwrap_or_default().into(),
            trackers: detail.trackers.into_iter().map(Into::into).collect(),
            files: detail
                .files
                .into_iter()
                .map(TryInto::try_into)
                .collect::<Result<_, _>>()?,
        })
    }
}

impl From<TorrentSource> for pb::TorrentSource {
    fn from(source: TorrentSource) -> Self {
        use pb::torrent_source::Kind;
        Self {
            kind: Some(match source {
                TorrentSource::Url(url) => Kind::Url(url),
                TorrentSource::File { filename, data } => {
                    Kind::File(pb::TorrentFileUpload { filename, data })
                }
            }),
        }
    }
}

impl TryFrom<pb::TorrentSource> for TorrentSource {
    type Error = InvalidMessage;

    fn try_from(source: pb::TorrentSource) -> Result<Self, InvalidMessage> {
        use pb::torrent_source::Kind;
        match source.kind.ok_or(InvalidMessage)? {
            Kind::Url(url) => Ok(Self::Url(url)),
            Kind::File(file) => Ok(Self::File {
                filename: file.filename,
                data: file.data,
            }),
        }
    }
}

impl From<ManageAction> for pb::ManageAction {
    fn from(action: ManageAction) -> Self {
        use pb::manage_action::Kind;
        let kind = match action.kind {
            ManageKind::Start => Kind::Start(()),
            ManageKind::Stop => Kind::Stop(()),
            ManageKind::ForceStart(on) => Kind::ForceStart(on),
            ManageKind::Recheck => Kind::Recheck(()),
            ManageKind::Reannounce => Kind::Reannounce(()),
            ManageKind::Delete { delete_files } => Kind::Delete(pb::DeleteAction { delete_files }),
            ManageKind::Rename(name) => Kind::Rename(name),
            ManageKind::SetLocation(path) => Kind::SetLocation(path),
            ManageKind::SetCategory(category) => Kind::SetCategory(category),
            ManageKind::AddTags(tags) => Kind::AddTags(pb::TagList { tags }),
            ManageKind::RemoveTags(tags) => Kind::RemoveTags(pb::TagList { tags }),
            ManageKind::SetLimits {
                download_limit,
                upload_limit,
            } => Kind::SetLimits(pb::SpeedLimits {
                download_limit,
                upload_limit,
            }),
            ManageKind::SetFilePriority { indexes, priority } => {
                Kind::SetFilePriority(pb::FilePriorityAction {
                    indexes,
                    priority: priority.into(),
                })
            }
            ManageKind::MoveInQueue(direction) => Kind::MoveInQueue(direction.into()),
            ManageKind::SetAltSpeed(on) => Kind::SetAltSpeed(on),
            ManageKind::CreateCategory(category) => Kind::CreateCategory(category.into()),
            ManageKind::RemoveCategory(name) => Kind::RemoveCategory(name),
        };
        Self {
            info_hashes: strings(action.hashes),
            kind: Some(kind),
        }
    }
}

impl TryFrom<pb::ManageAction> for ManageAction {
    type Error = InvalidMessage;

    fn try_from(action: pb::ManageAction) -> Result<Self, InvalidMessage> {
        use pb::manage_action::Kind;
        let kind = match action.kind.ok_or(InvalidMessage)? {
            Kind::Start(()) => ManageKind::Start,
            Kind::Stop(()) => ManageKind::Stop,
            Kind::ForceStart(on) => ManageKind::ForceStart(on),
            Kind::Recheck(()) => ManageKind::Recheck,
            Kind::Reannounce(()) => ManageKind::Reannounce,
            Kind::Delete(delete) => ManageKind::Delete {
                delete_files: delete.delete_files,
            },
            Kind::Rename(name) => ManageKind::Rename(name),
            Kind::SetLocation(path) => ManageKind::SetLocation(path),
            Kind::SetCategory(category) => ManageKind::SetCategory(category),
            Kind::AddTags(list) => ManageKind::AddTags(list.tags),
            Kind::RemoveTags(list) => ManageKind::RemoveTags(list.tags),
            Kind::SetLimits(limits) => ManageKind::SetLimits {
                download_limit: limits.download_limit,
                upload_limit: limits.upload_limit,
            },
            Kind::SetFilePriority(files) => ManageKind::SetFilePriority {
                indexes: files.indexes,
                priority: files.priority.try_into()?,
            },
            Kind::MoveInQueue(direction) => ManageKind::MoveInQueue(direction.try_into()?),
            Kind::SetAltSpeed(on) => ManageKind::SetAltSpeed(on),
            Kind::CreateCategory(category) => ManageKind::CreateCategory(category.into()),
            Kind::RemoveCategory(name) => ManageKind::RemoveCategory(name),
        };
        Ok(Self {
            hashes: info_hashes(&action.info_hashes)?,
            kind,
        })
    }
}

mirror_enum!(CopyFailure, CopyFailure {
    NoStorage => NoStorage,
    FileMissing => FileMissing,
    FileChanged => FileChanged,
    Upload => Upload,
});

mirror!(
    CopyFile,
    CopyFile {
        index,
        bucket_path,
        size
    }
);

fn copy_id(id: &str) -> Result<Uuid, InvalidMessage> {
    Uuid::parse_str(id).map_err(|_| InvalidMessage)
}

impl From<CopyOrder> for pb::CopyCommand {
    fn from(order: CopyOrder) -> Self {
        Self {
            copy_id: order.copy_id.to_string(),
            info_hash: order.info_hash.0,
            files: order.files.into_iter().map(Into::into).collect(),
        }
    }
}

impl TryFrom<pb::CopyCommand> for CopyOrder {
    type Error = InvalidMessage;

    fn try_from(command: pb::CopyCommand) -> Result<Self, InvalidMessage> {
        Ok(Self {
            copy_id: copy_id(&command.copy_id)?,
            info_hash: info_hash(&command.info_hash)?,
            files: command.files.into_iter().map(Into::into).collect(),
        })
    }
}

impl From<IssuedCommand> for pb::Command {
    fn from(issued: IssuedCommand) -> Self {
        use pb::command::Kind;
        let kind = match issued.command {
            Command::Add { source, options } => Kind::Add(pb::AddCommand {
                source: Some(source.into()),
                options: Some(options.into()),
            }),
            Command::Manage(action) => Kind::Manage(action.into()),
            Command::GetDetail(hash) => Kind::GetDetail(hash.0),
            Command::GetPeers(hash) => Kind::GetPeers(hash.0),
            Command::GetPreferences => Kind::GetPreferences(()),
            Command::SetPreferences(preferences) => Kind::SetPreferences(preferences.into()),
            Command::Copy(order) => Kind::Copy(order.into()),
        };
        Self {
            id: issued.id,
            kind: Some(kind),
        }
    }
}

impl TryFrom<pb::Command> for IssuedCommand {
    type Error = InvalidMessage;

    fn try_from(command: pb::Command) -> Result<Self, InvalidMessage> {
        use pb::command::Kind;
        let kind = match command.kind.ok_or(InvalidMessage)? {
            Kind::Add(add) => Command::Add {
                source: add.source.ok_or(InvalidMessage)?.try_into()?,
                options: add.options.unwrap_or_default().into(),
            },
            Kind::Manage(action) => Command::Manage(action.try_into()?),
            Kind::GetDetail(hash) => Command::GetDetail(info_hash(&hash)?),
            Kind::GetPeers(hash) => Command::GetPeers(info_hash(&hash)?),
            Kind::GetPreferences(()) => Command::GetPreferences,
            Kind::SetPreferences(preferences) => Command::SetPreferences(preferences.try_into()?),
            Kind::Copy(order) => Command::Copy(order.try_into()?),
        };
        Ok(Self {
            id: command.id,
            command: kind,
        })
    }
}

impl From<IssuedCommand> for pb::ServerMessage {
    fn from(issued: IssuedCommand) -> Self {
        Self {
            body: Some(pb::server_message::Body::Command(issued.into())),
        }
    }
}

impl TryFrom<pb::ServerMessage> for IssuedCommand {
    type Error = InvalidMessage;

    fn try_from(message: pb::ServerMessage) -> Result<Self, InvalidMessage> {
        match message.body.ok_or(InvalidMessage)? {
            pb::server_message::Body::Command(command) => command.try_into(),
        }
    }
}

impl From<CommandOutcome> for pb::command_result::Outcome {
    fn from(outcome: CommandOutcome) -> Self {
        match outcome {
            CommandOutcome::Done => Self::Done(()),
            CommandOutcome::Detail(detail) => Self::Detail(detail.into()),
            CommandOutcome::Peers(peers) => Self::Peers(pb::PeerList {
                peers: peers.into_iter().map(Into::into).collect(),
            }),
            CommandOutcome::Preferences(preferences) => Self::Preferences(preferences.into()),
            CommandOutcome::Error(message) => Self::Error(message),
        }
    }
}

impl TryFrom<pb::command_result::Outcome> for CommandOutcome {
    type Error = InvalidMessage;

    fn try_from(outcome: pb::command_result::Outcome) -> Result<Self, InvalidMessage> {
        use pb::command_result::Outcome;
        Ok(match outcome {
            Outcome::Done(()) => Self::Done,
            Outcome::Detail(detail) => Self::Detail(detail.try_into()?),
            Outcome::Peers(list) => Self::Peers(list.peers.into_iter().map(Into::into).collect()),
            Outcome::Preferences(preferences) => Self::Preferences(preferences.try_into()?),
            Outcome::Error(message) => Self::Error(message),
        })
    }
}

impl From<StateUpdate> for pb::StateUpdate {
    fn from(update: StateUpdate) -> Self {
        Self {
            qbittorrent_reachable: update.qbittorrent_reachable,
            qbittorrent_version: update.qbittorrent_version,
            full: update.full,
            torrents: update.torrents.into_iter().map(Into::into).collect(),
            removed: strings(update.removed),
            transfer: update.transfer.map(Into::into),
            categories: update.categories.map(|categories| pb::QbCategoryList {
                categories: categories.into_iter().map(Into::into).collect(),
            }),
            tags: update.tags.map(|tags| pb::TagList { tags }),
        }
    }
}

impl TryFrom<pb::StateUpdate> for StateUpdate {
    type Error = InvalidMessage;

    fn try_from(update: pb::StateUpdate) -> Result<Self, InvalidMessage> {
        Ok(Self {
            qbittorrent_reachable: update.qbittorrent_reachable,
            qbittorrent_version: update.qbittorrent_version,
            full: update.full,
            torrents: update
                .torrents
                .into_iter()
                .map(TryInto::try_into)
                .collect::<Result<_, _>>()?,
            removed: info_hashes(&update.removed)?,
            transfer: update.transfer.map(Into::into),
            categories: update
                .categories
                .map(|list| list.categories.into_iter().map(Into::into).collect()),
            tags: update.tags.map(|list| list.tags),
        })
    }
}

impl From<AgentMessage> for pb::AgentMessage {
    fn from(message: AgentMessage) -> Self {
        use pb::agent_message::Body;
        let body = match message {
            AgentMessage::Hello(hello) => Body::Hello(hello.into()),
            AgentMessage::State(update) => Body::State(update.into()),
            AgentMessage::Result { id, outcome } => Body::Result(pb::CommandResult {
                id,
                outcome: Some(outcome.into()),
            }),
            AgentMessage::CopyProgress {
                copy_id,
                bytes_done,
            } => Body::CopyProgress(pb::CopyProgress {
                copy_id: copy_id.to_string(),
                bytes_done,
            }),
            AgentMessage::CopyResult { copy_id, outcome } => Body::CopyResult(pb::CopyResult {
                copy_id: copy_id.to_string(),
                outcome: Some(match outcome {
                    Ok(()) => pb::copy_result::Outcome::Done(()),
                    Err(failure) => pb::copy_result::Outcome::Failed(failure.into()),
                }),
            }),
        };
        Self { body: Some(body) }
    }
}

impl TryFrom<pb::AgentMessage> for AgentMessage {
    type Error = InvalidMessage;

    fn try_from(message: pb::AgentMessage) -> Result<Self, InvalidMessage> {
        use pb::agent_message::Body;
        Ok(match message.body.ok_or(InvalidMessage)? {
            Body::Hello(hello) => Self::Hello(hello.into()),
            Body::State(update) => Self::State(update.try_into()?),
            Body::Result(result) => Self::Result {
                id: result.id,
                outcome: result.outcome.ok_or(InvalidMessage)?.try_into()?,
            },
            Body::CopyProgress(progress) => Self::CopyProgress {
                copy_id: copy_id(&progress.copy_id)?,
                bytes_done: progress.bytes_done,
            },
            Body::CopyResult(result) => Self::CopyResult {
                copy_id: copy_id(&result.copy_id)?,
                outcome: match result.outcome.ok_or(InvalidMessage)? {
                    pb::copy_result::Outcome::Done(()) => Ok(()),
                    pb::copy_result::Outcome::Failed(failure) => Err(failure.try_into()?),
                },
            },
        })
    }
}
