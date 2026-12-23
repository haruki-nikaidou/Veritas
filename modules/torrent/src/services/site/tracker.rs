//! Searching the private trackers and downloading from them.

use super::account::SiteAccountService;
use super::ratio::{Forecast, Traffic, forecast};
use super::{Page, SiteAdvice, SiteKind, SiteQuery, SiteTorrent, SiteTorrentId};
use crate::error::Error;
use crate::model::AddOptions;
use crate::services::AddKnownGuard;
use crate::services::torrent::{AddFromSite, TorrentService};
use kanau::processor::Processor;

/// Searches trackers and hands their torrents to qBittorrent.
#[derive(Clone)]
pub struct SiteTrackerService {
    accounts: SiteAccountService,
    torrents: TorrentService,
}

impl SiteTrackerService {
    pub const fn new(accounts: SiteAccountService, torrents: TorrentService) -> Self {
        Self { accounts, torrents }
    }
}

/// One page of the torrents a site has for a search.
pub struct SearchSiteTorrents {
    pub guard: AddKnownGuard,
    pub site: SiteKind,
    pub query: SiteQuery,
}

impl Processor<SearchSiteTorrents> for SiteTrackerService {
    type Output = Page<SiteTorrent>;
    type Error = Error;

    #[tracing::instrument(name = "Service:SearchSiteTorrents", skip_all, err, fields(identity = %input.guard.subject().caller.subject()))]
    async fn process(&self, input: SearchSiteTorrents) -> Result<Page<SiteTorrent>, Error> {
        let site = self.accounts.session(input.site).await?;
        Ok(site.search_torrents(&input.query).await?)
    }
}

/// What downloading a torrent does to the site's account.
pub struct PreviewSiteDownload {
    pub guard: AddKnownGuard,
    pub torrent: SiteTorrentId,
    /// [`Listing::counted_bytes`](super::Listing::counted_bytes) of the list
    /// the member chose it from. It only shapes a warning, so it is taken as
    /// given.
    pub counted_bytes: u64,
}

pub struct DownloadPreview {
    pub traffic: Traffic,
    pub forecast: Forecast,
    /// `None` when the download does not count.
    pub advice: Option<SiteAdvice>,
}

impl Processor<PreviewSiteDownload> for SiteTrackerService {
    type Output = DownloadPreview;
    type Error = Error;

    #[tracing::instrument(name = "Service:PreviewSiteDownload", skip_all, err, fields(identity = %input.guard.subject().caller.subject()))]
    async fn process(&self, input: PreviewSiteDownload) -> Result<DownloadPreview, Error> {
        let site = self.accounts.session(input.torrent.site()).await?;
        let (traffic, advice) = site
            .before_download(input.torrent, input.counted_bytes)
            .await?;
        Ok(DownloadPreview {
            traffic,
            forecast: forecast(traffic, input.counted_bytes),
            advice,
        })
    }
}

/// Download a torrent of a site with qBittorrent.
pub struct DownloadSiteTorrent {
    pub guard: AddKnownGuard,
    pub torrent: SiteTorrentId,
    pub options: AddOptions,
}

impl Processor<DownloadSiteTorrent> for SiteTrackerService {
    type Output = ();
    type Error = Error;

    #[tracing::instrument(name = "Service:DownloadSiteTorrent", skip_all, err, fields(identity = %input.guard.subject().caller.subject()))]
    async fn process(&self, input: DownloadSiteTorrent) -> Result<(), Error> {
        let site = self.accounts.session(input.torrent.site()).await?;
        let source = site.torrent_source(input.torrent).await?;
        self.torrents
            .process(AddFromSite {
                guard: input.guard,
                source,
                options: input.options,
            })
            .await
    }
}
