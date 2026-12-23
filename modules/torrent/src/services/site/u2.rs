//! U2 (<https://u2.dmhy.org>) as a site: a tracker with subtitles.

use super::ratio::Traffic;
use super::{
    Listing, Page, PrivateBittorrentSite, SiteQuery, SubtitleArchive, SubtitleDownloadSite,
    SubtitleListing,
};
use crate::error::SiteFailure;
use crate::model::TorrentSource;
use rust_decimal::Decimal;
use u2_client::{
    Account, Magic, MagicAudience, MagicEffect, Promotion, SearchPage, Subtitle, SubtitleId,
    SubtitleSearch, Torrent, TorrentId, TorrentSearch, U2Client, Uploader,
};
use url::Url;

/// How long the magic advised before a download lasts: the least U2 takes.
const MAGIC_HOURS: u16 = 24;

/// A session at U2. Clones share it, and the queue its requests wait in.
#[derive(Clone)]
pub struct U2Site(U2Client);

impl U2Site {
    /// A session signed in with `cookie`, the value of `nexusphp_u2`. Its
    /// requests wait in the queue of `queue_of`, if given.
    pub fn sign_in(cookie: &str, queue_of: Option<&Self>) -> Result<Self, u2_client::Error> {
        match queue_of {
            Some(Self(client)) => client.with_session(cookie),
            None => U2Client::new(cookie),
        }
        .map(Self)
    }
}

/// What a member of U2 may want to know before a download that counts.
#[derive(Debug, Clone, PartialEq)]
pub struct U2Advice {
    pub ucoin: Decimal,
    /// The UCoin that making the torrent free for the member alone for a day
    /// costs, estimated; `None` when U2 offers no magic for it.
    pub free_day_cost: Option<f64>,
    /// Where a browser casts it.
    pub magic_page: Url,
}

pub(super) fn failure(error: u2_client::Error) -> SiteFailure {
    use u2_client::Error;
    match error {
        Error::NotSignedIn | Error::InvalidCookie => SiteFailure::SignedOut,
        Error::Refused(message) => SiteFailure::Refused(message),
        Error::Http(error) => SiteFailure::Unreachable(error.to_string()),
        Error::Status(_)
        | Error::Redirect { .. }
        | Error::Page(_)
        | Error::InsufficientUCoin { .. }
        | Error::Url(_) => SiteFailure::Unreadable(error.to_string()),
    }
}

const fn traffic(account: &Account) -> Traffic {
    Traffic {
        uploaded: account.uploaded,
        downloaded: account.downloaded,
    }
}

fn page<T>(found: SearchPage<T>) -> Page<T> {
    Page {
        items: found.items,
        last_page: found.last_page,
    }
}

impl PrivateBittorrentSite for U2Site {
    type TorrentId = TorrentId;
    type Torrent = Torrent;
    type Advice = U2Advice;

    async fn traffic(&self) -> Result<Traffic, SiteFailure> {
        let account = self.0.account().await.map_err(failure)?;
        Ok(traffic(&account))
    }

    async fn search_torrents(&self, query: &SiteQuery) -> Result<Page<Torrent>, SiteFailure> {
        let search = TorrentSearch {
            page: query.page(),
            ..TorrentSearch::new(query.keywords())
        };
        self.0
            .search_torrents(&search)
            .await
            .map(page)
            .map_err(failure)
    }

    async fn before_download(
        &self,
        torrent: TorrentId,
    ) -> Result<(Traffic, U2Advice), SiteFailure> {
        let magic_page = self.0.magic_page(torrent).map_err(failure)?;
        let (account, free_day_cost) = match self.0.magic_form(torrent).await {
            Ok(form) => {
                let magic = Magic::new(MagicAudience::Myself, MagicEffect::Free, MAGIC_HOURS);
                (form.account().clone(), Some(form.estimate_cost(&magic)))
            }
            // U2 has no form for this torrent.
            Err(u2_client::Error::Page(_)) => (self.0.account().await.map_err(failure)?, None),
            Err(error) => return Err(failure(error)),
        };
        let advice = U2Advice {
            ucoin: account.ucoin,
            free_day_cost,
            magic_page,
        };
        Ok((traffic(&account), advice))
    }

