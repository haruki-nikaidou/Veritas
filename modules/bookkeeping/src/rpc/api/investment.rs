//! `app.bookkeeping.api.InvestmentService`.

use super::convert::{date, investment, investment_kind, optional_date, optional_uuid};
use crate::entities::db::account::AccountId;
use crate::entities::db::category::CategoryId;
use crate::entities::db::currency::CurrencyCode;
use crate::entities::db::institution::InstitutionId;
use crate::services::investment::{
    CancelNotice, CreateInvestment, GetInvestment, GiveNotice, InvestmentService, ListInvestments,
    RecordPayout, TermsInput, UpdateInvestment,
};
use crate::services::{reach, widest_reach};
use crate::utils::interest::parse_percent;
use crate::utils::text::currency_code;
use app_protobuf::bookkeeping::api as pb;
use app_protobuf::bookkeeping::api::investment_service_server::InvestmentService as InvestmentApi;
use base::rpc::convert::uuid;
use kanau::processor::Processor;
use membership::services::resolver::PermissionResolver;
use tonic::{Request, Response, Status};

/// The investments over gRPC.
#[derive(Clone)]
pub struct InvestmentRpc {
    investments: InvestmentService,
    resolver: PermissionResolver,
}

impl InvestmentRpc {
    pub const fn new(investments: InvestmentService, resolver: PermissionResolver) -> Self {
        Self {
            investments,
            resolver,
        }
    }
}

/// The terms a member sets; `InvalidInput` when they are missing or
/// malformed.
fn terms_input(terms: Option<pb::InvestmentTerms>) -> Result<TermsInput, base::Error> {
    let terms = terms.ok_or(base::Error::InvalidInput)?;
    Ok(TermsInput {
        rate: parse_percent(&terms.rate)?,
        opened_on: date(&terms.opened_on)?,
        matures_on: optional_date(terms.matures_on.as_deref())?,
        min_hold_days: terms.min_hold_days,
        notice_days: terms.notice_days,
        payout_account: optional_uuid(terms.payout_account_id.as_deref())?.map(AccountId),
        category: optional_uuid(terms.category_id.as_deref())?.map(CategoryId),
        auto_record: terms.auto_record,
    })
}

#[tonic::async_trait]
impl InvestmentApi for InvestmentRpc {
    #[tracing::instrument(name = "grpc:InvestmentService.ListInvestments", skip_all, err, fields(identity = tracing::field::Empty))]
    async fn list_investments(
        &self,
        request: Request<pb::ListInvestmentsRequest>,
    ) -> Result<Response<pb::ListInvestmentsResponse>, Status> {
        let caller = base::rpc::caller(&request)?;
        let body = request.get_ref();
        let reach = reach(&self.resolver, caller, body.all).await?;
        let views = self
            .investments
            .process(ListInvestments {
                reach,
                include_closed: body.include_closed,
            })
            .await?;
        Ok(Response::new(pb::ListInvestmentsResponse {
            investments: views.into_iter().map(investment).collect(),
        }))
    }

    #[tracing::instrument(name = "grpc:InvestmentService.GetInvestment", skip_all, err, fields(identity = tracing::field::Empty))]
    async fn get_investment(
        &self,
        request: Request<pb::GetInvestmentRequest>,
    ) -> Result<Response<pb::GetInvestmentResponse>, Status> {
        let caller = base::rpc::caller(&request)?;
        let account = AccountId(uuid(&request.get_ref().account_id)?);
        let reach = widest_reach(&self.resolver, caller).await?;
        let view = self
            .investments
            .process(GetInvestment { reach, account })
            .await?;
        Ok(Response::new(pb::GetInvestmentResponse {
            investment: view.map(investment),
        }))
    }

