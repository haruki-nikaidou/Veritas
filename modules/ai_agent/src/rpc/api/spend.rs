//! `app.ai_agent.api.SpendService`.

use super::{amount, wire};
use crate::entities::db::usage::{ModelUsageRow, UsageHourlyEntity};
use crate::services::spend::{
    ClearMemberBudget, GetDefaultBudget, GetUsageSummary, ListHourlyUsage, ListMemberSpend,
    MemberRef, MemberSpendView, SetDefaultBudget, SetMemberBudget, SpendService,
};
use crate::services::{OwnUsageRule, SpendRule};
use app_protobuf::ai_agent::api as pb;
use app_protobuf::ai_agent::api::spend_service_server::SpendService as SpendApi;
use base::Error;
use base::rpc::convert::{primitive, timestamp, uuid};
use base::rpc::guard;
use kanau::processor::Processor;
use membership::entities::db::member::MemberId;
use membership::services::access::MemberObject;
use membership::services::resolver::PermissionResolver;
use rebac::{Caller, Organization, Subject};
use tonic::{Request, Response, Status};

/// Budgets and usage over gRPC.
#[derive(Clone)]
pub struct SpendRpc {
    spend: SpendService,
    resolver: PermissionResolver,
}

impl SpendRpc {
    pub const fn new(spend: SpendService, resolver: PermissionResolver) -> Self {
        Self { spend, resolver }
    }
}

/// The member `id` names, or else the caller; `InvalidInput` for a
/// service account asking about itself.
fn member_of(caller: &Caller, id: Option<&str>) -> Result<MemberId, Error> {
    match id {
        Some(id) if !id.is_empty() => Ok(MemberId(uuid(id)?)),
        _ => match caller.subject() {
            Subject::Member(id) => Ok(MemberId(id)),
            Subject::ServiceAccount(_) => Err(Error::InvalidInput),
        },
    }
}

fn model_usage(row: ModelUsageRow) -> pb::ModelUsage {
    pb::ModelUsage {
        provider: row.provider,
        model: row.model,
        requests: row.requests,
        input_tokens: row.input_tokens,
        cached_input_tokens: row.cached_input_tokens,
        cache_creation_input_tokens: row.cache_creation_input_tokens,
        output_tokens: row.output_tokens,
        reasoning_tokens: row.reasoning_tokens,
        cost_nano_usd: row.cost_nano_usd,
    }
}

fn hourly_usage(row: UsageHourlyEntity) -> pb::HourlyUsage {
    pb::HourlyUsage {
        hour: Some(timestamp(row.hour)),
        usage: Some(model_usage(ModelUsageRow {
            provider: row.provider,
            model: row.model,
            requests: row.requests,
            input_tokens: row.input_tokens,
            cached_input_tokens: row.cached_input_tokens,
            cache_creation_input_tokens: row.cache_creation_input_tokens,
            output_tokens: row.output_tokens,
            reasoning_tokens: row.reasoning_tokens,
            cost_nano_usd: row.cost_nano_usd,
        })),
    }
}

fn member_spend(view: MemberSpendView) -> pb::MemberSpend {
    pb::MemberSpend {
        member_id: view.member.0.to_string(),
        username: view.username,
        display_name: view.display_name,
        budget_micro_usd: wire(view.budget_micro_usd),
        budget_overridden: view.budget_overridden,
        spent_nano_usd: wire(view.spent_nano_usd),
    }
}

#[tonic::async_trait]
impl SpendApi for SpendRpc {
    #[tracing::instrument(name = "grpc:SpendService.GetUsageSummary", skip_all, err, fields(identity = tracing::field::Empty))]
    async fn get_usage_summary(
        &self,
        request: Request<pb::GetUsageSummaryRequest>,
    ) -> Result<Response<pb::UsageSummary>, Status> {
        let caller = base::rpc::caller(&request)?;
        let member = member_of(&caller, request.get_ref().member_id.as_deref())?;
        let guard = guard::<_, OwnUsageRule>(&self.resolver, caller, MemberObject(member)).await?;
        let summary = self.spend.process(GetUsageSummary { guard }).await?;
        Ok(Response::new(pb::UsageSummary {
            member_id: summary.member.0.to_string(),
            period_start: Some(timestamp(summary.period_start)),
            budget_micro_usd: wire(summary.budget_micro_usd),
            budget_overridden: summary.budget_overridden,
            spent_nano_usd: wire(summary.spent_nano_usd),
            models: summary.models.into_iter().map(model_usage).collect(),
        }))
    }

