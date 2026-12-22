//! `app.bookkeeping.api.TransactionService`.

use super::convert::{
    date, optional_date, optional_uuid, page, page_token, transaction, transaction_kind,
};
use crate::entities::db::account::AccountId;
use crate::entities::db::category::CategoryId;
use crate::entities::db::transaction::TransactionId;
use crate::services::transaction::{
    CreateTransaction, DeleteTransaction, GetTransaction, ListTransactions, NewTransaction,
    TransactionFilter, TransactionService, UpdateTransaction,
};
use crate::services::{reach, widest_reach};
use app_protobuf::bookkeeping::api as pb;
use app_protobuf::bookkeeping::api::transaction_service_server::TransactionService as TransactionApi;
use base::rpc::convert::uuid;
use kanau::processor::Processor;
use membership::entities::db::member::MemberId;
use membership::services::resolver::PermissionResolver;
use tonic::{Request, Response, Status};

/// The transactions over gRPC.
#[derive(Clone)]
pub struct TransactionRpc {
    transactions: TransactionService,
    resolver: PermissionResolver,
}

impl TransactionRpc {
    pub const fn new(transactions: TransactionService, resolver: PermissionResolver) -> Self {
        Self {
            transactions,
            resolver,
        }
    }
}

/// What a transaction is to hold; `InvalidInput` when it is missing or
/// malformed.
fn new_transaction(input: Option<pb::TransactionInput>) -> Result<NewTransaction, base::Error> {
    let input = input.ok_or(base::Error::InvalidInput)?;
    Ok(NewTransaction {
        account: AccountId(uuid(&input.account_id)?),
        kind: transaction_kind(input.kind)?.ok_or(base::Error::InvalidInput)?,
        amount: input.amount,
        transfer_account: optional_uuid(input.transfer_account_id.as_deref())?.map(AccountId),
        transfer_amount: input.transfer_amount,
        category: optional_uuid(input.category_id.as_deref())?.map(CategoryId),
        occurred_on: date(&input.occurred_on)?,
        payee: input.payee,
        note: input.note,
        public: input.public,
    })
}

#[tonic::async_trait]
impl TransactionApi for TransactionRpc {
    #[tracing::instrument(name = "grpc:TransactionService.ListTransactions", skip_all, err, fields(identity = tracing::field::Empty))]
    async fn list_transactions(
        &self,
        request: Request<pb::ListTransactionsRequest>,
    ) -> Result<Response<pb::ListTransactionsResponse>, Status> {
        let caller = base::rpc::caller(&request)?;
        let body = request.get_ref();
        let filter = TransactionFilter {
            owner: optional_uuid(body.owner_id.as_deref())?.map(MemberId),
            account: optional_uuid(body.account_id.as_deref())?.map(AccountId),
            category: optional_uuid(body.category_id.as_deref())?.map(CategoryId),
            kind: transaction_kind(body.kind)?,
            from: optional_date(body.from.as_deref())?,
            to: optional_date(body.to.as_deref())?,
            public_only: body.public_only,
        };
        let page = page(body.page.as_ref())?;
        let reach = reach(&self.resolver, caller, body.all).await?;
        let (views, next) = self
            .transactions
            .process(ListTransactions {
                reach,
                filter,
                page,
            })
            .await?;
        Ok(Response::new(pb::ListTransactionsResponse {
            transactions: views.into_iter().map(transaction).collect(),
            next_page_token: page_token(next),
        }))
    }

    #[tracing::instrument(name = "grpc:TransactionService.GetTransaction", skip_all, err, fields(identity = tracing::field::Empty))]
    async fn get_transaction(
        &self,
        request: Request<pb::GetTransactionRequest>,
    ) -> Result<Response<pb::Transaction>, Status> {
        let caller = base::rpc::caller(&request)?;
        let id = TransactionId(uuid(&request.get_ref().id)?);
        let reach = widest_reach(&self.resolver, caller).await?;
        let view = self
            .transactions
            .process(GetTransaction { reach, id })
            .await?;
        Ok(Response::new(transaction(view)))
    }

    #[tracing::instrument(name = "grpc:TransactionService.CreateTransaction", skip_all, err, fields(identity = tracing::field::Empty))]
    async fn create_transaction(
        &self,
        request: Request<pb::CreateTransactionRequest>,
    ) -> Result<Response<pb::Transaction>, Status> {
        let caller = base::rpc::caller(&request)?;
        let input = new_transaction(request.into_inner().transaction)?;
        let reach = widest_reach(&self.resolver, caller).await?;
        let view = self
            .transactions
            .process(CreateTransaction { reach, input })
            .await?;
        Ok(Response::new(transaction(view)))
    }

    #[tracing::instrument(name = "grpc:TransactionService.UpdateTransaction", skip_all, err, fields(identity = tracing::field::Empty))]
    async fn update_transaction(
        &self,
        request: Request<pb::UpdateTransactionRequest>,
    ) -> Result<Response<pb::Transaction>, Status> {
        let caller = base::rpc::caller(&request)?;
        let body = request.into_inner();
        let id = TransactionId(uuid(&body.id)?);
        let input = new_transaction(body.transaction)?;
        let reach = widest_reach(&self.resolver, caller).await?;
        let view = self
            .transactions
            .process(UpdateTransaction { reach, id, input })
            .await?;
        Ok(Response::new(transaction(view)))
    }

    #[tracing::instrument(name = "grpc:TransactionService.DeleteTransaction", skip_all, err, fields(identity = tracing::field::Empty))]
    async fn delete_transaction(
        &self,
        request: Request<pb::DeleteTransactionRequest>,
    ) -> Result<Response<pb::DeleteTransactionResponse>, Status> {
        let caller = base::rpc::caller(&request)?;
        let id = TransactionId(uuid(&request.get_ref().id)?);
        let reach = widest_reach(&self.resolver, caller).await?;
        self.transactions
            .process(DeleteTransaction { reach, id })
            .await?;
        Ok(Response::new(pb::DeleteTransactionResponse {}))
    }
}
