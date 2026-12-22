//! `app.torrent.api.TorrentService`.

use super::info_hash;
use crate::entities::db::category::CategoryId;
use crate::model::{ManageAction, TorrentSource};
use crate::services::catalog::{CatalogService, Metadata, SearchTorrents, UpdateMetadata};
use crate::services::hub::AgentStatus;
use crate::services::source::{Classified, Classify, SourceService};
use crate::services::torrent::{
    AddArbitrary, AddKnown, GetDetail, GetPeers, ListTorrents, Manage as ManageTorrents,
    TorrentItem, TorrentService,
};
use crate::services::{AddArbitraryRule, AddKnownRule, Base, Manage};
use app_protobuf::torrent::api as pb;
use app_protobuf::torrent::api::torrent_service_server::TorrentService as TorrentApi;
use base::Error;
use base::rpc::convert::{timestamp, uuid};
use base::rpc::guard;
use kanau::processor::Processor;
use membership::services::resolver::PermissionResolver;
use rebac::Organization;
use std::sync::Arc;
use time::PrimitiveDateTime;
use tonic::{Request, Response, Status};
use url::Url;

/// The torrents over gRPC.
#[derive(Clone)]
pub struct TorrentRpc {
    torrents: TorrentService,
    catalog: CatalogService,
    sources: SourceService,
    resolver: PermissionResolver,
}

impl TorrentRpc {
    pub const fn new(
        torrents: TorrentService,
        catalog: CatalogService,
        sources: SourceService,
        resolver: PermissionResolver,
    ) -> Self {
        Self {
            torrents,
            catalog,
            sources,
            resolver,
        }
    }
}

fn agent_status(agent: AgentStatus) -> pb::AgentStatus {
    pb::AgentStatus {
        connected: agent.connected,
        qbittorrent_reachable: agent.qbittorrent_reachable,
        agent_version: agent.agent_version,
        qbittorrent_version: agent.qbittorrent_version,
        // Taken in UTC.
        connected_at: agent
            .connected_at
            .map(|at| timestamp(PrimitiveDateTime::new(at.date(), at.time()))),
    }
}

fn torrent_item(item: TorrentItem) -> pb::TorrentItem {
    pb::TorrentItem {
        torrent: Some(Arc::unwrap_or_clone(item.torrent).into()),
        metadata: Some(pb::TorrentMetadata {
            title: item.title.unwrap_or_default(),
            category_id: item.category_id.map(|id| id.0.to_string()),
            attributes: item.attributes.into_iter().collect(),
        }),
    }
}

fn category_id(id: Option<&str>) -> Result<Option<CategoryId>, Error> {
    id.map(|id| uuid(id).map(CategoryId)).transpose()
}

#[tonic::async_trait]
impl TorrentApi for TorrentRpc {
    #[tracing::instrument(name = "grpc:TorrentService.ListTorrents", skip_all, err, fields(identity = tracing::field::Empty))]
    async fn list_torrents(
        &self,
        request: Request<pb::ListTorrentsRequest>,
    ) -> Result<Response<pb::ListTorrentsResponse>, Status> {
        let caller = base::rpc::caller(&request)?;
        let guard = guard::<_, Base>(&self.resolver, caller, Organization).await?;
        let list = self.torrents.process(ListTorrents { guard }).await?;
        Ok(Response::new(pb::ListTorrentsResponse {
            agent: Some(agent_status(list.agent)),
            torrents: list.torrents.into_iter().map(torrent_item).collect(),
            transfer: Some(list.transfer.into()),
            qb_categories: list.qb_categories.into_iter().map(Into::into).collect(),
            qb_tags: list.qb_tags,
        }))
    }

    #[tracing::instrument(name = "grpc:TorrentService.GetTorrentDetail", skip_all, err, fields(identity = tracing::field::Empty))]
    async fn get_torrent_detail(
        &self,
        request: Request<pb::GetTorrentDetailRequest>,
    ) -> Result<Response<pb::GetTorrentDetailResponse>, Status> {
        let caller = base::rpc::caller(&request)?;
        let info_hash = info_hash(&request.get_ref().info_hash)?;
        let guard = guard::<_, Base>(&self.resolver, caller, Organization).await?;
        let detail = self
            .torrents
            .process(GetDetail { guard, info_hash })
            .await?;
        Ok(Response::new(pb::GetTorrentDetailResponse {
            detail: Some(detail.into()),
        }))
    }

