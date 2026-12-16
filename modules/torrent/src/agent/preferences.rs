//! qBittorrent's `app/preferences`, as the [`QbPreferences`] the torrent
//! manager shows and changes.
//!
//! Only the keys named here are ever read or written: the Web UI and its
//! credentials, external programs and every other preference of qBittorrent
//! stay out of reach. Reading is as lenient as [`super::sync`]: a key that is
//! missing or holds a value of another type is `None`, and so is a value
//! with no counterpart in the model. Writing sends only the preferences that
//! are set; qBittorrent leaves the others as they are.

use crate::model::{ContentLayout, Encryption, PeerProtocol, QbPreferences, ShareLimitAction};
use serde_json::{Map, Value};

/// The name qBittorrent 5 gives "add torrents stopped".
const ADD_STOPPED: &str = "add_stopped_enabled";
/// The name qBittorrent 4 gives it.
const START_PAUSED: &str = "start_paused_enabled";

/// A preference's value as qBittorrent writes it in JSON.
trait Preference: Sized {
    /// `None` for a value of another type, or one without a counterpart.
    fn read(value: &Value) -> Option<Self>;
    fn write(self) -> Value;
}

impl Preference for bool {
    fn read(value: &Value) -> Option<Self> {
        value.as_bool()
    }

    fn write(self) -> Value {
        Value::Bool(self)
    }
}

impl Preference for String {
    fn read(value: &Value) -> Option<Self> {
        value.as_str().map(str::to_owned)
    }

    fn write(self) -> Value {
        Value::String(self)
    }
}

impl Preference for i32 {
    fn read(value: &Value) -> Option<Self> {
        value.as_i64().and_then(|value| Self::try_from(value).ok())
    }

    fn write(self) -> Value {
        self.into()
    }
}

impl Preference for i64 {
    fn read(value: &Value) -> Option<Self> {
        value.as_i64()
    }

    fn write(self) -> Value {
        self.into()
    }
}

impl Preference for f64 {
    fn read(value: &Value) -> Option<Self> {
        value.as_f64()
    }

    /// A value that is not finite is `null`: the server never sends one.
    fn write(self) -> Value {
        self.into()
    }
}

impl Preference for ContentLayout {
    fn read(value: &Value) -> Option<Self> {
        match value.as_str()? {
            "Original" => Some(Self::Original),
            "Subfolder" => Some(Self::Subfolder),
            "NoSubfolder" => Some(Self::NoSubfolder),
            _ => None,
        }
    }

    fn write(self) -> Value {
        let name = match self {
            Self::Original => "Original",
            Self::Subfolder => "Subfolder",
            Self::NoSubfolder => "NoSubfolder",
        };
        name.into()
    }
}

/// An enum qBittorrent writes as a number, both ways.
macro_rules! numbered {
    ($domain:ident { $($variant:ident = $number:literal),+ $(,)? }) => {
        impl Preference for $domain {
            fn read(value: &Value) -> Option<Self> {
                match value.as_i64()? {
                    $($number => Some(Self::$variant),)+
                    _ => None,
                }
            }

            fn write(self) -> Value {
                let number: i64 = match self {
                    $(Self::$variant => $number,)+
                };
                number.into()
            }
        }
    };
}

numbered!(PeerProtocol {
    TcpAndUtp = 0,
    Tcp = 1,
    Utp = 2,
});
numbered!(Encryption {
    Prefer = 0,
    Require = 1,
    Disable = 2,
});
numbered!(ShareLimitAction {
    Stop = 0,
    Remove = 1,
    SuperSeeding = 2,
    RemoveWithFiles = 3,
});

/// Each field of [`QbPreferences`] stored under one key of qBittorrent's,
/// read and written alike. `add_stopped` has two keys: see [`from_json`] and
/// [`to_json`].
macro_rules! keys {
    ($($field:ident => $key:literal),+ $(,)?) => {
        fn read(json: &Map<String, Value>) -> QbPreferences {
            QbPreferences {
                $($field: json.get($key).and_then(Preference::read),)+
                ..QbPreferences::default()
            }
        }

        fn write(preferences: QbPreferences, json: &mut Map<String, Value>) {
            $(
                if let Some(value) = preferences.$field {
                    json.insert($key.to_owned(), value.write());
                }
            )+
        }
    };
}

