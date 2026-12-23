//! `app.torrent.api.SiteTrackerService`.

use super::{site, site_time};
use crate::services::AddKnownRule;
use crate::services::site::tracker::{
    DownloadPreview, DownloadSiteTorrent, PreviewSiteDownload, SearchSiteTorrents,
    SiteTrackerService,
};
use crate::services::site::{SiteAdvice, SiteQuery, SiteTorrent, SiteTorrentId};
use app_protobuf::torrent::api as pb;
use app_protobuf::torrent::api::preview_site_download_response::Advice;
use app_protobuf::torrent::api::site_tracker_service_server::SiteTrackerService as SiteTrackerApi;
use base::Error;
use base::rpc::guard;
use kanau::processor::Processor;
use membership::services::resolver::PermissionResolver;
use rebac::Organization;
use tonic::{Request, Response, Status};

/// The private trackers over gRPC.
#[derive(Clone)]
pub struct SiteTrackerRpc {
    trackers: SiteTrackerService,
    resolver: PermissionResolver,
}

impl SiteTrackerRpc {
    pub const fn new(trackers: SiteTrackerService, resolver: PermissionResolver) -> Self {
        Self { trackers, resolver }
    }
}

/// The torrent `id` of the site a request names.
fn torrent_id(site: &str, id: &str) -> Result<SiteTorrentId, Error> {
    SiteTorrentId::parse(self::site(site)?, id).ok_or(Error::InvalidInput)
}

fn site_torrent(torrent: SiteTorrent) -> pb::SiteTorrent {
    let torrent = torrent.listing();
    pb::SiteTorrent {
        id: torrent.id,
        title: torrent.title,
        subtitle: torrent.subtitle.unwrap_or_default(),
        category: torrent.category,
        promotion: torrent.promotion.unwrap_or_default().to_owned(),
        promotion_ends_at: torrent.promotion_ends_at.map(site_time).unwrap_or_default(),
        uploaded_at: site_time(torrent.uploaded_at),
        size_bytes: torrent.size_bytes,
        counted_bytes: torrent.counted_bytes,
        seeders: torrent.seeders,
        leechers: torrent.leechers,
        snatched: torrent.snatched,
    }
}

fn advice(advice: SiteAdvice) -> Advice {
    match advice {
        SiteAdvice::U2(advice) => Advice::U2(pb::U2Advice {
            ucoin: advice.ucoin.to_string(),
            free_day_cost: advice.free_day_cost,
            magic_url: advice.magic_page.into(),
        }),
    }
}

fn preview(preview: DownloadPreview) -> pb::PreviewSiteDownloadResponse {
    pb::PreviewSiteDownloadResponse {
        uploaded_bytes: preview.traffic.uploaded,
        downloaded_bytes: preview.traffic.downloaded,
        ratio: preview.forecast.before,
        ratio_after: preview.forecast.after,
        falls_below: preview.forecast.falls_below,
        advice: preview.advice.map(advice),
    }
}

#[tonic::async_trait]
impl SiteTrackerApi for SiteTrackerRpc {
    #[tracing::instrument(name = "grpc:SiteTrackerService.SearchSiteTorrents", skip_all, err, fields(identity = tracing::field::Empty))]
    async fn search_site_torrents(
        &self,
        request: Request<pb::SearchSiteTorrentsRequest>,
    ) -> Result<Response<pb::SearchSiteTorrentsResponse>, Status> {
        let caller = base::rpc::caller(&request)?;
        let request = request.into_inner();
        let site = site(&request.site)?;
        let query = SiteQuery::parse(&request.keywords, request.page)?;
        let guard = guard::<_, AddKnownRule>(&self.resolver, caller, Organization).await?;
        let page = self
            .trackers
            .process(SearchSiteTorrents { guard, site, query })
            .await?;
        Ok(Response::new(pb::SearchSiteTorrentsResponse {
            torrents: page.items.into_iter().map(site_torrent).collect(),
            last_page: page.last_page,
        }))
    }

    #[tracing::instrument(name = "grpc:SiteTrackerService.PreviewSiteDownload", skip_all, err, fields(identity = tracing::field::Empty))]
    async fn preview_site_download(
        &self,
        request: Request<pb::PreviewSiteDownloadRequest>,
    ) -> Result<Response<pb::PreviewSiteDownloadResponse>, Status> {
        let caller = base::rpc::caller(&request)?;
        let request = request.into_inner();
        let torrent = torrent_id(&request.site, &request.torrent_id)?;
        let guard = guard::<_, AddKnownRule>(&self.resolver, caller, Organization).await?;
        let found = self
            .trackers
            .process(PreviewSiteDownload {
                guard,
                torrent,
                counted_bytes: request.counted_bytes,
            })
            .await?;
        Ok(Response::new(preview(found)))
    }

    #[tracing::instrument(name = "grpc:SiteTrackerService.DownloadSiteTorrent", skip_all, err, fields(identity = tracing::field::Empty))]
    async fn download_site_torrent(
        &self,
        request: Request<pb::DownloadSiteTorrentRequest>,
    ) -> Result<Response<pb::DownloadSiteTorrentResponse>, Status> {
        let caller = base::rpc::caller(&request)?;
        let request = request.into_inner();
        let torrent = torrent_id(&request.site, &request.torrent_id)?;
        let guard = guard::<_, AddKnownRule>(&self.resolver, caller, Organization).await?;
        self.trackers
            .process(DownloadSiteTorrent {
                guard,
                torrent,
                options: request.options.unwrap_or_default().into(),
            })
            .await?;
        Ok(Response::new(pb::DownloadSiteTorrentResponse {}))
    }
}
