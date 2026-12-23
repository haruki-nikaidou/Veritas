//! The `api` services of the torrent manager: `app.torrent.api`. The agent's
//! stream and the members' calls share the listener; each proves its own
//! rule.

mod agent;
mod category;
mod layout;
mod qbittorrent;
mod site_account;
mod site_subtitle;
mod site_tracker;
mod source;
mod torrent;

pub use agent::AgentRpc;
pub use category::CategoryRpc;
pub use layout::LayoutRpc;
pub use qbittorrent::QbittorrentRpc;
pub use site_account::SiteAccountRpc;
pub use site_subtitle::SiteSubtitleRpc;
pub use site_tracker::SiteTrackerRpc;
pub use source::SourceRpc;
pub use torrent::TorrentRpc;

use crate::model::InfoHash;
use crate::services::site::SiteKind;
use base::Error;
use time::PrimitiveDateTime;

/// An info-hash a request names; `InvalidInput` for anything else.
fn info_hash(text: &str) -> Result<InfoHash, Error> {
    InfoHash::parse(text).ok_or(Error::InvalidInput)
}

/// A private site a request names; `InvalidInput` for an unknown one.
fn site(text: &str) -> Result<SiteKind, Error> {
    SiteKind::parse(text).ok_or(Error::InvalidInput)
}

/// A time of a site, which names no time zone: `YYYY-MM-DD HH:MM`.
fn site_time(at: PrimitiveDateTime) -> String {
    format!("{} {:02}:{:02}", at.date(), at.hour(), at.minute())
}
