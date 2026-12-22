//! `app.bookkeeping.api.AccountService`.

use super::convert::{account, account_kind, optional_uuid};
use crate::entities::db::account::AccountId;
use crate::entities::db::currency::CurrencyCode;
use crate::entities::db::institution::InstitutionId;
use crate::services::account::{
    AccountService, CreateAccount, DeleteAccount, GetAccount, ListAccounts, UpdateAccount,
};
use crate::services::{reach, widest_reach};
use crate::utils::text::currency_code;
use app_protobuf::bookkeeping::api as pb;
use app_protobuf::bookkeeping::api::account_service_server::AccountService as AccountApi;
use base::rpc::convert::uuid;
use kanau::processor::Processor;
use membership::services::resolver::PermissionResolver;
use tonic::{Request, Response, Status};

/// The accounts over gRPC.
#[derive(Clone)]
pub struct AccountRpc {
    accounts: AccountService,
    resolver: PermissionResolver,
}

impl AccountRpc {
    pub const fn new(accounts: AccountService, resolver: PermissionResolver) -> Self {
        Self { accounts, resolver }
    }
}

#[tonic::async_trait]
impl AccountApi for AccountRpc {
    #[tracing::instrument(name = "grpc:AccountService.ListAccounts", skip_all, err, fields(identity = tracing::field::Empty))]
    async fn list_accounts(
        &self,
        request: Request<pb::ListAccountsRequest>,
    ) -> Result<Response<pb::ListAccountsResponse>, Status> {
        let caller = base::rpc::caller(&request)?;
        let body = request.get_ref();
        let reach = reach(&self.resolver, caller, body.all).await?;
        let views = self
            .accounts
            .process(ListAccounts {
                reach,
                include_archived: body.include_archived,
            })
            .await?;
        Ok(Response::new(pb::ListAccountsResponse {
            accounts: views.into_iter().map(account).collect(),
        }))
    }

    #[tracing::instrument(name = "grpc:AccountService.GetAccount", skip_all, err, fields(identity = tracing::field::Empty))]
    async fn get_account(
        &self,
        request: Request<pb::GetAccountRequest>,
    ) -> Result<Response<pb::Account>, Status> {
        let caller = base::rpc::caller(&request)?;
        let id = AccountId(uuid(&request.get_ref().id)?);
        let reach = widest_reach(&self.resolver, caller).await?;
        let view = self.accounts.process(GetAccount { reach, id }).await?;
        Ok(Response::new(account(view)))
    }

    #[tracing::instrument(name = "grpc:AccountService.CreateAccount", skip_all, err, fields(identity = tracing::field::Empty))]
    async fn create_account(
        &self,
        request: Request<pb::CreateAccountRequest>,
    ) -> Result<Response<pb::Account>, Status> {
        let caller = base::rpc::caller(&request)?;
        let body = request.into_inner();
        let kind = account_kind(body.kind)?;
        let currency = CurrencyCode(currency_code(&body.currency)?);
        let institution = optional_uuid(body.institution_id.as_deref())?.map(InstitutionId);
        let reach = widest_reach(&self.resolver, caller).await?;
        let view = self
            .accounts
            .process(CreateAccount {
                reach,
                owner: body.owner_username.filter(|name| !name.trim().is_empty()),
                name: body.name,
                kind,
                currency,
                opening_balance: body.opening_balance,
                note: body.note,
                institution,
            })
            .await?;
        Ok(Response::new(account(view)))
    }

    #[tracing::instrument(name = "grpc:AccountService.UpdateAccount", skip_all, err, fields(identity = tracing::field::Empty))]
    async fn update_account(
        &self,
        request: Request<pb::UpdateAccountRequest>,
    ) -> Result<Response<pb::Account>, Status> {
        let caller = base::rpc::caller(&request)?;
        let body = request.into_inner();
        let id = AccountId(uuid(&body.id)?);
        let kind = account_kind(body.kind)?;
        let institution = optional_uuid(body.institution_id.as_deref())?.map(InstitutionId);
        let reach = widest_reach(&self.resolver, caller).await?;
        let view = self
            .accounts
            .process(UpdateAccount {
                reach,
                id,
                name: body.name,
                kind,
                opening_balance: body.opening_balance,
                note: body.note,
                archived: body.archived,
                institution,
            })
            .await?;
        Ok(Response::new(account(view)))
    }

    #[tracing::instrument(name = "grpc:AccountService.DeleteAccount", skip_all, err, fields(identity = tracing::field::Empty))]
    async fn delete_account(
        &self,
        request: Request<pb::DeleteAccountRequest>,
    ) -> Result<Response<pb::DeleteAccountResponse>, Status> {
        let caller = base::rpc::caller(&request)?;
        let id = AccountId(uuid(&request.get_ref().id)?);
        let reach = widest_reach(&self.resolver, caller).await?;
        self.accounts.process(DeleteAccount { reach, id }).await?;
        Ok(Response::new(pb::DeleteAccountResponse {}))
    }
}
