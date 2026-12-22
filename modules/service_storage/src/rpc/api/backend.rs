//! `app.service_storage.api.BackendService`.

use crate::services::ManageRule;
use crate::services::backend::{BackendService, BackendView, GetBackend, SetBackend};
use app_protobuf::service_storage::api as pb;
use app_protobuf::service_storage::api::backend_service_server::BackendService as BackendApi;
use base::Error;
use base::rpc::guard;
use kanau::processor::Processor;
use membership::services::resolver::PermissionResolver;
use rebac::Organization;
use tonic::{Request, Response, Status};
use url::Url;

/// The bucket's settings over gRPC.
#[derive(Clone)]
pub struct BackendRpc {
    backend: BackendService,
    resolver: PermissionResolver,
}

impl BackendRpc {
    pub const fn new(backend: BackendService, resolver: PermissionResolver) -> Self {
        Self { backend, resolver }
    }
}

fn backend(view: BackendView) -> pb::Backend {
    pb::Backend {
        configured: view.configured,
        endpoint: view.endpoint,
        region: view.region,
        bucket: view.bucket,
        path_style: view.path_style,
        access_key_id: view.access_key_id,
    }
}

#[tonic::async_trait]
impl BackendApi for BackendRpc {
    #[tracing::instrument(name = "grpc:BackendService.GetBackend", skip_all, err, fields(identity = tracing::field::Empty))]
    async fn get_backend(
        &self,
        request: Request<pb::GetBackendRequest>,
    ) -> Result<Response<pb::Backend>, Status> {
        let caller = base::rpc::caller(&request)?;
        let guard = guard::<_, ManageRule>(&self.resolver, caller, Organization).await?;
        let view = self.backend.process(GetBackend { guard }).await?;
        Ok(Response::new(backend(view)))
    }

    #[tracing::instrument(name = "grpc:BackendService.SetBackend", skip_all, err, fields(identity = tracing::field::Empty))]
    async fn set_backend(
        &self,
        request: Request<pb::SetBackendRequest>,
    ) -> Result<Response<pb::Backend>, Status> {
        let caller = base::rpc::caller(&request)?;
        let body = request.into_inner();
        let endpoint = Url::parse(body.endpoint.trim()).map_err(|_| Error::InvalidInput)?;
        let guard = guard::<_, ManageRule>(&self.resolver, caller, Organization).await?;
        let view = self
            .backend
            .process(SetBackend {
                guard,
                endpoint,
                region: body.region,
                bucket: body.bucket,
                path_style: body.path_style,
                access_key_id: body.access_key_id,
                secret_access_key: body.secret_access_key,
            })
            .await?;
        Ok(Response::new(backend(view)))
    }
}
