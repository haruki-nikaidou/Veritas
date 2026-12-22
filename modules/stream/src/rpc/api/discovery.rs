//! `app.stream.api.DiscoveryService`: what a member may want to watch, what
//! they watched, and searching the library.

use super::convert::{thumbnail_id, title};
use crate::services::Base;
use crate::services::discovery::{
    ContinueItem, DiscoveryService, Explore, History, HistoryEntry, SearchTitles,
};
use app_protobuf::stream::api as pb;
use app_protobuf::stream::api::discovery_service_server::DiscoveryService as DiscoveryApi;
use base::rpc::convert::timestamp;
use base::rpc::guard;
use kanau::processor::Processor;
use membership::services::resolver::PermissionResolver;
use rebac::Organization;
use tonic::{Request, Response, Status};

/// Discovery over gRPC.
#[derive(Clone)]
pub struct DiscoveryRpc {
    discovery: DiscoveryService,
    resolver: PermissionResolver,
}

impl DiscoveryRpc {
    pub const fn new(discovery: DiscoveryService, resolver: PermissionResolver) -> Self {
        Self {
            discovery,
            resolver,
        }
    }
}

fn continues(item: ContinueItem) -> pb::Continue {
    pb::Continue {
        title: Some(title(item.title)),
        episode_id: item.episode.0.to_string(),
        episode_number: u32::try_from(item.number).unwrap_or(0),
        episode_name: item.name,
        position_ms: item.position_ms,
        duration_ms: item.duration_ms,
        thumbnail_id: thumbnail_id(item.thumbnail),
    }
}

fn history_entry(entry: HistoryEntry) -> pb::HistoryEntry {
    pb::HistoryEntry {
        title: Some(title(entry.title)),
        episode_id: entry.episode.0.to_string(),
        episode_number: u32::try_from(entry.number).unwrap_or(0),
        episode_name: entry.name,
        episodes_watched: u32::try_from(entry.episodes_watched).unwrap_or(0),
        watched_at: Some(timestamp(entry.watched_at)),
    }
}

#[tonic::async_trait]
impl DiscoveryApi for DiscoveryRpc {
    #[tracing::instrument(name = "grpc:DiscoveryService.GetExplore", skip_all, err, fields(identity = tracing::field::Empty))]
    async fn get_explore(
        &self,
        request: Request<pb::GetExploreRequest>,
    ) -> Result<Response<pb::Explore>, Status> {
        let caller = base::rpc::caller(&request)?;
        let guard = guard::<_, Base>(&self.resolver, caller, Organization).await?;
        let overview = self.discovery.process(Explore { guard }).await?;
        Ok(Response::new(pb::Explore {
            continue_watching: overview
                .continue_watching
                .into_iter()
                .map(continues)
                .collect(),
            just_added: overview.just_added.into_iter().map(title).collect(),
            similar: overview.similar.into_iter().map(title).collect(),
        }))
    }

    #[tracing::instrument(name = "grpc:DiscoveryService.ListHistory", skip_all, err, fields(identity = tracing::field::Empty))]
    async fn list_history(
        &self,
        request: Request<pb::ListHistoryRequest>,
    ) -> Result<Response<pb::ListHistoryResponse>, Status> {
        let caller = base::rpc::caller(&request)?;
        let guard = guard::<_, Base>(&self.resolver, caller, Organization).await?;
        let entries = self.discovery.process(History { guard }).await?;
        Ok(Response::new(pb::ListHistoryResponse {
            entries: entries.into_iter().map(history_entry).collect(),
        }))
    }

    #[tracing::instrument(name = "grpc:DiscoveryService.SearchTitles", skip_all, err, fields(identity = tracing::field::Empty))]
    async fn search_titles(
        &self,
        request: Request<pb::SearchTitlesRequest>,
    ) -> Result<Response<pb::SearchTitlesResponse>, Status> {
        let caller = base::rpc::caller(&request)?;
        let query = request.into_inner().query;
        let guard = guard::<_, Base>(&self.resolver, caller, Organization).await?;
        let titles = self
            .discovery
            .process(SearchTitles { guard, query })
            .await?;
        Ok(Response::new(pb::SearchTitlesResponse {
            titles: titles.into_iter().map(title).collect(),
        }))
    }
}