keys! {
    save_path => "save_path",
    temp_path_enabled => "temp_path_enabled",
    temp_path => "temp_path",
    add_to_top_of_queue => "add_to_top_of_queue",
    preallocate_all => "preallocate_all",
    incomplete_files_ext => "incomplete_files_ext",
    auto_tmm_enabled => "auto_tmm_enabled",
    content_layout => "torrent_content_layout",
    listen_port => "listen_port",
    upnp => "upnp",
    peer_protocol => "bittorrent_protocol",
    max_connections => "max_connec",
    max_connections_per_torrent => "max_connec_per_torrent",
    max_uploads => "max_uploads",
    max_uploads_per_torrent => "max_uploads_per_torrent",
    download_limit => "dl_limit",
    upload_limit => "up_limit",
    alt_download_limit => "alt_dl_limit",
    alt_upload_limit => "alt_up_limit",
    limit_utp_rate => "limit_utp_rate",
    limit_tcp_overhead => "limit_tcp_overhead",
    limit_lan_peers => "limit_lan_peers",
    dht => "dht",
    pex => "pex",
    lsd => "lsd",
    encryption => "encryption",
    anonymous_mode => "anonymous_mode",
    queueing_enabled => "queueing_enabled",
    max_active_downloads => "max_active_downloads",
    max_active_uploads => "max_active_uploads",
    max_active_torrents => "max_active_torrents",
    dont_count_slow_torrents => "dont_count_slow_torrents",
    max_ratio_enabled => "max_ratio_enabled",
    max_ratio => "max_ratio",
    max_seeding_time_enabled => "max_seeding_time_enabled",
    max_seeding_time_minutes => "max_seeding_time",
    share_limit_action => "max_ratio_act",
    add_trackers_enabled => "add_trackers_enabled",
    add_trackers => "add_trackers",
}

/// The preferences in an answer of `app/preferences`. "Add stopped" is read
/// from qBittorrent 5's key, else from qBittorrent 4's; a disabled share
/// limit, which qBittorrent reports as -1, is `None`.
pub fn from_json(json: &Map<String, Value>) -> QbPreferences {
    let mut preferences = read(json);
    preferences.add_stopped = [ADD_STOPPED, START_PAUSED]
        .into_iter()
        .find_map(|key| json.get(key).and_then(bool::read));
    preferences.max_ratio = preferences.max_ratio.filter(|ratio| *ratio >= 0.0);
    preferences.max_seeding_time_minutes = preferences
        .max_seeding_time_minutes
        .filter(|minutes| *minutes >= 0);
    preferences
}