    #[tracing::instrument(name = "grpc:TorrentService.GetTorrentPeers", skip_all, err, fields(identity = tracing::field::Empty))]
    async fn get_torrent_peers(
        &self,
        request: Request<pb::GetTorrentPeersRequest>,
    ) -> Result<Response<pb::GetTorrentPeersResponse>, Status> {
        let caller = base::rpc::caller(&request)?;
        let info_hash = info_hash(&request.get_ref().info_hash)?;
        let guard = guard::<_, Base>(&self.resolver, caller, Organization).await?;
        let peers = self.torrents.process(GetPeers { guard, info_hash }).await?;
        Ok(Response::new(pb::GetTorrentPeersResponse {
            peers: peers.into_iter().map(Into::into).collect(),
        }))
    }

    #[tracing::instrument(name = "grpc:TorrentService.SearchTorrents", skip_all, err, fields(identity = tracing::field::Empty))]
    async fn search_torrents(
        &self,
        request: Request<pb::SearchTorrentsRequest>,
    ) -> Result<Response<pb::SearchTorrentsResponse>, Status> {
        let caller = base::rpc::caller(&request)?;
        let request = request.into_inner();
        let category = category_id(request.category_id.as_deref())?;
        let guard = guard::<_, Base>(&self.resolver, caller, Organization).await?;
        let found = self
            .catalog
            .process(SearchTorrents {
                guard,
                query: request.query,
                category,
            })
            .await?;
        Ok(Response::new(pb::SearchTorrentsResponse {
            info_hashes: found.iter().map(ToString::to_string).collect(),
        }))
    }

    #[tracing::instrument(name = "grpc:TorrentService.UpdateTorrentMetadata", skip_all, err, fields(identity = tracing::field::Empty))]
    async fn update_torrent_metadata(
        &self,
        request: Request<pb::UpdateTorrentMetadataRequest>,
    ) -> Result<Response<pb::UpdateTorrentMetadataResponse>, Status> {
        let caller = base::rpc::caller(&request)?;
        let request = request.into_inner();
        let info_hash = info_hash(&request.info_hash)?;
        let metadata = request.metadata.ok_or(Error::InvalidInput)?;
        let metadata = Metadata::parse(
            &metadata.title,
            category_id(metadata.category_id.as_deref())?,
            metadata.attributes,
        )?;
        let guard = guard::<_, Base>(&self.resolver, caller, Organization).await?;
        self.catalog
            .process(UpdateMetadata {
                guard,
                info_hash,
                metadata,
            })
            .await?;
        Ok(Response::new(pb::UpdateTorrentMetadataResponse {}))
    }

    #[tracing::instrument(name = "grpc:TorrentService.AddTorrent", skip_all, err, fields(identity = tracing::field::Empty))]
    async fn add_torrent(
        &self,
        request: Request<pb::AddTorrentRequest>,
    ) -> Result<Response<pb::AddTorrentResponse>, Status> {
        let caller = base::rpc::caller(&request)?;
        let request = request.into_inner();
        let source = request.source.ok_or(Error::InvalidInput)?;
        let source = TorrentSource::try_from(source).map_err(crate::error::Error::from)?;
        let options = request.options.unwrap_or_default().into();

        // Which rule the caller must satisfy depends on where the torrent
        // comes from.
        let arbitrary = match source {
            TorrentSource::Url(url) => {
                let url = Url::parse(&url).map_err(|_| Error::InvalidInput)?;
                match self.sources.process(Classify { url }).await? {
                    Classified::Known(url) => {
                        let guard =
                            guard::<_, AddKnownRule>(&self.resolver, caller, Organization).await?;
                        self.torrents
                            .process(AddKnown {
                                guard,
                                url,
                                options,
                            })
                            .await?;
                        return Ok(Response::new(pb::AddTorrentResponse {}));
                    }
                    Classified::Arbitrary(url) => TorrentSource::Url(url.into()),
                }
            }
            file @ TorrentSource::File { .. } => file,
        };
        let guard = guard::<_, AddArbitraryRule>(&self.resolver, caller, Organization).await?;
        self.torrents
            .process(AddArbitrary {
                guard,
                source: arbitrary,
                options,
            })
            .await?;
        Ok(Response::new(pb::AddTorrentResponse {}))
    }

    #[tracing::instrument(name = "grpc:TorrentService.ManageTorrents", skip_all, err, fields(identity = tracing::field::Empty))]
    async fn manage_torrents(
        &self,
        request: Request<pb::ManageTorrentsRequest>,
    ) -> Result<Response<pb::ManageTorrentsResponse>, Status> {
        let caller = base::rpc::caller(&request)?;
        let action = request.into_inner().action.ok_or(Error::InvalidInput)?;
        let action = ManageAction::try_from(action).map_err(crate::error::Error::from)?;
        let guard = guard::<_, Manage>(&self.resolver, caller, Organization).await?;
        self.torrents
            .process(ManageTorrents { guard, action })
            .await?;
        Ok(Response::new(pb::ManageTorrentsResponse {}))
    }
}
