//! qBittorrent's `sync/maindata` answers, folded into complete records.
//!
//! After the first answer qBittorrent sends only the fields that changed.
//! [`SyncState`] keeps what was said so far; [`merge`] applies one answer to
//! it and says what the server has to hear. No I/O.

use super::sync::{SyncData, SyncServerState, SyncTorrent};
use crate::model::{InfoHash, LiveTorrent, QbCategory, StateUpdate, TorrentState, TransferInfo};
use std::collections::{BTreeMap, BTreeSet, HashMap};

/// Everything qBittorrent has said since the last full answer.
#[derive(Debug, Default)]
pub struct SyncState {
    /// The `rid` of the last answer; 0 asks for a full one.
    rid: i64,
    torrents: HashMap<String, SyncTorrent>,
    categories: BTreeMap<String, QbCategory>,
    tags: BTreeSet<String>,
    server: SyncServerState,
}

impl SyncState {
    /// What to ask qBittorrent next.
    pub fn rid(&self) -> i64 {
        self.rid
    }
}

/// Copy the fields `$delta` carries over those of `$stored`. The pattern
/// names every field of `$record`, so a field added to it does not compile
/// until it is listed here.
macro_rules! overlay {
    ($record:ident, $stored:expr, $delta:expr; $($field:ident),+ $(,)?) => {{
        let $record { $($field),+ } = $delta;
        $(
            if $field.is_some() {
                $stored.$field = $field;
            }
        )+
    }};
}

fn overlay_torrent(stored: &mut SyncTorrent, delta: SyncTorrent) {
    overlay!(
        SyncTorrent, stored, delta;
        name, state, progress, size, total_size, downloaded, uploaded, amount_left, dlspeed,
        upspeed, eta, ratio, num_seeds, num_complete, num_leechs, num_incomplete, category, tags,
        save_path, content_path, tracker, added_on, completion_on, last_activity, dl_limit,
        up_limit, priority, force_start, seq_dl, private, availability,
    );
}

fn overlay_server(stored: &mut SyncServerState, delta: SyncServerState) {
    overlay!(
        SyncServerState, stored, delta;
        dl_info_speed, up_info_speed, dl_info_data, up_info_data, dl_rate_limit, up_rate_limit,
        use_alt_speed_limits, free_space_on_disk, connection_status, dht_nodes,
    );
}

/// Apply one answer of qBittorrent to `state`, and return what changed.
pub fn merge(state: &mut SyncState, data: SyncData) -> StateUpdate {
    let full = data.full_update;
    if full {
        state.torrents.clear();
        state.categories.clear();
        state.tags.clear();
        state.server = SyncServerState::default();
    }

    let mut changed = Vec::new();
    for (hash, delta) in data.torrents {
        changed.push(hash.clone());
        match state.torrents.get_mut(&hash) {
            Some(stored) => overlay_torrent(stored, delta),
            None => {
                state.torrents.insert(hash, delta);
            }
        }
    }

    let mut removed = Vec::new();
    for hash in data.torrents_removed {
        state.torrents.remove(&hash);
        removed.extend(InfoHash::parse(&hash));
    }

    // A torrent changed and removed in one answer is only removed.
    let torrents = changed
        .iter()
        .filter_map(|hash| Some(live(InfoHash::parse(hash)?, state.torrents.get(hash)?)))
        .collect();

    let mut categories_changed = full;
    for (name, delta) in data.categories {
        let stored = state.categories.get(&name);
        // A change to something else of the category does not carry the path.
        let save_path = delta
            .save_path
            .or_else(|| stored.map(|category| category.save_path.clone()))
            .unwrap_or_default();
        if stored.map(|category| &category.save_path) != Some(&save_path) {
            let category = QbCategory {
                name: name.clone(),
                save_path,
            };
            state.categories.insert(name, category);
            categories_changed = true;
        }
    }
    for name in data.categories_removed {
        categories_changed |= state.categories.remove(&name).is_some();
    }

    let mut tags_changed = full;
    for tag in data.tags {
        tags_changed |= state.tags.insert(tag);
    }
    for tag in data.tags_removed {
        tags_changed |= state.tags.remove(&tag);
    }

    let transfer = data.server_state.map(|server| {
        overlay_server(&mut state.server, server);
        transfer(&state.server)
    });

    state.rid = data.rid;

    StateUpdate {
        qbittorrent_reachable: true,
        // The caller asks qBittorrent for it: `sync/maindata` does not say.
        qbittorrent_version: String::new(),
        full,
        torrents,
        removed,
        transfer,
        categories: categories_changed.then(|| state.categories.values().cloned().collect()),
        tags: tags_changed.then(|| state.tags.iter().cloned().collect()),
    }
}

