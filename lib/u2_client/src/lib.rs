//! # `u2_client`: the tracker U2 (<https://u2.dmhy.org>), as a member's browser
//!
//! U2 has no API, so [`U2Client`] loads the pages a member sees and reads
//! them. [`U2Client::search_torrents`] finds torrents, and
//! [`U2Client::torrent_link`] the download link of one that carries the
//! member's key. [`U2Client::search_subtitles`] finds subtitles;
//! [`U2Client::subtitle_link`] is the link of one, which needs the cookie,
//! and [`U2Client::download_subtitle`] its file. The client is signed in
//! with the `nexusphp_u2` cookie of a browser session.
//!
//! ```no_run
//! # async fn example() -> Result<(), u2_client::Error> {
//! use u2_client::{Category, TorrentSearch, U2Client};
//!
//! let client = U2Client::new("the value of the cookie nexusphp_u2")?;
//! let found = client
//!     .search_torrents(&TorrentSearch {
//!         categories: vec![Category::BDMV],
//!         ..TorrentSearch::new("葬送のフリーレン")
//!     })
//!     .await?;
//! if let Some(torrent) = found.items.first() {
//!     let link = client.torrent_link(torrent.id).await?;
//!     println!("{}: {}", torrent.title, link.url());
//! }
//! # Ok(())
//! # }
//! ```
//!
//! ## One request every 10 seconds
//!
//! Requests wait in one queue, first come, first served: one is sent only
//! [`REQUEST_INTERVAL`] after the one before it was answered. A call can
//! therefore take long, and a caller that stops waiting just drops it. The
//! queue belongs to the client and its clones, so a program makes one client
//! and clones it; a second [`U2Client::new`] would have a queue of its own.
//!
//! ## What is read
//!
//! Pages are read by their markup, never by their text, which is in the
//! language the member chose. A page that lacks something expected is
//! [`Error::Page`], not a result with holes. Times are as U2 shows them, in
//! the time zone of the member's settings, which the pages don't name.

#![deny(clippy::unwrap_used)]
#![deny(clippy::expect_used)]
#![deny(clippy::panic)]
#![warn(clippy::arithmetic_side_effects)]

mod client;
mod error;
mod file;
mod link;
mod page;
mod queue;
mod subtitle;
mod torrent;

pub use client::{REQUEST_INTERVAL, U2Client};
pub use error::Error;
pub use file::SubtitleFile;
pub use link::TorrentLink;
pub use page::SearchPage;
pub use subtitle::{Language, Subtitle, SubtitleId, SubtitleSearch, Uploader};
pub use torrent::{
    BookmarkFilter, Category, MatchMode, Promotion, SearchArea, SeedFilter, SortBy, SortOrder,
    Torrent, TorrentId, TorrentSearch,
};
