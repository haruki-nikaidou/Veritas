//! `app.stream.api.MetadataService`: the titles' metadata at AniDB and TMDB,
//! and the settings of both.

use super::convert::{title, wire_year};
use crate::entities::db::title::{MatchState, TitleId};
use crate::entities::db::title_source::Provider;
use crate::services::Manage;
use crate::services::metadata::settings::{GetMetadataApi, MetadataApiView, SetMetadataApi};
use crate::services::metadata::{
    Candidate, GetTitleMatch, LinkTitle, ListWaiting, MetadataService, RequeueTitle,
    SearchMetadata, TitleMatch, UnlinkTitle,
};
use app_protobuf::stream::api as pb;
use app_protobuf::stream::api::metadata_service_server::MetadataService as MetadataApi;
use base::rpc::convert::{timestamp, uuid};
use base::rpc::guard;
use kanau::processor::Processor;
use membership::services::resolver::PermissionResolver;
use rebac::Organization;
use tonic::{Request, Response, Status};

/// The titles' metadata over gRPC.
#[derive(Clone)]
pub struct MetadataRpc {
    metadata: MetadataService,
    resolver: PermissionResolver,
}

impl MetadataRpc {
    pub const fn new(metadata: MetadataService, resolver: PermissionResolver) -> Self {
        Self { metadata, resolver }
    }
}

fn api(view: MetadataApiView) -> pb::MetadataApi {
    pb::MetadataApi {
        anidb_client: view.anidb_client,
        anidb_client_version: view.anidb_client_version,
        anidb_titles_loaded_at: view.anidb_titles_loaded_at.map(timestamp),
        tmdb_configured: view.tmdb_configured,
        language: view.language,
    }
}

const fn match_state(state: MatchState) -> pb::MatchState {
    match state {
        MatchState::Pending => pb::MatchState::Pending,
        MatchState::Matched => pb::MatchState::Matched,
        MatchState::Unmatched => pb::MatchState::Unmatched,
        MatchState::Manual => pb::MatchState::Manual,
    }
}

const fn wire_provider(provider: Provider) -> pb::MetadataProvider {
    match provider {
        Provider::Anidb => pb::MetadataProvider::Anidb,
        Provider::Tmdb => pb::MetadataProvider::Tmdb,
    }
}

/// The provider on the wire; `InvalidInput` for none.
fn provider(provider: pb::MetadataProvider) -> Result<Provider, base::Error> {
    match provider {
        pb::MetadataProvider::Unspecified => Err(base::Error::InvalidInput),
        pb::MetadataProvider::Anidb => Ok(Provider::Anidb),
        pb::MetadataProvider::Tmdb => Ok(Provider::Tmdb),
    }
}

fn title_match(found: TitleMatch) -> pb::TitleMatch {
    let state = match_state(found.state).into();
    match found.source {
        Some(source) => pb::TitleMatch {
            state,
            provider: wire_provider(source.provider).into(),
            reference: source.reference,
            suggested_category: source.suggested_category,
            suggested_tags: source.suggested_tags,
        },
        None => pb::TitleMatch {
            state,
            ..Default::default()
        },
    }
}

fn candidate(found: Candidate) -> pb::Candidate {
    pb::Candidate {
        reference: found.reference,
        name: found.name,
        original_name: found.original_name,
        year: wire_year(found.year),
        kind: found.kind.to_owned(),
    }
}

#[tonic::async_trait]
impl MetadataApi for MetadataRpc {
    #[tracing::instrument(name = "grpc:MetadataService.GetMetadataApi", skip_all, err, fields(identity = tracing::field::Empty))]
    async fn get_metadata_api(
        &self,
        request: Request<pb::GetMetadataApiRequest>,
    ) -> Result<Response<pb::MetadataApi>, Status> {
        let caller = base::rpc::caller(&request)?;
        let guard = guard::<_, Manage>(&self.resolver, caller, Organization).await?;
        let view = self.metadata.process(GetMetadataApi { guard }).await?;
        Ok(Response::new(api(view)))
    }

    #[tracing::instrument(name = "grpc:MetadataService.SetMetadataApi", skip_all, err, fields(identity = tracing::field::Empty))]
    async fn set_metadata_api(
        &self,
        request: Request<pb::SetMetadataApiRequest>,
    ) -> Result<Response<pb::MetadataApi>, Status> {
        let caller = base::rpc::caller(&request)?;
        let request = request.into_inner();
        let guard = guard::<_, Manage>(&self.resolver, caller, Organization).await?;
        let view = self
            .metadata
            .process(SetMetadataApi {
                guard,
                anidb_client: request.anidb_client,
                anidb_client_version: request.anidb_client_version,
                tmdb_enabled: request.tmdb_enabled,
                tmdb_token: request.tmdb_token,
                language: request.language,
            })
            .await?;
        Ok(Response::new(api(view)))
    }

