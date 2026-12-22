//! `app.service_storage.api.QuotaService`.

use super::{amount, wire};
use crate::services::quota::{
    ClearMemberLimit, GetDefaultLimit, GetUsageSummary, ListMemberUsage, MemberRef,
    MemberUsageView, QuotaService, SetDefaultLimit, SetMemberLimit,
};
use crate::services::{ManageRule, OwnUsageRule};
use app_protobuf::service_storage::api as pb;
use app_protobuf::service_storage::api::quota_service_server::QuotaService as QuotaApi;
use base::Error;
use base::rpc::convert::uuid;
use base::rpc::guard;
use kanau::processor::Processor;
use membership::entities::db::member::MemberId;
use membership::services::access::MemberObject;
use membership::services::resolver::PermissionResolver;
use rebac::{Organization, Subject};
use tonic::{Request, Response, Status};

/// Storage limits and usage over gRPC.
#[derive(Clone)]
pub struct QuotaRpc {
    quota: QuotaService,
    resolver: PermissionResolver,
}

impl QuotaRpc {
    pub const fn new(quota: QuotaService, resolver: PermissionResolver) -> Self {
        Self { quota, resolver }
    }
}

fn member_usage(view: MemberUsageView) -> pb::MemberUsage {
    pb::MemberUsage {
        member_id: view.member.0.to_string(),
        username: view.username,
        display_name: view.display_name,
        limit_bytes: wire(view.limit_bytes),
        limit_overridden: view.limit_overridden,
        used_bytes: wire(view.used_bytes),
    }
}

#[tonic::async_trait]
impl QuotaApi for QuotaRpc {
    #[tracing::instrument(name = "grpc:QuotaService.GetUsageSummary", skip_all, err, fields(identity = tracing::field::Empty))]
    async fn get_usage_summary(
        &self,
        request: Request<pb::GetUsageSummaryRequest>,
    ) -> Result<Response<pb::UsageSummary>, Status> {
        let caller = base::rpc::caller(&request)?;
        let Subject::Member(member) = caller.subject() else {
            return Err(Error::InvalidInput.into());
        };
        let guard =
            guard::<_, OwnUsageRule>(&self.resolver, caller, MemberObject(MemberId(member)))
                .await?;
        let summary = self.quota.process(GetUsageSummary { guard }).await?;
        Ok(Response::new(pb::UsageSummary {
            member_id: summary.member.0.to_string(),
            limit_bytes: wire(summary.limit_bytes),
            limit_overridden: summary.limit_overridden,
            used_bytes: wire(summary.used_bytes),
            scopes: summary
                .scopes
                .into_iter()
                .map(|scope| pb::ScopeUsage {
                    scope: scope.scope,
                    bytes: wire(scope.bytes),
                    objects: wire(scope.objects),
                })
                .collect(),
        }))
    }

    #[tracing::instrument(name = "grpc:QuotaService.GetDefaultLimit", skip_all, err, fields(identity = tracing::field::Empty))]
    async fn get_default_limit(
        &self,
        request: Request<pb::GetDefaultLimitRequest>,
    ) -> Result<Response<pb::DefaultLimit>, Status> {
        let caller = base::rpc::caller(&request)?;
        let guard = guard::<_, ManageRule>(&self.resolver, caller, Organization).await?;
        let limit = self.quota.process(GetDefaultLimit { guard }).await?;
        Ok(Response::new(pb::DefaultLimit {
            limit_bytes: wire(limit),
        }))
    }

    #[tracing::instrument(name = "grpc:QuotaService.SetDefaultLimit", skip_all, err, fields(identity = tracing::field::Empty))]
    async fn set_default_limit(
        &self,
        request: Request<pb::DefaultLimit>,
    ) -> Result<Response<pb::DefaultLimit>, Status> {
        let caller = base::rpc::caller(&request)?;
        let limit_bytes = amount(request.get_ref().limit_bytes)?;
        let guard = guard::<_, ManageRule>(&self.resolver, caller, Organization).await?;
        let limit = self
            .quota
            .process(SetDefaultLimit { guard, limit_bytes })
            .await?;
        Ok(Response::new(pb::DefaultLimit {
            limit_bytes: wire(limit),
        }))
    }

    #[tracing::instrument(name = "grpc:QuotaService.ListMemberUsage", skip_all, err, fields(identity = tracing::field::Empty))]
    async fn list_member_usage(
        &self,
        request: Request<pb::ListMemberUsageRequest>,
    ) -> Result<Response<pb::ListMemberUsageResponse>, Status> {
        let caller = base::rpc::caller(&request)?;
        let guard = guard::<_, ManageRule>(&self.resolver, caller, Organization).await?;
        let members = self.quota.process(ListMemberUsage { guard }).await?;
        Ok(Response::new(pb::ListMemberUsageResponse {
            members: members.into_iter().map(member_usage).collect(),
        }))
    }

    #[tracing::instrument(name = "grpc:QuotaService.SetMemberLimit", skip_all, err, fields(identity = tracing::field::Empty))]
    async fn set_member_limit(
        &self,
        request: Request<pb::SetMemberLimitRequest>,
    ) -> Result<Response<pb::MemberUsage>, Status> {
        let caller = base::rpc::caller(&request)?;
        let body = request.into_inner();
        let member = match body.member {
            Some(pb::set_member_limit_request::Member::MemberId(id)) => {
                MemberRef::Id(MemberId(uuid(&id)?))
            }
            Some(pb::set_member_limit_request::Member::Username(username))
                if !username.trim().is_empty() =>
            {
                MemberRef::Username(username.trim().to_owned())
            }
            _ => return Err(Error::InvalidInput.into()),
        };
        let limit_bytes = amount(body.limit_bytes)?;
        let guard = guard::<_, ManageRule>(&self.resolver, caller, Organization).await?;
        let view = self
            .quota
            .process(SetMemberLimit {
                guard,
                member,
                limit_bytes,
            })
            .await?;
        Ok(Response::new(member_usage(view)))
    }

    #[tracing::instrument(name = "grpc:QuotaService.ClearMemberLimit", skip_all, err, fields(identity = tracing::field::Empty))]
    async fn clear_member_limit(
        &self,
        request: Request<pb::ClearMemberLimitRequest>,
    ) -> Result<Response<pb::MemberUsage>, Status> {
        let caller = base::rpc::caller(&request)?;
        let member = MemberId(uuid(&request.get_ref().member_id)?);
        let guard = guard::<_, ManageRule>(&self.resolver, caller, Organization).await?;
        let view = self
            .quota
            .process(ClearMemberLimit { guard, member })
            .await?;
        Ok(Response::new(member_usage(view)))
    }
}
