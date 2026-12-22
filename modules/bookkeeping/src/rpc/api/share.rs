//! `app.bookkeeping.api.ShareService`.

use super::convert::{account, page, page_token, share_link, transaction};
use crate::entities::db::account::AccountId;
use crate::entities::db::transaction::TransactionId;
use crate::services::share::{
    CreateShareLink, ListShareLinks, ListSharedTransactions, OpenShareLink, RevokeShareLink,
    ShareService, ShareTarget, Shared,
};
use crate::services::{Base, widest_reach};
use app_protobuf::bookkeeping::api as pb;
use app_protobuf::bookkeeping::api::share_service_server::ShareService as ShareApi;
use base::rpc::convert::{primitive, uuid};
use base::rpc::guard;
use kanau::processor::Processor;
use membership::services::resolver::PermissionResolver;
use rebac::Organization;
use tonic::{Request, Response, Status};

/// The share links over gRPC.
#[derive(Clone)]
pub struct ShareRpc {
    shares: ShareService,
    resolver: PermissionResolver,
}

impl ShareRpc {
    pub const fn new(shares: ShareService, resolver: PermissionResolver) -> Self {
        Self { shares, resolver }
    }
}

/// The target of a request; `InvalidInput` without one.
fn target(
    account_id: Option<&str>,
    transaction_id: Option<&str>,
) -> Result<ShareTarget, base::Error> {
    match (account_id, transaction_id) {
        (Some(id), _) => Ok(ShareTarget::Account(AccountId(uuid(id)?))),
        (None, Some(id)) => Ok(ShareTarget::Transaction(TransactionId(uuid(id)?))),
        (None, None) => Err(base::Error::InvalidInput),
    }
}

#[tonic::async_trait]
impl ShareApi for ShareRpc {
    #[tracing::instrument(name = "grpc:ShareService.CreateShareLink", skip_all, err, fields(identity = tracing::field::Empty))]
    async fn create_share_link(
        &self,
        request: Request<pb::CreateShareLinkRequest>,
    ) -> Result<Response<pb::ShareLink>, Status> {
        use pb::create_share_link_request::Target;
        let caller = base::rpc::caller(&request)?;
        let body = request.get_ref();
        let target = match &body.target {
            Some(Target::AccountId(id)) => target(Some(id), None)?,
            Some(Target::TransactionId(id)) => target(None, Some(id))?,
            None => return Err(base::Error::InvalidInput.into()),
        };
        let expires_at = body.expires_at.as_ref().map(primitive).transpose()?;
        let reach = widest_reach(&self.resolver, caller).await?;
        let row = self
            .shares
            .process(CreateShareLink {
                reach,
                target,
                expires_at,
            })
            .await?;
        Ok(Response::new(share_link(row)))
    }

    #[tracing::instrument(name = "grpc:ShareService.ListShareLinks", skip_all, err, fields(identity = tracing::field::Empty))]
    async fn list_share_links(
        &self,
        request: Request<pb::ListShareLinksRequest>,
    ) -> Result<Response<pb::ListShareLinksResponse>, Status> {
        use pb::list_share_links_request::Target;
        let caller = base::rpc::caller(&request)?;
        let target = match &request.get_ref().target {
            Some(Target::AccountId(id)) => target(Some(id), None)?,
            Some(Target::TransactionId(id)) => target(None, Some(id))?,
            None => return Err(base::Error::InvalidInput.into()),
        };
        let reach = widest_reach(&self.resolver, caller).await?;
        let rows = self
            .shares
            .process(ListShareLinks { reach, target })
            .await?;
        Ok(Response::new(pb::ListShareLinksResponse {
            links: rows.into_iter().map(share_link).collect(),
        }))
    }

    #[tracing::instrument(name = "grpc:ShareService.RevokeShareLink", skip_all, err, fields(identity = tracing::field::Empty))]
    async fn revoke_share_link(
        &self,
        request: Request<pb::RevokeShareLinkRequest>,
    ) -> Result<Response<pb::RevokeShareLinkResponse>, Status> {
        let caller = base::rpc::caller(&request)?;
        let id = uuid(&request.get_ref().id)?;
        let reach = widest_reach(&self.resolver, caller).await?;
        self.shares.process(RevokeShareLink { reach, id }).await?;
        Ok(Response::new(pb::RevokeShareLinkResponse {}))
    }

    #[tracing::instrument(name = "grpc:ShareService.OpenShareLink", skip_all, err, fields(identity = tracing::field::Empty))]
    async fn open_share_link(
        &self,
        request: Request<pb::OpenShareLinkRequest>,
    ) -> Result<Response<pb::OpenShareLinkResponse>, Status> {
        use pb::open_share_link_response::Shared as Wire;
        let caller = base::rpc::caller(&request)?;
        let token = request.into_inner().token;
        let guard = guard::<_, Base>(&self.resolver, caller, Organization).await?;
        let shared = self.shares.process(OpenShareLink { guard, token }).await?;
        let shared = match shared {
            Shared::Account(view) => Wire::Account(account(view)),
            Shared::Transaction { view, account_name } => {
                Wire::Transaction(pb::SharedTransaction {
                    transaction: Some(transaction(view)),
                    account_name,
                })
            }
        };
        Ok(Response::new(pb::OpenShareLinkResponse {
            shared: Some(shared),
        }))
    }

    #[tracing::instrument(name = "grpc:ShareService.ListSharedTransactions", skip_all, err, fields(identity = tracing::field::Empty))]
    async fn list_shared_transactions(
        &self,
        request: Request<pb::ListSharedTransactionsRequest>,
    ) -> Result<Response<pb::ListSharedTransactionsResponse>, Status> {
        let caller = base::rpc::caller(&request)?;
        let body = request.into_inner();
        let page = page(body.page.as_ref())?;
        let guard = guard::<_, Base>(&self.resolver, caller, Organization).await?;
        let (views, next) = self
            .shares
            .process(ListSharedTransactions {
                guard,
                token: body.token,
                page,
            })
            .await?;
        Ok(Response::new(pb::ListSharedTransactionsResponse {
            transactions: views.into_iter().map(transaction).collect(),
            next_page_token: page_token(next),
        }))
    }
}
