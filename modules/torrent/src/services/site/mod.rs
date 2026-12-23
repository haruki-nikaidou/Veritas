//! Private sites the family has an account at: trackers, and sites with
//! subtitles.
//!
//! A site is a client implementing [`PrivateBittorrentSite`],
//! [`SubtitleDownloadSite`] or both, plus one variant of [`SiteKind`],
//! [`Site`] and each enum of what a site returns. Every `match` on them is
//! exhaustive, so the compiler lists what a new site still needs.
//!
//! A site may answer slowly (U2 is asked at most once in 10 seconds), so
//! [`Site`] gives up after [`PATIENCE`].

pub mod account;
pub mod ratio;
pub mod subtitle;
pub mod tracker;
pub mod u2;

pub use crate::entities::db::site_account::SiteKind;

use crate::error::{Error, SiteError, SiteFailure};
use crate::model::TorrentSource;
use ratio::Traffic;
use std::time::Duration;
use time::PrimitiveDateTime;
use u2::{U2Advice, U2Site};

/// How long one operation at a site may take, waiting for its turn included.
const PATIENCE: Duration = Duration::from_secs(60);
const MAX_KEYWORDS_CHARS: usize = 200;

/// One page of what a search found; the first page is 0.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Page<T> {
    pub items: Vec<T>,
    pub last_page: u32,
}

impl<T> Page<T> {
    fn map<U>(self, item: impl FnMut(T) -> U) -> Page<U> {
        Page {
            items: self.items.into_iter().map(item).collect(),
            last_page: self.last_page,
        }
    }
}

/// A search: keywords, none of which lists everything, and a page.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SiteQuery {
    keywords: String,
    page: u32,
}

impl SiteQuery {
    /// `InvalidInput` for keywords over 200 characters once trimmed.
    pub fn parse(keywords: &str, page: u32) -> Result<Self, Error> {
        let keywords = keywords.trim();
        if keywords.chars().count() > MAX_KEYWORDS_CHARS {
            return Err(base::Error::InvalidInput.into());
        }
        Ok(Self {
            keywords: keywords.to_owned(),
            page,
        })
    }

    pub fn keywords(&self) -> &str {
        &self.keywords
    }

    pub const fn page(&self) -> u32 {
        self.page
    }
}

/// A private tracker the family's account is signed in to.
pub trait PrivateBittorrentSite {
    type TorrentId: Copy + Send;
    type Torrent: Send;
    /// What this site alone advises before a download.
    type Advice: Send;

    fn traffic(&self) -> impl Future<Output = Result<Traffic, SiteFailure>> + Send;

    fn search_torrents(
        &self,
        query: &SiteQuery,
    ) -> impl Future<Output = Result<Page<Self::Torrent>, SiteFailure>> + Send;

    /// The account's traffic now and the site's advice, before `torrent` is
    /// downloaded.
    fn before_download(
        &self,
        torrent: Self::TorrentId,
    ) -> impl Future<Output = Result<(Traffic, Self::Advice), SiteFailure>> + Send;

    /// What qBittorrent is given to download `torrent`: a link carrying the
    /// account's key, or the file.
    fn torrent_source(
        &self,
        torrent: Self::TorrentId,
    ) -> impl Future<Output = Result<TorrentSource, SiteFailure>> + Send;
}

/// A site subtitles are downloaded from.
pub trait SubtitleDownloadSite {
    type SubtitleId: Copy + Send;
    type Subtitle: Send;

    fn search_subtitles(
        &self,
        query: &SiteQuery,
    ) -> impl Future<Output = Result<Page<Self::Subtitle>, SiteFailure>> + Send;

    fn download_subtitle(
        &self,
        subtitle: Self::SubtitleId,
    ) -> impl Future<Output = Result<SubtitleArchive, SiteFailure>> + Send;
}

/// The file of a subtitle, as the site sends it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SubtitleArchive {
    /// `None` when the site names none.
    pub name: Option<String>,
    pub content: Vec<u8>,
}

/// A signed-in session at a site. Clones share it.
#[derive(Clone)]
pub enum Site {
    U2(U2Site),
}

/// A torrent of a site, by the site's own ID.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SiteTorrentId {
    U2(u2_client::TorrentId),
}

impl SiteTorrentId {
    /// `None` when `id` cannot be an ID of `site`.
    pub fn parse(site: SiteKind, id: &str) -> Option<Self> {
        match site {
            SiteKind::U2 => id.parse().ok().map(u2_client::TorrentId).map(Self::U2),
        }
    }

    pub const fn site(self) -> SiteKind {
        match self {
            Self::U2(_) => SiteKind::U2,
        }
    }
}

/// A torrent as a site lists it.
pub enum SiteTorrent {
    U2(u2_client::Torrent),
}

impl SiteTorrent {
    pub fn listing(self) -> Listing {
        match self {
            Self::U2(torrent) => u2::listing(torrent),
        }
    }
}

/// What a site alone advises before a download.
pub enum SiteAdvice {
    U2(U2Advice),
}

/// A subtitle of a site, by the site's own ID.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SiteSubtitleId {
    U2(u2_client::SubtitleId),
}

impl SiteSubtitleId {
    /// `None` when `id` cannot be an ID of `site`.
    pub fn parse(site: SiteKind, id: &str) -> Option<Self> {
        match site {
            SiteKind::U2 => id.parse().ok().map(u2_client::SubtitleId).map(Self::U2),
        }
    }