/// The object `app/setPreferences` takes as `json`: the preferences that are
/// set, and nothing else. "Add stopped" goes under the keys of qBittorrent 5
/// and 4 both; each ignores the one it does not know.
pub fn to_json(mut preferences: QbPreferences) -> Map<String, Value> {
    let mut json = Map::new();
    if let Some(add_stopped) = preferences.add_stopped.take() {
        json.insert(ADD_STOPPED.to_owned(), Value::Bool(add_stopped));
        json.insert(START_PAUSED.to_owned(), Value::Bool(add_stopped));
    }
    write(preferences, &mut json);
    json
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn object(value: Value) -> Map<String, Value> {
        match value {
            Value::Object(object) => object,
            other => unreachable!("not an object: {other}"),
        }
    }

    /// An answer of qBittorrent, as it writes it.
    fn answer(json: &str) -> Map<String, Value> {
        serde_json::from_str(json).unwrap()
    }

    fn every() -> QbPreferences {
        QbPreferences {
            save_path: Some("/downloads".to_owned()),
            temp_path_enabled: Some(true),
            temp_path: Some("/incomplete".to_owned()),
            add_stopped: Some(true),
            add_to_top_of_queue: Some(false),
            preallocate_all: Some(true),
            incomplete_files_ext: Some(false),
            auto_tmm_enabled: Some(true),
            content_layout: Some(ContentLayout::NoSubfolder),
            listen_port: Some(6881),
            upnp: Some(false),
            peer_protocol: Some(PeerProtocol::Utp),
            max_connections: Some(500),
            max_connections_per_torrent: Some(-1),
            max_uploads: Some(20),
            max_uploads_per_torrent: Some(4),
            download_limit: Some(1_048_576),
            upload_limit: Some(0),
            alt_download_limit: Some(10_240),
            alt_upload_limit: Some(2048),
            limit_utp_rate: Some(true),
            limit_tcp_overhead: Some(false),
            limit_lan_peers: Some(true),
            dht: Some(true),
            pex: Some(false),
            lsd: Some(true),
            encryption: Some(Encryption::Require),
            anonymous_mode: Some(false),
            queueing_enabled: Some(true),
            max_active_downloads: Some(3),
            max_active_uploads: Some(5),
            max_active_torrents: Some(8),
            dont_count_slow_torrents: Some(true),
            max_ratio_enabled: Some(true),
            max_ratio: Some(1.5),
            max_seeding_time_enabled: Some(true),
            max_seeding_time_minutes: Some(1440),
            share_limit_action: Some(ShareLimitAction::RemoveWithFiles),
            add_trackers_enabled: Some(true),
            add_trackers: Some("udp://a.example:1337\nudp://b.example:1337".to_owned()),
        }
    }

    #[test]
    fn an_answer_is_read_under_qbittorrents_names() {
        // Too long for `json!`.
        let answer = answer(
            r#"{
                "save_path": "/downloads",
                "temp_path_enabled": true,
                "temp_path": "/incomplete",
                "add_stopped_enabled": true,
                "add_to_top_of_queue": false,
                "preallocate_all": true,
                "incomplete_files_ext": false,
                "auto_tmm_enabled": true,
                "torrent_content_layout": "NoSubfolder",
                "listen_port": 6881,
                "upnp": false,
                "bittorrent_protocol": 2,
                "max_connec": 500,
                "max_connec_per_torrent": -1,
                "max_uploads": 20,
                "max_uploads_per_torrent": 4,
                "dl_limit": 1048576,
                "up_limit": 0,
                "alt_dl_limit": 10240,
                "alt_up_limit": 2048,
                "limit_utp_rate": true,
                "limit_tcp_overhead": false,
                "limit_lan_peers": true,
                "dht": true,
                "pex": false,
                "lsd": true,
                "encryption": 1,
                "anonymous_mode": false,
                "queueing_enabled": true,
                "max_active_downloads": 3,
                "max_active_uploads": 5,
                "max_active_torrents": 8,
                "dont_count_slow_torrents": true,
                "max_ratio_enabled": true,
                "max_ratio": 1.5,
                "max_seeding_time_enabled": true,
                "max_seeding_time": 1440,
                "max_ratio_act": 3,
                "add_trackers_enabled": true,
                "add_trackers": "udp://a.example:1337\nudp://b.example:1337",
                "web_ui_password": "secret",
                "autorun_program": "rm -rf /"
            }"#,
        );
        assert_eq!(from_json(&answer), every());
    }

    #[test]
    fn what_is_written_reads_back_the_same() {
        assert_eq!(from_json(&to_json(every())), every());
    }

    #[test]
    fn add_stopped_falls_back_to_qbittorrent_4s_name() {
        let answer = object(json!({ "start_paused_enabled": true }));
        assert_eq!(from_json(&answer).add_stopped, Some(true));
        let answer = object(json!({ "add_stopped_enabled": false, "start_paused_enabled": true }));
        assert_eq!(from_json(&answer).add_stopped, Some(false));
    }

    #[test]
    fn a_value_of_another_type_or_without_counterpart_is_none() {
        let answer = object(json!({
            "listen_port": "6881",
            "dht": 1,
            "save_path": null,
            "dl_limit": 1.5,
            "max_connec": 4_294_967_296_i64,
            "bittorrent_protocol": 7,
            "torrent_content_layout": "Flat",
            "max_ratio": -1,
            "max_seeding_time": -1,
            "pex": true,
        }));
        let expected = QbPreferences {
            pex: Some(true),
            ..QbPreferences::default()
        };
        assert_eq!(from_json(&answer), expected);
    }

    #[test]
    fn only_the_preferences_set_are_written_and_add_stopped_under_both_names() {
        let change = QbPreferences {
            add_stopped: Some(true),
            listen_port: Some(51413),
            content_layout: Some(ContentLayout::Subfolder),
            share_limit_action: Some(ShareLimitAction::SuperSeeding),
            ..QbPreferences::default()
        };
        assert_eq!(
            Value::Object(to_json(change)),
            json!({
                "add_stopped_enabled": true,
                "start_paused_enabled": true,
                "listen_port": 51413,
                "torrent_content_layout": "Subfolder",
                "max_ratio_act": 2,
            })
        );
        assert!(to_json(QbPreferences::default()).is_empty());
    }
}
