//! qBittorrent's own preferences, asked of it and changed through the agent.
//! Only those of [`QbPreferences`] are reachable: never its Web UI,
//! authentication or external programs.

use crate::error::Error;
use crate::model::{Command, CommandOutcome, QbPreferences};
use crate::services::ManageGuard;
use crate::services::hub::{AgentHub, Dispatch, unexpected};
use kanau::processor::Processor;
use std::ops::RangeInclusive;

/// The longest path accepted, in bytes.
const MAX_PATH_BYTES: usize = 4096;
/// The longest list of trackers to add accepted, in bytes.
const MAX_TRACKERS_BYTES: usize = 65536;
const PORTS: RangeInclusive<i32> = 1..=65535;
/// Bytes per second, 0 unlimited. qBittorrent keeps a limit in an `int`.
const SPEEDS: RangeInclusive<i64> = 0..=i32::MAX as i64;
/// qBittorrent's own bounds.
const RATIOS: RangeInclusive<f64> = 0.0..=9998.0;
/// Up to a year.
const SEEDING_MINUTES: RangeInclusive<i32> = 0..=525_600;

/// Reads and changes qBittorrent's preferences through the agent.
#[derive(Clone)]
pub struct QbittorrentService {
    hub: AgentHub,
}

impl QbittorrentService {
    pub const fn new(hub: AgentHub) -> Self {
        Self { hub }
    }
}

/// qBittorrent's preferences, asked of it now.
pub struct GetPreferences {
    pub guard: ManageGuard,
}

impl Processor<GetPreferences> for QbittorrentService {
    type Output = QbPreferences;
    type Error = Error;

    #[tracing::instrument(name = "Service:GetPreferences", skip_all, err, fields(identity = %input.guard.subject().caller.subject()))]
    async fn process(&self, input: GetPreferences) -> Result<QbPreferences, Error> {
        let command = Command::GetPreferences;
        match self.hub.process(Dispatch { command }).await? {
            CommandOutcome::Preferences(preferences) => Ok(preferences),
            outcome => Err(unexpected(&outcome)),
        }
    }
}

/// A change of preferences, checked: every value set is within the range
/// [`QbPreferences`] documents. Only [`CheckedPreferences::parse`] makes
/// one.
#[derive(Debug, Clone, PartialEq)]
pub struct CheckedPreferences(QbPreferences);

impl CheckedPreferences {
    /// `InvalidInput` when a value set is out of range: an empty save path
    /// (once trimmed); a path longer than 4096 bytes, or trackers longer than
    /// 65536; a port outside 1 to 65535; a count below -1; a speed outside 0
    /// to `i32::MAX`; a ratio that is not 0 to 9998; a seeding time that is
    /// not 0 to 525600 minutes. Also when a share limit is turned on without
    /// its value: qBittorrent would read the missing value as 0.
    pub fn parse(preferences: QbPreferences) -> Result<Self, Error> {
        let path = |path: &Option<String>| path.as_ref().is_none_or(|p| p.len() <= MAX_PATH_BYTES);
        let count = |count: Option<i32>| count.is_none_or(|count| count >= -1);
        let speed = |speed: Option<i64>| speed.is_none_or(|speed| SPEEDS.contains(&speed));
        let p = &preferences;
        let valid = p.save_path.as_ref().is_none_or(|p| !p.trim().is_empty())
            && path(&p.save_path)
            && path(&p.temp_path)
            && (p.add_trackers.as_ref()).is_none_or(|list| list.len() <= MAX_TRACKERS_BYTES)
            && p.listen_port.is_none_or(|port| PORTS.contains(&port))
            && [
                p.max_connections,
                p.max_connections_per_torrent,
                p.max_uploads,
                p.max_uploads_per_torrent,
                p.max_active_downloads,
                p.max_active_uploads,
                p.max_active_torrents,
            ]
            .into_iter()
            .all(count)
            && [
                p.download_limit,
                p.upload_limit,
                p.alt_download_limit,
                p.alt_upload_limit,
            ]
            .into_iter()
            .all(speed)
            // `contains` is false for NaN; the bounds are finite.
            && p.max_ratio.is_none_or(|ratio| RATIOS.contains(&ratio))
            && (p.max_seeding_time_minutes).is_none_or(|minutes| SEEDING_MINUTES.contains(&minutes))
            && (p.max_ratio_enabled != Some(true) || p.max_ratio.is_some())
            && (p.max_seeding_time_enabled != Some(true) || p.max_seeding_time_minutes.is_some());
        if !valid {
            return Err(base::Error::InvalidInput.into());
        }
        Ok(Self(preferences))
    }
}

/// Change the preferences that are set; the rest stay as they are.
pub struct SetPreferences {
    pub guard: ManageGuard,
    pub preferences: CheckedPreferences,
}

impl Processor<SetPreferences> for QbittorrentService {
    type Output = ();
    type Error = Error;

