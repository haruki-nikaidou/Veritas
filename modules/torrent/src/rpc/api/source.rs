//! `app.torrent.api.SourceService`.

use crate::services::source::{GetSources, SetSources, SourceHosts, SourceService};
use crate::services::{Base, Manage};
use app_protobuf::torrent::api as pb;
use app_protobuf::torrent::api::source_service_server::SourceService as SourceApi;
use base::rpc::guard;
use kanau::processor::Processor;
use membership::services::resolver::PermissionResolver;
use rebac::Organization;
use tonic::{Request, Response, Status};

/// The known sources over gRPC.
#[derive(Clone)]
pub struct SourceRpc {
    sources: SourceService,
    resolver: PermissionResolver,
}

impl SourceRpc {
    pub const fn new(sources: SourceService, resolver: PermissionResolver) -> Self {
        Self { sources, resolver }
    }
}

#[tonic::async_trait]
impl SourceApi for SourceRpc {
    #[tracing::instrument(name = "grpc:SourceService.GetKnownSources", skip_all, err, fields(identity = tracing::field::Empty))]
    async fn get_known_sources(
        &self,
        request: Request<pb::GetKnownSourcesRequest>,
    ) -> Result<Response<pb::GetKnownSourcesResponse>, Status> {
        let caller = base::rpc::caller(&request)?;
        let guard = guard::<_, Base>(&self.resolver, caller, Organization).await?;
        let hosts = self.sources.process(GetSources { guard }).await?;
        Ok(Response::new(pb::GetKnownSourcesResponse { hosts }))
    }

    #[tracing::instrument(name = "grpc:SourceService.SetKnownSources", skip_all, err, fields(identity = tracing::field::Empty))]
    async fn set_known_sources(
        &self,
        request: Request<pb::SetKnownSourcesRequest>,
    ) -> Result<Response<pb::SetKnownSourcesResponse>, Status> {
        let caller = base::rpc::caller(&request)?;
        let hosts = SourceHosts::parse(request.into_inner().hosts)?;
        let guard = guard::<_, Manage>(&self.resolver, caller, Organization).await?;
        self.sources.process(SetSources { guard, hosts }).await?;
        Ok(Response::new(pb::SetKnownSourcesResponse {}))
    }
}
