//! The `api` services of the torrent manager: `app.torrent.api`. The agent's
//! stream and the members' calls share the listener; each proves its own
//! rule.

mod agent;
mod category;
mod layout;
mod qbittorrent;
mod source;
mod torrent;

pub use agent::AgentRpc;
pub use category::CategoryRpc;
pub use layout::LayoutRpc;
pub use qbittorrent::QbittorrentRpc;
pub use source::SourceRpc;
pub use torrent::TorrentRpc;

use crate::model::InfoHash;
use base::Error;

/// An info-hash a request names; `InvalidInput` for anything else.
fn info_hash(text: &str) -> Result<InfoHash, Error> {
    InfoHash::parse(text).ok_or(Error::InvalidInput)
}
