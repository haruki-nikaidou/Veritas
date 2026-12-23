//! Searching the sites that have subtitles and downloading from them.

use super::account::SiteAccountService;
use super::{Page, SiteKind, SiteQuery, SiteSubtitle, SiteSubtitleId, SubtitleArchive};
use crate::error::Error;
use crate::services::AddKnownGuard;
use kanau::processor::Processor;

/// Searches subtitles and fetches their files.
#[derive(Clone)]
pub struct SiteSubtitleService {
    accounts: SiteAccountService,
}

impl SiteSubtitleService {
    pub const fn new(accounts: SiteAccountService) -> Self {
        Self { accounts }
    }
}

/// One page of the subtitles a site has for a search. `NotFound` for a site
/// without subtitles.
pub struct SearchSiteSubtitles {
    pub guard: AddKnownGuard,
    pub site: SiteKind,
    pub query: SiteQuery,
}

impl Processor<SearchSiteSubtitles> for SiteSubtitleService {
    type Output = Page<SiteSubtitle>;
    type Error = Error;

    #[tracing::instrument(name = "Service:SearchSiteSubtitles", skip_all, err, fields(identity = %input.guard.subject().caller.subject()))]
    async fn process(&self, input: SearchSiteSubtitles) -> Result<Page<SiteSubtitle>, Error> {
        if !input.site.offers_subtitles() {
            return Err(base::Error::NotFound.into());
        }
        let site = self.accounts.session(input.site).await?;
        Ok(site.search_subtitles(&input.query).await?)
    }
}

/// The file of a subtitle.
pub struct DownloadSiteSubtitle {
    pub guard: AddKnownGuard,
    pub subtitle: SiteSubtitleId,
}

impl Processor<DownloadSiteSubtitle> for SiteSubtitleService {
    type Output = SubtitleArchive;
    type Error = Error;

    #[tracing::instrument(name = "Service:DownloadSiteSubtitle", skip_all, err, fields(identity = %input.guard.subject().caller.subject()))]
    async fn process(&self, input: DownloadSiteSubtitle) -> Result<SubtitleArchive, Error> {
        let site = self.accounts.session(input.subtitle.site()).await?;
        Ok(site.download_subtitle(input.subtitle).await?)
    }
}
