//! # `u2_client`: the tracker U2 (<https://u2.dmhy.org>), as a member's browser
//!
//! U2 has no API, so [`U2Client`] loads the pages a member sees and reads
//! them. [`U2Client::search_torrents`] finds torrents, and
//! [`U2Client::torrent_link`] the download link of one that carries the
//! member's key. [`U2Client::search_subtitles`] finds subtitles;
//! [`U2Client::subtitle_link`] is the link of one, which needs the cookie,
//! and [`U2Client::download_subtitle`] its file. [`U2Client::account`] is
//! what the member uploaded, downloaded and has in UCoin. The client is
//! signed in with the `nexusphp_u2` cookie of a browser session.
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
//! ## Magic
//!
//! A magic is a promotion the member puts on a torrent for UCoin, such as
//! free downloads for a day. [`U2Client::magic_form`] loads what the price
//! depends on; [`MagicForm::estimate_cost`] then calculates the UCoin any
//! magic consumes without asking U2 again. Casting one takes the exact price
//! first: [`U2Client::quote_magic`] asks for it, and only its answer can be
//! given to [`U2Client::cast_magic`], which spends the UCoin.
//!
//! ```no_run
//! # async fn example(client: u2_client::U2Client) -> Result<(), u2_client::Error> {
//! use u2_client::{Magic, MagicAudience, MagicEffect, TorrentId};
//!
//! let form = client.magic_form(TorrentId(65709)).await?;
//! let magic = Magic::new(MagicAudience::Myself, MagicEffect::Free, 24);
//! if form.estimate_cost(&magic) < 50_000.0 {
//!     let quote = client.quote_magic(&form, &magic).await?;
//!     println!("{} UCoin", quote.cost());
//!     client.cast_magic(quote).await?;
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
//! [`U2Client::with_session`] changes the cookie and keeps the queue.
//!
//! ## What is read
//!
//! Pages are read by their markup and numbers, never by their words, which
//! are in the language the member chose. A page that lacks something
//! expected is [`Error::Page`], not a result with holes. Times are as U2
//! shows them, in the time zone of the member's settings, which the pages
//! don't name.

#![deny(clippy::unwrap_used)]
#![deny(clippy::expect_used)]
#![deny(clippy::panic)]
#![warn(clippy::arithmetic_side_effects)]

mod account;
mod client;
mod error;
mod file;
mod link;
mod magic;
mod page;
mod queue;
mod subtitle;
mod torrent;

pub use account::Account;
pub use client::{REQUEST_INTERVAL, U2Client};
pub use error::Error;
pub use file::SubtitleFile;
pub use link::TorrentLink;
pub use magic::{Magic, MagicAudience, MagicEffect, MagicForm, MagicQuote};
pub use page::SearchPage;
pub use subtitle::{Language, Subtitle, SubtitleId, SubtitleSearch, Uploader};
pub use torrent::{
    BookmarkFilter, Category, MatchMode, Promotion, SearchArea, SeedFilter, SortBy, SortOrder,
    Torrent, TorrentId, TorrentSearch,
};
