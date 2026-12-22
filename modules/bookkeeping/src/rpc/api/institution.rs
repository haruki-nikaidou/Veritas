//! `app.bookkeeping.api.InstitutionService`.

use super::convert::institution;
use crate::entities::db::institution::InstitutionId;
use crate::services::institution::{
    CreateInstitution, DeleteInstitution, InstitutionService, ListInstitutions, UpdateInstitution,
};
use crate::services::{reach, widest_reach};
use app_protobuf::bookkeeping::api as pb;
use app_protobuf::bookkeeping::api::institution_service_server::InstitutionService as InstitutionApi;
use base::rpc::convert::uuid;
use kanau::processor::Processor;
use membership::services::resolver::PermissionResolver;
use tonic::{Request, Response, Status};

/// The institutions over gRPC.
#[derive(Clone)]
pub struct InstitutionRpc {
    institutions: InstitutionService,
    resolver: PermissionResolver,
}

impl InstitutionRpc {
    pub const fn new(institutions: InstitutionService, resolver: PermissionResolver) -> Self {
        Self {
            institutions,
            resolver,
        }
    }
}

#[tonic::async_trait]
impl InstitutionApi for InstitutionRpc {
    #[tracing::instrument(name = "grpc:InstitutionService.ListInstitutions", skip_all, err, fields(identity = tracing::field::Empty))]
    async fn list_institutions(
        &self,
        request: Request<pb::ListInstitutionsRequest>,
    ) -> Result<Response<pb::ListInstitutionsResponse>, Status> {
        let caller = base::rpc::caller(&request)?;
        let reach = reach(&self.resolver, caller, request.get_ref().all).await?;
        let views = self
            .institutions
            .process(ListInstitutions { reach })
            .await?;
        Ok(Response::new(pb::ListInstitutionsResponse {
            institutions: views.into_iter().map(institution).collect(),
        }))
    }

    #[tracing::instrument(name = "grpc:InstitutionService.CreateInstitution", skip_all, err, fields(identity = tracing::field::Empty))]
    async fn create_institution(
        &self,
        request: Request<pb::CreateInstitutionRequest>,
    ) -> Result<Response<pb::Institution>, Status> {
        let caller = base::rpc::caller(&request)?;
        let body = request.into_inner();
        let reach = widest_reach(&self.resolver, caller).await?;
        let view = self
            .institutions
            .process(CreateInstitution {
                reach,
                owner: body.owner_username.filter(|name| !name.trim().is_empty()),
                name: body.name,
            })
            .await?;
        Ok(Response::new(institution(view)))
    }

    #[tracing::instrument(name = "grpc:InstitutionService.UpdateInstitution", skip_all, err, fields(identity = tracing::field::Empty))]
    async fn update_institution(
        &self,
        request: Request<pb::UpdateInstitutionRequest>,
    ) -> Result<Response<pb::Institution>, Status> {
        let caller = base::rpc::caller(&request)?;
        let body = request.into_inner();
        let id = InstitutionId(uuid(&body.id)?);
        let reach = widest_reach(&self.resolver, caller).await?;
        let view = self
            .institutions
            .process(UpdateInstitution {
                reach,
                id,
                name: body.name,
            })
            .await?;
        Ok(Response::new(institution(view)))
    }

    #[tracing::instrument(name = "grpc:InstitutionService.DeleteInstitution", skip_all, err, fields(identity = tracing::field::Empty))]
    async fn delete_institution(
        &self,
        request: Request<pb::DeleteInstitutionRequest>,
    ) -> Result<Response<pb::DeleteInstitutionResponse>, Status> {
        let caller = base::rpc::caller(&request)?;
        let id = InstitutionId(uuid(&request.get_ref().id)?);
        let reach = widest_reach(&self.resolver, caller).await?;
        self.institutions
            .process(DeleteInstitution { reach, id })
            .await?;
        Ok(Response::new(pb::DeleteInstitutionResponse {}))
    }
}