    async fn torrent_source(&self, torrent: TorrentId) -> Result<TorrentSource, SiteFailure> {
        let link = self.0.torrent_link(torrent).await.map_err(failure)?;
        Ok(TorrentSource::Url(link.into_url().into()))
    }
}

impl SubtitleDownloadSite for U2Site {
    type SubtitleId = SubtitleId;
    type Subtitle = Subtitle;

    async fn search_subtitles(&self, query: &SiteQuery) -> Result<Page<Subtitle>, SiteFailure> {
        let search = SubtitleSearch {
            page: query.page(),
            ..SubtitleSearch::new(query.keywords())
        };
        self.0
            .search_subtitles(&search)
            .await
            .map(page)
            .map_err(failure)
    }

    async fn download_subtitle(
        &self,
        subtitle: SubtitleId,
    ) -> Result<SubtitleArchive, SiteFailure> {
        let file = self.0.download_subtitle(subtitle).await.map_err(failure)?;
        Ok(SubtitleArchive {
            name: file.name,
            content: file.content.into(),
        })
    }
}

/// How many bytes of a torrent of `size` bytes count under `promotion`.
const fn counted_bytes(promotion: Promotion, size: u64) -> u64 {
    match promotion {
        Promotion::Free | Promotion::DoubleUploadFree => 0,
        Promotion::HalfDownload | Promotion::DoubleUploadHalfDownload => size / 2,
        Promotion::ThirtyPercentDownload => (size / 10).saturating_mul(3),
        // The list does not show the factors of a custom one.
        Promotion::Normal | Promotion::DoubleUpload | Promotion::Custom => size,
    }
}

const fn promotion_label(promotion: Promotion) -> Option<&'static str> {
    match promotion {
        Promotion::Normal => None,
        Promotion::Free => Some("Free"),
        Promotion::DoubleUpload => Some("2X"),
        Promotion::DoubleUploadFree => Some("2X Free"),
        Promotion::HalfDownload => Some("50%"),
        Promotion::DoubleUploadHalfDownload => Some("2X 50%"),
        Promotion::ThirtyPercentDownload => Some("30%"),
        Promotion::Custom => Some("Custom"),
    }
}

pub(super) fn listing(torrent: Torrent) -> Listing {
    Listing {
        id: torrent.id.to_string(),
        title: torrent.title,
        subtitle: torrent.subtitle,
        category: torrent
            .category
            .name()
            .map_or_else(|| torrent.category.0.to_string(), str::to_owned),
        promotion: promotion_label(torrent.promotion),
        promotion_ends_at: torrent.promotion_ends_at,
        uploaded_at: torrent.uploaded_at,
        size_bytes: torrent.size,
        counted_bytes: counted_bytes(torrent.promotion, torrent.size),
        seeders: torrent.seeders,
        leechers: torrent.leechers,
        snatched: torrent.snatched,
    }
}

pub(super) fn subtitle_listing(subtitle: Subtitle) -> SubtitleListing {
    SubtitleListing {
        id: subtitle.id.to_string(),
        title: subtitle.title,
        language: subtitle.language,
        uploaded_at: subtitle.uploaded_at,
        size_bytes: subtitle.size,
        hits: subtitle.hits,
        uploader: match subtitle.uploader {
            Uploader::Member { name, .. } => Some(name),
            Uploader::Deleted { .. } | Uploader::Anonymous => None,
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_promotion_decides_how_much_of_a_download_counts() {
        for (promotion, counted) in [
            (Promotion::Normal, 1000),
            (Promotion::Free, 0),
            (Promotion::DoubleUpload, 1000),
            (Promotion::DoubleUploadFree, 0),
            (Promotion::HalfDownload, 500),
            (Promotion::DoubleUploadHalfDownload, 500),
            (Promotion::ThirtyPercentDownload, 300),
            (Promotion::Custom, 1000),
        ] {
            assert_eq!(counted_bytes(promotion, 1000), counted, "{promotion:?}");
        }
    }

    #[test]
    fn an_expired_cookie_is_told_apart() {
        assert!(matches!(
            failure(u2_client::Error::NotSignedIn),
            SiteFailure::SignedOut
        ));
        assert!(matches!(
            failure(u2_client::Error::Page("title of a torrent")),
            SiteFailure::Unreadable(_)
        ));
    }
}