/// The complete record of a torrent. What qBittorrent never said is 0 or
/// empty.
fn live(info_hash: InfoHash, torrent: &SyncTorrent) -> LiveTorrent {
    let text = |field: &Option<String>| field.clone().unwrap_or_default();
    LiveTorrent {
        info_hash,
        name: text(&torrent.name),
        state: torrent.state.as_deref().map(state).unwrap_or_default(),
        progress: torrent.progress.unwrap_or_default(),
        size: torrent.size.unwrap_or_default(),
        total_size: torrent.total_size.unwrap_or_default(),
        downloaded: torrent.downloaded.unwrap_or_default(),
        uploaded: torrent.uploaded.unwrap_or_default(),
        amount_left: torrent.amount_left.unwrap_or_default(),
        download_speed: torrent.dlspeed.unwrap_or_default(),
        upload_speed: torrent.upspeed.unwrap_or_default(),
        eta_seconds: torrent.eta.unwrap_or_default(),
        ratio: torrent.ratio.unwrap_or_default(),
        seeds_connected: count(torrent.num_seeds),
        seeds_total: count(torrent.num_complete),
        leechers_connected: count(torrent.num_leechs),
        leechers_total: count(torrent.num_incomplete),
        category: text(&torrent.category),
        tags: torrent
            .tags
            .as_deref()
            .unwrap_or_default()
            .split(',')
            .map(str::trim)
            .filter(|tag| !tag.is_empty())
            .map(str::to_owned)
            .collect(),
        save_path: text(&torrent.save_path),
        content_path: text(&torrent.content_path),
        tracker: text(&torrent.tracker),
        added_at: torrent.added_on.unwrap_or_default(),
        completed_at: torrent.completion_on.unwrap_or_default(),
        last_activity_at: torrent.last_activity.unwrap_or_default(),
        download_limit: torrent.dl_limit.unwrap_or_default(),
        upload_limit: torrent.up_limit.unwrap_or_default(),
        priority: count(torrent.priority),
        force_start: torrent.force_start.unwrap_or_default(),
        sequential_download: torrent.seq_dl.unwrap_or_default(),
        private: torrent.private.unwrap_or_default(),
        availability: torrent.availability.unwrap_or_default(),
    }
}

/// qBittorrent's 64-bit count as the 32 bits the model gives it.
fn count(value: Option<i64>) -> i32 {
    let value = value.unwrap_or_default();
    i32::try_from(value).unwrap_or(if value < 0 { i32::MIN } else { i32::MAX })
}

/// qBittorrent's name of a state. A stopped torrent is `paused…` to
/// qBittorrent 4 and `stopped…` to 5; a name not listed is `Unknown`.
fn state(name: &str) -> TorrentState {
    match name {
        "error" => TorrentState::Error,
        "missingFiles" => TorrentState::MissingFiles,
        "uploading" => TorrentState::Uploading,
        "pausedUP" | "stoppedUP" => TorrentState::StoppedUp,
        "queuedUP" => TorrentState::QueuedUp,
        "stalledUP" => TorrentState::StalledUp,
        "checkingUP" => TorrentState::CheckingUp,
        "forcedUP" => TorrentState::ForcedUp,
        "allocating" => TorrentState::Allocating,
        "downloading" => TorrentState::Downloading,
        // Forced or not, it is fetching metadata; `force_start` says which.
        "metaDL" | "forcedMetaDL" => TorrentState::MetaDl,
        "pausedDL" | "stoppedDL" => TorrentState::StoppedDl,
        "queuedDL" => TorrentState::QueuedDl,
        "stalledDL" => TorrentState::StalledDl,
        "checkingDL" => TorrentState::CheckingDl,
        "forcedDL" => TorrentState::ForcedDl,
        "checkingResumeData" => TorrentState::CheckingResumeData,
        "moving" => TorrentState::Moving,
        _ => TorrentState::Unknown,
    }
}