    pub const fn site(self) -> SiteKind {
        match self {
            Self::U2(_) => SiteKind::U2,
        }
    }
}

/// A subtitle as a site lists it.
pub enum SiteSubtitle {
    U2(u2_client::Subtitle),
}

impl SiteSubtitle {
    pub fn listing(self) -> SubtitleListing {
        match self {
            Self::U2(subtitle) => u2::subtitle_listing(subtitle),
        }
    }
}

/// What a torrent of any site shows in a list.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Listing {
    pub id: String,
    pub title: String,
    pub subtitle: Option<String>,
    pub category: String,
    /// What its traffic counts for, in a few letters; `None` for all of it.
    pub promotion: Option<&'static str>,
    /// In the time zone of the account.
    pub promotion_ends_at: Option<PrimitiveDateTime>,
    /// In the time zone of the account.
    pub uploaded_at: PrimitiveDateTime,
    pub size_bytes: u64,
    /// The bytes downloading it to the end adds to the account's downloaded
    /// amount; the whole size when the site does not tell.
    pub counted_bytes: u64,
    pub seeders: u32,
    pub leechers: u32,
    pub snatched: u32,
}

/// What a subtitle of any site shows in a list.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SubtitleListing {
    pub id: String,
    pub title: String,
    pub language: String,
    /// In the time zone of the account.
    pub uploaded_at: PrimitiveDateTime,
    pub size_bytes: u64,
    /// How often it was downloaded.
    pub hits: u32,
    pub uploader: Option<String>,
}

/// A torrent source a site handed over. Only [`Site::torrent_source`] makes
/// one. It may carry the account's key, so it is a secret.
pub struct SiteSource(TorrentSource);

impl SiteSource {
    pub fn into_source(self) -> TorrentSource {
        self.0
    }
}

impl Site {
    pub const fn kind(&self) -> SiteKind {
        match self {
            Self::U2(_) => SiteKind::U2,
        }
    }

    /// A session of `kind` signed in with `secret`, whose requests take
    /// turns with those of `queue_of`. Nothing is asked of the site yet.
    /// `InvalidInput` for a secret the site cannot take.
    pub fn sign_in(kind: SiteKind, secret: &str, queue_of: Option<&Self>) -> Result<Self, Error> {
        match kind {
            SiteKind::U2 => {
                let queue_of = queue_of.map(|Self::U2(site)| site);
                match U2Site::sign_in(secret, queue_of) {
                    Ok(site) => Ok(Self::U2(site)),
                    Err(u2_client::Error::InvalidCookie) => Err(base::Error::InvalidInput.into()),
                    Err(error) => Err(SiteError {
                        site: kind,
                        failure: u2::failure(error),
                    }
                    .into()),
                }
            }
        }
    }

    /// What `question` finds out, given [`PATIENCE`].
    async fn asked<T>(
        &self,
        question: impl Future<Output = Result<T, SiteFailure>>,
    ) -> Result<T, SiteError> {
        tokio::time::timeout(PATIENCE, question)
            .await
            .unwrap_or(Err(SiteFailure::Busy))
            .map_err(|failure| SiteError {
                site: self.kind(),
                failure,
            })
    }

    pub async fn traffic(&self) -> Result<Traffic, SiteError> {
        match self {
            Self::U2(site) => self.asked(site.traffic()).await,
        }
    }

    pub async fn search_torrents(&self, query: &SiteQuery) -> Result<Page<SiteTorrent>, SiteError> {
        match self {
            Self::U2(site) => {
                let page = self.asked(site.search_torrents(query)).await?;
                Ok(page.map(SiteTorrent::U2))
            }
        }
    }

    /// The account's traffic now, and what the site advises before
    /// `torrent`, of which `counted_bytes` count, is downloaded.
    pub async fn before_download(
        &self,
        torrent: SiteTorrentId,
        counted_bytes: u64,
    ) -> Result<(Traffic, Option<SiteAdvice>), SiteError> {
        match (self, torrent) {
            (Self::U2(site), SiteTorrentId::U2(id)) => {
                let (traffic, advice) = self.asked(site.before_download(id)).await?;
                // A magic is for downloads that count.
                let advice = (counted_bytes > 0).then_some(SiteAdvice::U2(advice));
                Ok((traffic, advice))
            }
        }
    }

    pub async fn torrent_source(&self, torrent: SiteTorrentId) -> Result<SiteSource, SiteError> {
        match (self, torrent) {
            (Self::U2(site), SiteTorrentId::U2(id)) => {
                self.asked(site.torrent_source(id)).await.map(SiteSource)
            }
        }
    }

    pub async fn search_subtitles(
        &self,
        query: &SiteQuery,
    ) -> Result<Page<SiteSubtitle>, SiteError> {
        match self {
            Self::U2(site) => {
                let page = self.asked(site.search_subtitles(query)).await?;
                Ok(page.map(SiteSubtitle::U2))
            }
        }
    }

    pub async fn download_subtitle(
        &self,
        subtitle: SiteSubtitleId,
    ) -> Result<SubtitleArchive, SiteError> {
        match (self, subtitle) {
            (Self::U2(site), SiteSubtitleId::U2(id)) => {
                self.asked(site.download_subtitle(id)).await
            }
        }
    }
}