    #[tracing::instrument(name = "Service:SetPreferences", skip_all, err, fields(identity = %input.guard.subject().caller.subject()))]
    async fn process(&self, input: SetPreferences) -> Result<(), Error> {
        let command = Command::SetPreferences(input.preferences.0);
        match self.hub.process(Dispatch { command }).await? {
            CommandOutcome::Done => Ok(()),
            outcome => Err(unexpected(&outcome)),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn valid(preferences: QbPreferences) -> bool {
        CheckedPreferences::parse(preferences).is_ok()
    }

    /// Each value of `values`, set by `set` on otherwise empty preferences,
    /// is accepted or refused as `accepted` says.
    fn check<T: Copy + std::fmt::Debug>(values: &[(T, bool)], set: impl Fn(&mut QbPreferences, T)) {
        for &(value, accepted) in values {
            let mut preferences = QbPreferences::default();
            set(&mut preferences, value);
            assert_eq!(valid(preferences), accepted, "{value:?}");
        }
    }

    #[test]
    fn nothing_set_is_valid() {
        assert!(valid(QbPreferences::default()));
    }

    #[test]
    fn the_save_path_is_not_empty_and_paths_are_bounded() {
        let save_path = |path: &str| QbPreferences {
            save_path: Some(path.to_owned()),
            ..QbPreferences::default()
        };
        assert!(valid(save_path("/downloads")));
        assert!(!valid(save_path("")));
        assert!(!valid(save_path(" \t")));
        assert!(valid(save_path(&"a".repeat(4096))));
        assert!(!valid(save_path(&"a".repeat(4097))));

        let temp_path = |path: String| QbPreferences {
            temp_path: Some(path),
            ..QbPreferences::default()
        };
        assert!(valid(temp_path(String::new())));
        assert!(valid(temp_path("a".repeat(4096))));
        assert!(!valid(temp_path("a".repeat(4097))));

        let trackers = |list: String| QbPreferences {
            add_trackers: Some(list),
            ..QbPreferences::default()
        };
        assert!(valid(trackers("a".repeat(65536))));
        assert!(!valid(trackers("a".repeat(65537))));
    }

    #[test]
    fn the_port_is_1_to_65535() {
        check(
            &[
                (0, false),
                (1, true),
                (65535, true),
                (65536, false),
                (-1, false),
            ],
            |p, port| p.listen_port = Some(port),
        );
    }

    #[test]
    fn a_count_is_minus_1_or_more() {
        let counts: [fn(&mut QbPreferences, i32); 7] = [
            |p, v| p.max_connections = Some(v),
            |p, v| p.max_connections_per_torrent = Some(v),
            |p, v| p.max_uploads = Some(v),
            |p, v| p.max_uploads_per_torrent = Some(v),
            |p, v| p.max_active_downloads = Some(v),
            |p, v| p.max_active_uploads = Some(v),
            |p, v| p.max_active_torrents = Some(v),
        ];
        for set in counts {
            check(&[(-2, false), (-1, true), (0, true), (i32::MAX, true)], set);
        }
    }

    #[test]
    fn a_speed_is_0_to_i32_max() {
        let speeds: [fn(&mut QbPreferences, i64); 4] = [
            |p, v| p.download_limit = Some(v),
            |p, v| p.upload_limit = Some(v),
            |p, v| p.alt_download_limit = Some(v),
            |p, v| p.alt_upload_limit = Some(v),
        ];
        let max = i64::from(i32::MAX);
        for set in speeds {
            check(
                &[(-1, false), (0, true), (max, true), (2_147_483_648, false)],
                set,
            );
        }
    }

    #[test]
    fn the_ratio_is_finite_and_0_to_9998() {
        check(
            &[
                (-0.1, false),
                (0.0, true),
                (9998.0, true),
                (9998.1, false),
                (f64::NAN, false),
                (f64::INFINITY, false),
            ],
            |p, ratio| p.max_ratio = Some(ratio),
        );
    }

    #[test]
    fn the_seeding_time_is_0_to_a_year() {
        check(
            &[(-1, false), (0, true), (525_600, true), (525_601, false)],
            |p, minutes| p.max_seeding_time_minutes = Some(minutes),
        );
    }

    #[test]
    fn a_share_limit_turned_on_comes_with_its_value() {
        let ratio = |enabled, ratio| QbPreferences {
            max_ratio_enabled: Some(enabled),
            max_ratio: ratio,
            ..QbPreferences::default()
        };
        assert!(valid(ratio(true, Some(1.5))));
        assert!(!valid(ratio(true, None)));
        assert!(valid(ratio(false, None)));

        let seeding = |enabled, minutes| QbPreferences {
            max_seeding_time_enabled: Some(enabled),
            max_seeding_time_minutes: minutes,
            ..QbPreferences::default()
        };
        assert!(valid(seeding(true, Some(60))));
        assert!(!valid(seeding(true, None)));
        assert!(valid(seeding(false, None)));
    }
}
