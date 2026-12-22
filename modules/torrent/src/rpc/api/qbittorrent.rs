//! `app.torrent.api.QbittorrentService`.

use crate::model::QbPreferences;
use crate::services::Manage;
use crate::services::qbittorrent::{
    CheckedPreferences, GetPreferences, QbittorrentService, SetPreferences,
};
use app_protobuf::torrent::api as pb;
use app_protobuf::torrent::api::qbittorrent_service_server::QbittorrentService as QbittorrentApi;
use base::Error;
use base::rpc::guard;
use kanau::processor::Processor;
use membership::services::resolver::PermissionResolver;
use rebac::Organization;
use tonic::{Request, Response, Status};

/// qBittorrent's preferences over gRPC.
#[derive(Clone)]
pub struct QbittorrentRpc {
    qbittorrent: QbittorrentService,
    resolver: PermissionResolver,
}

impl QbittorrentRpc {
    pub const fn new(qbittorrent: QbittorrentService, resolver: PermissionResolver) -> Self {
        Self {
            qbittorrent,
            resolver,
        }
    }
}

#[tonic::async_trait]
impl QbittorrentApi for QbittorrentRpc {
    #[tracing::instrument(name = "grpc:QbittorrentService.GetPreferences", skip_all, err, fields(identity = tracing::field::Empty))]
    async fn get_preferences(
        &self,
        request: Request<pb::GetPreferencesRequest>,
    ) -> Result<Response<pb::GetPreferencesResponse>, Status> {
        let caller = base::rpc::caller(&request)?;
        let guard = guard::<_, Manage>(&self.resolver, caller, Organization).await?;
        let preferences = self.qbittorrent.process(GetPreferences { guard }).await?;
        Ok(Response::new(pb::GetPreferencesResponse {
            preferences: Some(preferences.into()),
        }))
    }

    #[tracing::instrument(name = "grpc:QbittorrentService.SetPreferences", skip_all, err, fields(identity = tracing::field::Empty))]
    async fn set_preferences(
        &self,
        request: Request<pb::SetPreferencesRequest>,
    ) -> Result<Response<pb::SetPreferencesResponse>, Status> {
        let caller = base::rpc::caller(&request)?;
        let preferences = request
            .into_inner()
            .preferences
            .ok_or(Error::InvalidInput)?;
        let preferences =
            QbPreferences::try_from(preferences).map_err(crate::error::Error::from)?;
        let preferences = CheckedPreferences::parse(preferences)?;
        let guard = guard::<_, Manage>(&self.resolver, caller, Organization).await?;
        self.qbittorrent
            .process(SetPreferences { guard, preferences })
            .await?;
        Ok(Response::new(pb::SetPreferencesResponse {}))
    }
}