    #[tracing::instrument(name = "grpc:MetadataService.ListWaiting", skip_all, err, fields(identity = tracing::field::Empty))]
    async fn list_waiting(
        &self,
        request: Request<pb::ListWaitingRequest>,
    ) -> Result<Response<pb::ListWaitingResponse>, Status> {
        let caller = base::rpc::caller(&request)?;
        let guard = guard::<_, Manage>(&self.resolver, caller, Organization).await?;
        let titles = self.metadata.process(ListWaiting { guard }).await?;
        Ok(Response::new(pb::ListWaitingResponse {
            titles: titles
                .into_iter()
                .map(|waiting| pb::WaitingTitle {
                    state: match_state(waiting.match_state).into(),
                    title: Some(title(waiting)),
                })
                .collect(),
        }))
    }

    #[tracing::instrument(name = "grpc:MetadataService.GetTitleMatch", skip_all, err, fields(identity = tracing::field::Empty))]
    async fn get_title_match(
        &self,
        request: Request<pb::TitleMatchRequest>,
    ) -> Result<Response<pb::TitleMatch>, Status> {
        let caller = base::rpc::caller(&request)?;
        let title = TitleId(uuid(&request.get_ref().title_id)?);
        let guard = guard::<_, Manage>(&self.resolver, caller, Organization).await?;
        let found = self
            .metadata
            .process(GetTitleMatch { guard, title })
            .await?;
        Ok(Response::new(title_match(found)))
    }

    #[tracing::instrument(name = "grpc:MetadataService.SearchMetadata", skip_all, err, fields(identity = tracing::field::Empty))]
    async fn search_metadata(
        &self,
        request: Request<pb::SearchMetadataRequest>,
    ) -> Result<Response<pb::SearchMetadataResponse>, Status> {
        let caller = base::rpc::caller(&request)?;
        let request = request.into_inner();
        let provider = provider(request.provider())?;
        let guard = guard::<_, Manage>(&self.resolver, caller, Organization).await?;
        let found = self
            .metadata
            .process(SearchMetadata {
                guard,
                provider,
                query: request.query,
            })
            .await?;
        Ok(Response::new(pb::SearchMetadataResponse {
            candidates: found.into_iter().map(candidate).collect(),
        }))
    }

    #[tracing::instrument(name = "grpc:MetadataService.LinkTitle", skip_all, err, fields(identity = tracing::field::Empty))]
    async fn link_title(
        &self,
        request: Request<pb::LinkTitleRequest>,
    ) -> Result<Response<pb::TitleMatch>, Status> {
        let caller = base::rpc::caller(&request)?;
        let request = request.into_inner();
        let title = TitleId(uuid(&request.title_id)?);
        let provider = provider(request.provider())?;
        let guard = guard::<_, Manage>(&self.resolver, caller, Organization).await?;
        let linked = self
            .metadata
            .process(LinkTitle {
                guard,
                title,
                provider,
                reference: request.reference,
            })
            .await?;
        Ok(Response::new(title_match(linked)))
    }

    #[tracing::instrument(name = "grpc:MetadataService.UnlinkTitle", skip_all, err, fields(identity = tracing::field::Empty))]
    async fn unlink_title(
        &self,
        request: Request<pb::TitleMatchRequest>,
    ) -> Result<Response<pb::TitleMatch>, Status> {
        let caller = base::rpc::caller(&request)?;
        let title = TitleId(uuid(&request.get_ref().title_id)?);
        let guard = guard::<_, Manage>(&self.resolver, caller, Organization).await?;
        let unlinked = self.metadata.process(UnlinkTitle { guard, title }).await?;
        Ok(Response::new(title_match(unlinked)))
    }

    #[tracing::instrument(name = "grpc:MetadataService.RequeueTitle", skip_all, err, fields(identity = tracing::field::Empty))]
    async fn requeue_title(
        &self,
        request: Request<pb::TitleMatchRequest>,
    ) -> Result<Response<pb::TitleMatch>, Status> {
        let caller = base::rpc::caller(&request)?;
        let title = TitleId(uuid(&request.get_ref().title_id)?);
        let guard = guard::<_, Manage>(&self.resolver, caller, Organization).await?;
        let queued = self.metadata.process(RequeueTitle { guard, title }).await?;
        Ok(Response::new(title_match(queued)))
    }
}
