//! `app.bookkeeping.api.RecurringService`.

use super::convert::{
    date, interval_unit, optional_date, optional_uuid, recurring, recurring_kind, transaction,
};
use crate::entities::db::account::AccountId;
use crate::entities::db::category::CategoryId;
use crate::entities::db::recurring_payment::RecurringPaymentId;
use crate::services::recurring::{
    CreateRecurringPayment, DeleteRecurringPayment, ListRecurringPayments, ListUpcoming,
    PaymentInput, RecordPayment, RecurringService, SkipPayment, UpdateRecurringPayment,
};
use crate::services::{reach, widest_reach};
use app_protobuf::bookkeeping::api as pb;
use app_protobuf::bookkeeping::api::recurring_service_server::RecurringService as RecurringApi;
use base::rpc::convert::uuid;
use kanau::processor::Processor;
use membership::services::resolver::PermissionResolver;
use tonic::{Request, Response, Status};

/// The recurring payments over gRPC.
#[derive(Clone)]
pub struct RecurringRpc {
    recurring: RecurringService,
    resolver: PermissionResolver,
}

impl RecurringRpc {
    pub const fn new(recurring: RecurringService, resolver: PermissionResolver) -> Self {
        Self {
            recurring,
            resolver,
        }
    }
}

/// What a payment is to hold; `InvalidInput` when it is missing or
/// malformed.
fn payment_input(input: Option<pb::RecurringPaymentInput>) -> Result<PaymentInput, base::Error> {
    let input = input.ok_or(base::Error::InvalidInput)?;
    Ok(PaymentInput {
        account: AccountId(uuid(&input.account_id)?),
        kind: recurring_kind(input.kind)?,
        name: input.name,
        platform: input.platform.filter(|platform| !platform.is_empty()),
        amount: input.amount,
        transfer_account: optional_uuid(input.transfer_account_id.as_deref())?.map(AccountId),
        category: optional_uuid(input.category_id.as_deref())?.map(CategoryId),
        public: input.public,
        auto_record: input.auto_record,
        interval_unit: interval_unit(input.interval_unit)?,
        interval_count: u16::try_from(input.interval_count)
            .map_err(|_| base::Error::InvalidInput)?,
        next_due_on: optional_date(input.next_due_on.as_deref())?,
        end_on: optional_date(input.end_on.as_deref())?,
        note: input.note,
    })
}

#[tonic::async_trait]
impl RecurringApi for RecurringRpc {
    #[tracing::instrument(name = "grpc:RecurringService.ListRecurringPayments", skip_all, err, fields(identity = tracing::field::Empty))]
    async fn list_recurring_payments(
        &self,
        request: Request<pb::ListRecurringPaymentsRequest>,
    ) -> Result<Response<pb::ListRecurringPaymentsResponse>, Status> {
        let caller = base::rpc::caller(&request)?;
        let reach = reach(&self.resolver, caller, request.get_ref().all).await?;
        let views = self
            .recurring
            .process(ListRecurringPayments { reach })
            .await?;
        Ok(Response::new(pb::ListRecurringPaymentsResponse {
            payments: views.into_iter().map(recurring).collect(),
        }))
    }

    #[tracing::instrument(name = "grpc:RecurringService.ListUpcomingPayments", skip_all, err, fields(identity = tracing::field::Empty))]
    async fn list_upcoming_payments(
        &self,
        request: Request<pb::ListUpcomingPaymentsRequest>,
    ) -> Result<Response<pb::ListRecurringPaymentsResponse>, Status> {
        let caller = base::rpc::caller(&request)?;
        let until = date(&request.get_ref().until)?;
        let reach = reach(&self.resolver, caller, false).await?;
        let views = self
            .recurring
            .process(ListUpcoming { reach, until })
            .await?;
        Ok(Response::new(pb::ListRecurringPaymentsResponse {
            payments: views.into_iter().map(recurring).collect(),
        }))
    }

    #[tracing::instrument(name = "grpc:RecurringService.CreateRecurringPayment", skip_all, err, fields(identity = tracing::field::Empty))]
    async fn create_recurring_payment(
        &self,
        request: Request<pb::CreateRecurringPaymentRequest>,
    ) -> Result<Response<pb::RecurringPayment>, Status> {
        let caller = base::rpc::caller(&request)?;
        let input = payment_input(request.into_inner().payment)?;
        let reach = widest_reach(&self.resolver, caller).await?;
        let view = self
            .recurring
            .process(CreateRecurringPayment { reach, input })
            .await?;
        Ok(Response::new(recurring(view)))
    }

    #[tracing::instrument(name = "grpc:RecurringService.UpdateRecurringPayment", skip_all, err, fields(identity = tracing::field::Empty))]
    async fn update_recurring_payment(
        &self,
        request: Request<pb::UpdateRecurringPaymentRequest>,
    ) -> Result<Response<pb::RecurringPayment>, Status> {
        let caller = base::rpc::caller(&request)?;
        let body = request.into_inner();
        let id = RecurringPaymentId(uuid(&body.id)?);
        let input = payment_input(body.payment)?;
        let reach = widest_reach(&self.resolver, caller).await?;
        let view = self
            .recurring
            .process(UpdateRecurringPayment { reach, id, input })
            .await?;
        Ok(Response::new(recurring(view)))
    }

    #[tracing::instrument(name = "grpc:RecurringService.DeleteRecurringPayment", skip_all, err, fields(identity = tracing::field::Empty))]
    async fn delete_recurring_payment(
        &self,
        request: Request<pb::DeleteRecurringPaymentRequest>,
    ) -> Result<Response<pb::DeleteRecurringPaymentResponse>, Status> {
        let caller = base::rpc::caller(&request)?;
        let id = RecurringPaymentId(uuid(&request.get_ref().id)?);
        let reach = widest_reach(&self.resolver, caller).await?;
        self.recurring
            .process(DeleteRecurringPayment { reach, id })
            .await?;
        Ok(Response::new(pb::DeleteRecurringPaymentResponse {}))
    }

    #[tracing::instrument(name = "grpc:RecurringService.RecordPayment", skip_all, err, fields(identity = tracing::field::Empty))]
    async fn record_payment(
        &self,
        request: Request<pb::RecordPaymentRequest>,
    ) -> Result<Response<pb::Transaction>, Status> {
        let caller = base::rpc::caller(&request)?;
        let body = request.into_inner();
        let id = RecurringPaymentId(uuid(&body.id)?);
        let due_on = date(&body.due_on)?;
        let occurred_on = date(&body.occurred_on)?;
        let reach = widest_reach(&self.resolver, caller).await?;
        let view = self
            .recurring
            .process(RecordPayment {
                reach,
                id,
                due_on,
                amount: body.amount,
                occurred_on,
            })
            .await?;
        Ok(Response::new(transaction(view)))
    }

    #[tracing::instrument(name = "grpc:RecurringService.SkipPayment", skip_all, err, fields(identity = tracing::field::Empty))]
    async fn skip_payment(
        &self,
        request: Request<pb::SkipPaymentRequest>,
    ) -> Result<Response<pb::RecurringPayment>, Status> {
        let caller = base::rpc::caller(&request)?;
        let body = request.get_ref();
        let id = RecurringPaymentId(uuid(&body.id)?);
        let due_on = date(&body.due_on)?;
        let reach = widest_reach(&self.resolver, caller).await?;
        let view = self
            .recurring
            .process(SkipPayment { reach, id, due_on })
            .await?;
        Ok(Response::new(recurring(view)))
    }
}