    #[tracing::instrument(name = "grpc:InvestmentService.CreateInvestment", skip_all, err, fields(identity = tracing::field::Empty))]
    async fn create_investment(
        &self,
        request: Request<pb::CreateInvestmentRequest>,
    ) -> Result<Response<pb::Investment>, Status> {
        let caller = base::rpc::caller(&request)?;
        let body = request.into_inner();
        let kind = investment_kind(body.kind)?;
        let currency = CurrencyCode(currency_code(&body.currency)?);
        let institution = optional_uuid(body.institution_id.as_deref())?.map(InstitutionId);
        let funding_account = optional_uuid(body.funding_account_id.as_deref())?.map(AccountId);
        let terms = terms_input(body.terms)?;
        let reach = widest_reach(&self.resolver, caller).await?;
        let view = self
            .investments
            .process(CreateInvestment {
                reach,
                name: body.name,
                institution,
                kind,
                currency,
                principal: body.principal,
                funding_account,
                terms,
                note: body.note,
            })
            .await?;
        Ok(Response::new(investment(view)))
    }

    #[tracing::instrument(name = "grpc:InvestmentService.UpdateInvestment", skip_all, err, fields(identity = tracing::field::Empty))]
    async fn update_investment(
        &self,
        request: Request<pb::UpdateInvestmentRequest>,
    ) -> Result<Response<pb::Investment>, Status> {
        let caller = base::rpc::caller(&request)?;
        let body = request.into_inner();
        let account = AccountId(uuid(&body.account_id)?);
        let terms = terms_input(body.terms)?;
        let reach = widest_reach(&self.resolver, caller).await?;
        let view = self
            .investments
            .process(UpdateInvestment {
                reach,
                account,
                terms,
            })
            .await?;
        Ok(Response::new(investment(view)))
    }

    #[tracing::instrument(name = "grpc:InvestmentService.GiveNotice", skip_all, err, fields(identity = tracing::field::Empty))]
    async fn give_notice(
        &self,
        request: Request<pb::GiveNoticeRequest>,
    ) -> Result<Response<pb::Investment>, Status> {
        let caller = base::rpc::caller(&request)?;
        let body = request.get_ref();
        let account = AccountId(uuid(&body.account_id)?);
        let notice_on = date(&body.notice_on)?;
        let reach = widest_reach(&self.resolver, caller).await?;
        let view = self
            .investments
            .process(GiveNotice {
                reach,
                account,
                notice_on,
                amount: body.amount,
            })
            .await?;
        Ok(Response::new(investment(view)))
    }

    #[tracing::instrument(name = "grpc:InvestmentService.CancelNotice", skip_all, err, fields(identity = tracing::field::Empty))]
    async fn cancel_notice(
        &self,
        request: Request<pb::CancelNoticeRequest>,
    ) -> Result<Response<pb::Investment>, Status> {
        let caller = base::rpc::caller(&request)?;
        let account = AccountId(uuid(&request.get_ref().account_id)?);
        let reach = widest_reach(&self.resolver, caller).await?;
        let view = self
            .investments
            .process(CancelNotice { reach, account })
            .await?;
        Ok(Response::new(investment(view)))
    }

    #[tracing::instrument(name = "grpc:InvestmentService.RecordPayout", skip_all, err, fields(identity = tracing::field::Empty))]
    async fn record_payout(
        &self,
        request: Request<pb::RecordPayoutRequest>,
    ) -> Result<Response<pb::Investment>, Status> {
        let caller = base::rpc::caller(&request)?;
        let body = request.get_ref();
        let account = AccountId(uuid(&body.account_id)?);
        let payout_on = date(&body.payout_on)?;
        let occurred_on = date(&body.occurred_on)?;
        let payout_account = optional_uuid(body.payout_account_id.as_deref())?.map(AccountId);
        let reach = widest_reach(&self.resolver, caller).await?;
        let view = self
            .investments
            .process(RecordPayout {
                reach,
                account,
                payout_on,
                interest: body.interest,
                occurred_on,
                payout_account,
            })
            .await?;
        Ok(Response::new(investment(view)))
    }
}