    #[tracing::instrument(name = "grpc:SpendService.ListHourlyUsage", skip_all, err, fields(identity = tracing::field::Empty))]
    async fn list_hourly_usage(
        &self,
        request: Request<pb::ListHourlyUsageRequest>,
    ) -> Result<Response<pb::ListHourlyUsageResponse>, Status> {
        let caller = base::rpc::caller(&request)?;
        let body = request.get_ref();
        let member = member_of(&caller, body.member_id.as_deref())?;
        let from = primitive(body.from.as_ref().ok_or(Error::InvalidInput)?)?;
        let to = primitive(body.to.as_ref().ok_or(Error::InvalidInput)?)?;
        let guard = guard::<_, OwnUsageRule>(&self.resolver, caller, MemberObject(member)).await?;
        let rows = self
            .spend
            .process(ListHourlyUsage { guard, from, to })
            .await?;
        Ok(Response::new(pb::ListHourlyUsageResponse {
            hours: rows.into_iter().map(hourly_usage).collect(),
        }))
    }

    #[tracing::instrument(name = "grpc:SpendService.GetDefaultBudget", skip_all, err, fields(identity = tracing::field::Empty))]
    async fn get_default_budget(
        &self,
        request: Request<pb::GetDefaultBudgetRequest>,
    ) -> Result<Response<pb::DefaultBudget>, Status> {
        let caller = base::rpc::caller(&request)?;
        let guard = guard::<_, SpendRule>(&self.resolver, caller, Organization).await?;
        let budget = self.spend.process(GetDefaultBudget { guard }).await?;
        Ok(Response::new(pb::DefaultBudget {
            monthly_micro_usd: wire(budget),
        }))
    }

    #[tracing::instrument(name = "grpc:SpendService.SetDefaultBudget", skip_all, err, fields(identity = tracing::field::Empty))]
    async fn set_default_budget(
        &self,
        request: Request<pb::DefaultBudget>,
    ) -> Result<Response<pb::DefaultBudget>, Status> {
        let caller = base::rpc::caller(&request)?;
        let monthly_micro_usd = amount(request.get_ref().monthly_micro_usd)?;
        let guard = guard::<_, SpendRule>(&self.resolver, caller, Organization).await?;
        let budget = self
            .spend
            .process(SetDefaultBudget {
                guard,
                monthly_micro_usd,
            })
            .await?;
        Ok(Response::new(pb::DefaultBudget {
            monthly_micro_usd: wire(budget),
        }))
    }

    #[tracing::instrument(name = "grpc:SpendService.ListMemberSpend", skip_all, err, fields(identity = tracing::field::Empty))]
    async fn list_member_spend(
        &self,
        request: Request<pb::ListMemberSpendRequest>,
    ) -> Result<Response<pb::ListMemberSpendResponse>, Status> {
        let caller = base::rpc::caller(&request)?;
        let guard = guard::<_, SpendRule>(&self.resolver, caller, Organization).await?;
        let members = self.spend.process(ListMemberSpend { guard }).await?;
        Ok(Response::new(pb::ListMemberSpendResponse {
            members: members.into_iter().map(member_spend).collect(),
        }))
    }

    #[tracing::instrument(name = "grpc:SpendService.SetMemberBudget", skip_all, err, fields(identity = tracing::field::Empty))]
    async fn set_member_budget(
        &self,
        request: Request<pb::SetMemberBudgetRequest>,
    ) -> Result<Response<pb::MemberSpend>, Status> {
        let caller = base::rpc::caller(&request)?;
        let body = request.into_inner();
        let member = match body.member {
            Some(pb::set_member_budget_request::Member::MemberId(id)) => {
                MemberRef::Id(MemberId(uuid(&id)?))
            }
            Some(pb::set_member_budget_request::Member::Username(username))
                if !username.trim().is_empty() =>
            {
                MemberRef::Username(username.trim().to_owned())
            }
            _ => return Err(Error::InvalidInput.into()),
        };
        let monthly_micro_usd = amount(body.monthly_micro_usd)?;
        let guard = guard::<_, SpendRule>(&self.resolver, caller, Organization).await?;
        let view = self
            .spend
            .process(SetMemberBudget {
                guard,
                member,
                monthly_micro_usd,
            })
            .await?;
        Ok(Response::new(member_spend(view)))
    }

    #[tracing::instrument(name = "grpc:SpendService.ClearMemberBudget", skip_all, err, fields(identity = tracing::field::Empty))]
    async fn clear_member_budget(
        &self,
        request: Request<pb::ClearMemberBudgetRequest>,
    ) -> Result<Response<pb::MemberSpend>, Status> {
        let caller = base::rpc::caller(&request)?;
        let member = MemberId(uuid(&request.get_ref().member_id)?);
        let guard = guard::<_, SpendRule>(&self.resolver, caller, Organization).await?;
        let view = self
            .spend
            .process(ClearMemberBudget { guard, member })
            .await?;
        Ok(Response::new(member_spend(view)))
    }
}
