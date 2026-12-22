//! `app.home_agent.api.SearchService`: every call takes `ai_agent.manage`.

use crate::entities::db::search_backend::SearchProvider;
use crate::services::ManageRule;
use crate::services::web::{
    DeleteSearchBackend, GetSearchBackend, SearchBackendView, SetSearchBackend, WebService,
};
use app_protobuf::home_agent::api as pb;
use app_protobuf::home_agent::api::search_service_server::SearchService as SearchApi;
use base::rpc::guard;
use kanau::processor::Processor;
use membership::services::resolver::PermissionResolver;
use rebac::Organization;
use tonic::{Request, Response, Status};
use url::Url;

/// The search backend over gRPC.
#[derive(Clone)]
pub struct SearchRpc {
    web: WebService,
    resolver: PermissionResolver,
}

impl SearchRpc {
    pub const fn new(web: WebService, resolver: PermissionResolver) -> Self {
        Self { web, resolver }
    }
}

fn backend(view: SearchBackendView) -> pb::SearchBackend {
    let provider = match view.provider {
        None => pb::SearchProvider::Unspecified,
        Some(SearchProvider::Searxng) => pb::SearchProvider::Searxng,
        Some(SearchProvider::Brave) => pb::SearchProvider::Brave,
    };
    pb::SearchBackend {
        configured: view.configured,
        provider: provider.into(),
        base_url: view.base_url,
        has_api_key: view.has_api_key,
    }
}

#[tonic::async_trait]
impl SearchApi for SearchRpc {
    #[tracing::instrument(name = "grpc:SearchService.GetSearchBackend", skip_all, err, fields(identity = tracing::field::Empty))]
    async fn get_search_backend(
        &self,
        request: Request<pb::GetSearchBackendRequest>,
    ) -> Result<Response<pb::SearchBackend>, Status> {
        let caller = base::rpc::caller(&request)?;
        let guard = guard::<_, ManageRule>(&self.resolver, caller, Organization).await?;
        let view = self.web.process(GetSearchBackend { guard }).await?;
        Ok(Response::new(backend(view)))
    }

    #[tracing::instrument(name = "grpc:SearchService.SetSearchBackend", skip_all, err, fields(identity = tracing::field::Empty))]
    async fn set_search_backend(
        &self,
        request: Request<pb::SetSearchBackendRequest>,
    ) -> Result<Response<pb::SearchBackend>, Status> {
        let caller = base::rpc::caller(&request)?;
        let body = request.into_inner();
        let provider = match pb::SearchProvider::try_from(body.provider) {
            Ok(pb::SearchProvider::Searxng) => SearchProvider::Searxng,
            Ok(pb::SearchProvider::Brave) => SearchProvider::Brave,
            _ => return Err(base::Error::InvalidInput.into()),
        };
        let base_url = match body.base_url.as_deref().map(str::trim) {
            Some(text) if !text.is_empty() => {
                Some(Url::parse(text).map_err(|_| base::Error::InvalidInput)?)
            }
            _ => None,
        };
        let guard = guard::<_, ManageRule>(&self.resolver, caller, Organization).await?;
        let view = self
            .web
            .process(SetSearchBackend {
                guard,
                provider,
                base_url,
                api_key: body.api_key,
            })
            .await?;
        Ok(Response::new(backend(view)))
    }

    #[tracing::instrument(name = "grpc:SearchService.DeleteSearchBackend", skip_all, err, fields(identity = tracing::field::Empty))]
    async fn delete_search_backend(
        &self,
        request: Request<pb::DeleteSearchBackendRequest>,
    ) -> Result<Response<pb::SearchBackend>, Status> {
        let caller = base::rpc::caller(&request)?;
        let guard = guard::<_, ManageRule>(&self.resolver, caller, Organization).await?;
        let view = self.web.process(DeleteSearchBackend { guard }).await?;
        Ok(Response::new(backend(view)))
    }
}
