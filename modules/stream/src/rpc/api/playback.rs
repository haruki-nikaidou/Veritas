//! `app.stream.api.PlaybackService`: what a player needs, and how far
//! members are.

use super::convert::{episode, subtitle, title};
use crate::entities::db::episode::EpisodeId;
use crate::services::Base;
use crate::services::playback::{
    GetPlayback, MasterPlaylist, MediaPlaylist, PlaybackService, ReportPosition, SubtitleText,
};
use app_protobuf::stream::api as pb;
use app_protobuf::stream::api::playback_service_server::PlaybackService as PlaybackApi;
use base::rpc::convert::uuid;
use base::rpc::guard;
use kanau::processor::Processor;
use membership::services::resolver::PermissionResolver;
use rebac::Organization;
use tonic::{Request, Response, Status};

/// Playback over gRPC.
#[derive(Clone)]
pub struct PlaybackRpc {
    playback: PlaybackService,
    resolver: PermissionResolver,
}

impl PlaybackRpc {
    pub const fn new(playback: PlaybackService, resolver: PermissionResolver) -> Self {
        Self { playback, resolver }
    }
}

#[tonic::async_trait]
impl PlaybackApi for PlaybackRpc {
    #[tracing::instrument(name = "grpc:PlaybackService.GetPlayback", skip_all, err, fields(identity = tracing::field::Empty))]
    async fn get_playback(
        &self,
        request: Request<pb::GetPlaybackRequest>,
    ) -> Result<Response<pb::Playback>, Status> {
        let caller = base::rpc::caller(&request)?;
        let id = EpisodeId(uuid(&request.get_ref().episode_id)?);
        let guard = guard::<_, Base>(&self.resolver, caller, Organization).await?;
        let playback = self
            .playback
            .process(GetPlayback { guard, episode: id })
            .await?;
        Ok(Response::new(pb::Playback {
            title: Some(title(playback.title)),
            episode: Some(episode(playback.episode)),
            video: Some(playback.video.into()),
            audio: playback.audio.into_iter().map(pb::Track::from).collect(),
            subtitles: playback.subtitles.into_iter().map(subtitle).collect(),
            chapters: playback
                .chapters
                .into_iter()
                .map(pb::Chapter::from)
                .collect(),
            resume_ms: playback.resume_ms,
        }))
    }

    #[tracing::instrument(name = "grpc:PlaybackService.ReportPosition", skip_all, err, fields(identity = tracing::field::Empty))]
    async fn report_position(
        &self,
        request: Request<pb::ReportPositionRequest>,
    ) -> Result<Response<()>, Status> {
        let caller = base::rpc::caller(&request)?;
        let request = request.into_inner();
        let episode = EpisodeId(uuid(&request.episode_id)?);
        let guard = guard::<_, Base>(&self.resolver, caller, Organization).await?;
        self.playback
            .process(ReportPosition {
                guard,
                episode,
                position_ms: request.position_ms,
            })
            .await?;
        Ok(Response::new(()))
    }

    #[tracing::instrument(name = "grpc:PlaybackService.GetMasterPlaylist", skip_all, err, fields(identity = tracing::field::Empty))]
    async fn get_master_playlist(
        &self,
        request: Request<pb::GetMasterPlaylistRequest>,
    ) -> Result<Response<pb::Playlist>, Status> {
        let caller = base::rpc::caller(&request)?;
        let request = request.into_inner();
        let episode = EpisodeId(uuid(&request.episode_id)?);
        let guard = guard::<_, Base>(&self.resolver, caller, Organization).await?;
        let text = self
            .playback
            .process(MasterPlaylist {
                guard,
                episode,
                audio: request.audio,
            })
            .await?;
        Ok(Response::new(pb::Playlist { text }))
    }

    #[tracing::instrument(name = "grpc:PlaybackService.GetMediaPlaylist", skip_all, err, fields(identity = tracing::field::Empty))]
    async fn get_media_playlist(
        &self,
        request: Request<pb::GetMediaPlaylistRequest>,
    ) -> Result<Response<pb::Playlist>, Status> {
        let caller = base::rpc::caller(&request)?;
        let request = request.into_inner();
        let episode = EpisodeId(uuid(&request.episode_id)?);
        let guard = guard::<_, Base>(&self.resolver, caller, Organization).await?;
        let text = self
            .playback
            .process(MediaPlaylist {
                guard,
                episode,
                track: request.track,
            })
            .await?;
        Ok(Response::new(pb::Playlist { text }))
    }

    #[tracing::instrument(name = "grpc:PlaybackService.GetSubtitle", skip_all, err, fields(identity = tracing::field::Empty))]
    async fn get_subtitle(
        &self,
        request: Request<pb::GetSubtitleRequest>,
    ) -> Result<Response<pb::SubtitleText>, Status> {
        let caller = base::rpc::caller(&request)?;
        let id = uuid(&request.get_ref().subtitle_id)?;
        let guard = guard::<_, Base>(&self.resolver, caller, Organization).await?;
        let vtt = self.playback.process(SubtitleText { guard, id }).await?;
        Ok(Response::new(pb::SubtitleText { vtt }))
    }
}
