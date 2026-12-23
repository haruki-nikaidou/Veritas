//! `app.torrent.api.SiteSubtitleService`.

use super::{site, site_time};
use crate::services::AddKnownRule;
use crate::services::site::subtitle::{
    DownloadSiteSubtitle, SearchSiteSubtitles, SiteSubtitleService,
};
use crate::services::site::{SiteQuery, SiteSubtitle, SiteSubtitleId};
use app_protobuf::torrent::api as pb;
use app_protobuf::torrent::api::site_subtitle_service_server::SiteSubtitleService as SiteSubtitleApi;
use base::Error;
use base::rpc::guard;
use kanau::processor::Processor;
use membership::services::resolver::PermissionResolver;
use rebac::Organization;
use tonic::{Request, Response, Status};

/// The subtitles of private sites over gRPC.
#[derive(Clone)]
pub struct SiteSubtitleRpc {
    subtitles: SiteSubtitleService,
    resolver: PermissionResolver,
}

impl SiteSubtitleRpc {
    pub const fn new(subtitles: SiteSubtitleService, resolver: PermissionResolver) -> Self {
        Self {
            subtitles,
            resolver,
        }
    }
}

fn site_subtitle(subtitle: SiteSubtitle) -> pb::SiteSubtitle {
    let subtitle = subtitle.listing();
    pb::SiteSubtitle {
        id: subtitle.id,
        title: subtitle.title,
        language: subtitle.language,
        uploaded_at: site_time(subtitle.uploaded_at),
        size_bytes: subtitle.size_bytes,
        hits: subtitle.hits,
        uploader: subtitle.uploader.unwrap_or_default(),
    }
}

#[tonic::async_trait]
impl SiteSubtitleApi for SiteSubtitleRpc {
    #[tracing::instrument(name = "grpc:SiteSubtitleService.SearchSiteSubtitles", skip_all, err, fields(identity = tracing::field::Empty))]
    async fn search_site_subtitles(
        &self,
        request: Request<pb::SearchSiteSubtitlesRequest>,
    ) -> Result<Response<pb::SearchSiteSubtitlesResponse>, Status> {
        let caller = base::rpc::caller(&request)?;
        let request = request.into_inner();
        let site = site(&request.site)?;
        let query = SiteQuery::parse(&request.keywords, request.page)?;
        let guard = guard::<_, AddKnownRule>(&self.resolver, caller, Organization).await?;
        let page = self
            .subtitles
            .process(SearchSiteSubtitles { guard, site, query })
            .await?;
        Ok(Response::new(pb::SearchSiteSubtitlesResponse {
            subtitles: page.items.into_iter().map(site_subtitle).collect(),
            last_page: page.last_page,
        }))
    }

    #[tracing::instrument(name = "grpc:SiteSubtitleService.DownloadSiteSubtitle", skip_all, err, fields(identity = tracing::field::Empty))]
    async fn download_site_subtitle(
        &self,
        request: Request<pb::DownloadSiteSubtitleRequest>,
    ) -> Result<Response<pb::DownloadSiteSubtitleResponse>, Status> {
        let caller = base::rpc::caller(&request)?;
        let request = request.into_inner();
        let subtitle = SiteSubtitleId::parse(site(&request.site)?, &request.subtitle_id)
            .ok_or(Error::InvalidInput)?;
        let guard = guard::<_, AddKnownRule>(&self.resolver, caller, Organization).await?;
        let archive = self
            .subtitles
            .process(DownloadSiteSubtitle { guard, subtitle })
            .await?;
        Ok(Response::new(pb::DownloadSiteSubtitleResponse {
            filename: archive.name.unwrap_or_default(),
            data: archive.content,
        }))
    }
}
