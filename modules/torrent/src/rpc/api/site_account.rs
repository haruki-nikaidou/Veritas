//! `app.torrent.api.SiteAccountService`.

use super::site;
use crate::services::site::account::{
    ListSites, RemoveSiteAccount, SetSiteAccount, SiteAccountService, SiteStatus,
};
use crate::services::{Base, Manage};
use app_protobuf::torrent::api as pb;
use app_protobuf::torrent::api::site_account_service_server::SiteAccountService as SiteAccountApi;
use base::rpc::convert::timestamp;
use base::rpc::guard;
use kanau::processor::Processor;
use membership::services::resolver::PermissionResolver;
use rebac::Organization;
use tonic::{Request, Response, Status};

/// The family's accounts at private sites over gRPC.
#[derive(Clone)]
pub struct SiteAccountRpc {
    accounts: SiteAccountService,
    resolver: PermissionResolver,
}

impl SiteAccountRpc {
    pub const fn new(accounts: SiteAccountService, resolver: PermissionResolver) -> Self {
        Self { accounts, resolver }
    }
}

fn status(site: SiteStatus) -> pb::Site {
    pb::Site {
        id: site.kind.as_str().to_owned(),
        name: site.kind.name().to_owned(),
        configured: site.updated_at.is_some(),
        offers_subtitles: site.kind.offers_subtitles(),
        updated_at: site.updated_at.map(timestamp),
    }
}

#[tonic::async_trait]
impl SiteAccountApi for SiteAccountRpc {
    #[tracing::instrument(name = "grpc:SiteAccountService.ListSites", skip_all, err, fields(identity = tracing::field::Empty))]
    async fn list_sites(
        &self,
        request: Request<pb::ListSitesRequest>,
    ) -> Result<Response<pb::ListSitesResponse>, Status> {
        let caller = base::rpc::caller(&request)?;
        let guard = guard::<_, Base>(&self.resolver, caller, Organization).await?;
        let sites = self.accounts.process(ListSites { guard }).await?;
        Ok(Response::new(pb::ListSitesResponse {
            sites: sites.into_iter().map(status).collect(),
        }))
    }

    #[tracing::instrument(name = "grpc:SiteAccountService.SetSiteAccount", skip_all, err, fields(identity = tracing::field::Empty))]
    async fn set_site_account(
        &self,
        request: Request<pb::SetSiteAccountRequest>,
    ) -> Result<Response<pb::SetSiteAccountResponse>, Status> {
        let caller = base::rpc::caller(&request)?;
        let request = request.into_inner();
        let site = site(&request.site)?;
        let guard = guard::<_, Manage>(&self.resolver, caller, Organization).await?;
        self.accounts
            .process(SetSiteAccount {
                guard,
                site,
                secret: request.secret,
            })
            .await?;
        Ok(Response::new(pb::SetSiteAccountResponse {}))
    }

    #[tracing::instrument(name = "grpc:SiteAccountService.RemoveSiteAccount", skip_all, err, fields(identity = tracing::field::Empty))]
    async fn remove_site_account(
        &self,
        request: Request<pb::RemoveSiteAccountRequest>,
    ) -> Result<Response<pb::RemoveSiteAccountResponse>, Status> {
        let caller = base::rpc::caller(&request)?;
        let site = site(&request.get_ref().site)?;
        let guard = guard::<_, Manage>(&self.resolver, caller, Organization).await?;
        self.accounts
            .process(RemoveSiteAccount { guard, site })
            .await?;
        Ok(Response::new(pb::RemoveSiteAccountResponse {}))
    }
}