/// The totals, from every `server_state` field seen so far.
fn transfer(server: &SyncServerState) -> TransferInfo {
    TransferInfo {
        download_speed: server.dl_info_speed.unwrap_or_default(),
        upload_speed: server.up_info_speed.unwrap_or_default(),
        downloaded_session: server.dl_info_data.unwrap_or_default(),
        uploaded_session: server.up_info_data.unwrap_or_default(),
        download_limit: server.dl_rate_limit.unwrap_or_default(),
        upload_limit: server.up_rate_limit.unwrap_or_default(),
        alt_speed_enabled: server.use_alt_speed_limits.unwrap_or_default(),
        free_space: server.free_space_on_disk.unwrap_or_default(),
        connection_status: server.connection_status.clone().unwrap_or_default(),
        dht_nodes: server.dht_nodes.unwrap_or_default(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn hash(digit: char) -> String {
        digit.to_string().repeat(40)
    }

    fn info_hash(digit: char) -> InfoHash {
        InfoHash::parse(&hash(digit)).unwrap()
    }

    fn apply(state: &mut SyncState, data: serde_json::Value) -> StateUpdate {
        merge(state, serde_json::from_value(data).unwrap())
    }

    fn hashes(update: &StateUpdate) -> Vec<InfoHash> {
        let mut hashes: Vec<_> = update
            .torrents
            .iter()
            .map(|torrent| torrent.info_hash.clone())
            .collect();
        hashes.sort();
        hashes
    }

    /// A full answer holding the torrents `a` and `b`.
    fn two_torrents(state: &mut SyncState) -> StateUpdate {
        apply(
            state,
            json!({
                "rid": 1,
                "full_update": true,
                "torrents": {
                    hash('a'): { "name": "alpha", "size": 10, "state": "pausedDL" },
                    hash('b'): { "name": "beta", "size": 20, "state": "uploading" },
                },
            }),
        )
    }

    #[test]
    fn a_partial_update_keeps_what_it_does_not_carry() {
        let mut state = SyncState::default();
        let first = apply(
            &mut state,
            json!({
                "rid": 1,
                "full_update": true,
                "torrents": { hash('a'): {
                    "name": "alpha",
                    "size": 10,
                    "progress": 0.5,
                    "state": "downloading",
                    "tags": "x, y",
                    "num_seeds": 3,
                } },
            }),
        );
        assert!(first.full && first.qbittorrent_reachable);
        assert_eq!(first.torrents.len(), 1);

        let second = apply(
            &mut state,
            json!({
                "rid": 2,
                "torrents": { hash('a'): { "dlspeed": 100, "state": "stoppedDL" } },
            }),
        );
        assert!(!second.full);
        assert_eq!(state.rid(), 2);
        let [torrent] = second.torrents.as_slice() else {
            panic!("one torrent changed: {:?}", second.torrents);
        };
        assert_eq!(torrent.info_hash, info_hash('a'));
        assert_eq!(torrent.name, "alpha");
        assert_eq!(torrent.size, 10);
        assert_eq!(torrent.progress, 0.5);
        assert_eq!(torrent.seeds_connected, 3);
        assert_eq!(torrent.tags, ["x", "y"]);
        assert_eq!(torrent.download_speed, 100);
        assert_eq!(torrent.state, TorrentState::StoppedDl);
        // Never reported.
        assert_eq!(torrent.category, "");
        assert_eq!(torrent.uploaded, 0);
    }

    #[test]
    fn an_update_lists_only_the_torrents_it_carries() {
        let mut state = SyncState::default();
        two_torrents(&mut state);

        let update = apply(
            &mut state,
            json!({ "rid": 2, "torrents": { hash('b'): { "upspeed": 5 } } }),
        );
        assert_eq!(hashes(&update), [info_hash('b')]);
        assert!(update.removed.is_empty());
    }

    #[test]
    fn a_full_update_drops_the_torrents_it_does_not_list() {
        let mut state = SyncState::default();
        let first = two_torrents(&mut state);
        assert_eq!(hashes(&first), [info_hash('a'), info_hash('b')]);
        // qBittorrent 4's name for a stopped torrent.
        let alpha = first.torrents.iter().find(|t| t.name == "alpha").unwrap();
        assert_eq!(alpha.state, TorrentState::StoppedDl);

        let second = apply(
            &mut state,
            json!({
                "rid": 2,
                "full_update": true,
                "torrents": { hash('b'): { "name": "beta", "size": 20 } },
            }),
        );
        assert!(second.full);
        assert_eq!(hashes(&second), [info_hash('b')]);
        // Dropped, not removed: the server keeps what it knows about `a`.
        assert!(second.removed.is_empty());

        // `a` is new again, so what it was is not carried over.
        let third = apply(
            &mut state,
            json!({ "rid": 3, "torrents": { hash('a'): { "dlspeed": 1 } } }),
        );
        assert_eq!(third.torrents[0].name, "");
    }

    #[test]
    fn a_removal_is_listed_and_forgotten() {
        let mut state = SyncState::default();
        two_torrents(&mut state);

        let update = apply(
            &mut state,
            json!({
                "rid": 2,
                "torrents": { hash('a'): { "dlspeed": 1 } },
                "torrents_removed": [hash('a')],
            }),
        );
        assert_eq!(update.removed, [info_hash('a')]);
        assert!(update.torrents.is_empty());

        let update = apply(
            &mut state,
            json!({ "rid": 3, "torrents": { hash('a'): { "name": "again" } } }),
        );
        assert_eq!(update.torrents[0].name, "again");
        assert_eq!(update.torrents[0].size, 0);
    }

    #[test]
    fn categories_and_tags_are_sent_whole_and_only_when_changed() {
        let category = |name: &str, save_path: &str| QbCategory {
            name: name.to_owned(),
            save_path: save_path.to_owned(),
        };
        let mut state = SyncState::default();

        let update = apply(
            &mut state,
            json!({
                "rid": 1,
                "full_update": true,
                "categories": { "tv": { "name": "tv", "savePath": "/tv" } },
                "tags": ["b"],
            }),
        );
        assert_eq!(update.categories, Some(vec![category("tv", "/tv")]));
        assert_eq!(update.tags, Some(vec!["b".to_owned()]));

        let update = apply(&mut state, json!({ "rid": 2 }));
        assert_eq!(update.categories, None);
        assert_eq!(update.tags, None);

        let update = apply(&mut state, json!({ "rid": 3, "tags": ["a"] }));
        assert_eq!(update.categories, None);
        assert_eq!(update.tags, Some(vec!["a".to_owned(), "b".to_owned()]));

        // Said again, unchanged.
        let update = apply(
            &mut state,
            json!({
                "rid": 4,
                "categories": { "tv": { "name": "tv", "savePath": "/tv" } },
                "tags": ["a"],
                "tags_removed": ["never-there"],
            }),
        );
        assert_eq!(update.categories, None);
        assert_eq!(update.tags, None);

        let update = apply(
            &mut state,
            json!({
                "rid": 5,
                "categories": { "film": { "name": "film", "savePath": "" } },
                "tags_removed": ["b"],
            }),
        );
        assert_eq!(
            update.categories,
            Some(vec![category("film", ""), category("tv", "/tv")])
        );
        assert_eq!(update.tags, Some(vec!["a".to_owned()]));

        let update = apply(
            &mut state,
            json!({ "rid": 6, "categories_removed": ["tv", "film"] }),
        );
        assert_eq!(update.categories, Some(Vec::new()));
        assert_eq!(update.tags, None);

        // A full answer says both, even when it has none.
        let update = apply(&mut state, json!({ "rid": 7, "full_update": true }));
        assert_eq!(update.categories, Some(Vec::new()));
        assert_eq!(update.tags, Some(Vec::new()));
    }

    #[test]
    fn a_state_this_agent_does_not_know_does_not_fail_the_answer() {
        let mut state = SyncState::default();
        let update = apply(
            &mut state,
            json!({
                "rid": 1,
                "full_update": true,
                "torrents": {
                    hash('a'): { "name": "alpha", "state": "forcedMetaDL", "private": null },
                    hash('b'): { "name": "beta", "state": "someStateOfLater", "new_field": [1] },
                },
            }),
        );
        let state_of = |name: &str| {
            let torrent = update.torrents.iter().find(|t| t.name == name).unwrap();
            torrent.state
        };
        assert_eq!(state_of("alpha"), TorrentState::MetaDl);
        assert_eq!(state_of("beta"), TorrentState::Unknown);
    }

    #[test]
    fn a_category_change_without_its_name_is_applied() {
        let mut state = SyncState::default();
        apply(
            &mut state,
            json!({
                "rid": 1,
                "full_update": true,
                "categories": { "tv": { "name": "tv", "savePath": "/tv" } },
            }),
        );

        let update = apply(
            &mut state,
            json!({ "rid": 2, "categories": { "tv": { "savePath": "/shows" } } }),
        );
        let moved = QbCategory {
            name: "tv".to_owned(),
            save_path: "/shows".to_owned(),
        };
        assert_eq!(update.categories, Some(vec![moved]));

        // A change to a field the agent does not pass on keeps the path.
        let update = apply(
            &mut state,
            json!({ "rid": 3, "categories": { "tv": { "download_path": "/tmp" } } }),
        );
        assert_eq!(update.categories, None);
    }

    #[test]
    fn the_totals_are_rebuilt_from_every_key_seen() {
        let mut state = SyncState::default();
        let update = apply(
            &mut state,
            json!({
                "rid": 1,
                "full_update": true,
                "server_state": {
                    "dl_info_speed": 5,
                    "free_space_on_disk": 1000,
                    "connection_status": "connected",
                    "use_alt_speed_limits": true,
                },
            }),
        );
        let transfer = update.transfer.unwrap();
        assert_eq!(transfer.download_speed, 5);
        assert!(transfer.alt_speed_enabled);

        let update = apply(
            &mut state,
            json!({ "rid": 2, "server_state": { "dl_info_speed": 7 } }),
        );
        assert_eq!(
            update.transfer,
            Some(TransferInfo {
                download_speed: 7,
                free_space: 1000,
                connection_status: "connected".to_owned(),
                alt_speed_enabled: true,
                ..TransferInfo::default()
            })
        );

        let update = apply(&mut state, json!({ "rid": 3 }));
        assert_eq!(update.transfer, None);
    }
}
