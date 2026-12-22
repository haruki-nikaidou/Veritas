//! `app.stream.api.LibraryService`: titles, episodes and subtitles.

use super::convert::{episode, subtitle, title};
use crate::entities::db::episode::EpisodeId;
use crate::entities::db::title::TitleId;
use crate::services::library::{
    CreateEpisode, CreateTitle, DeleteEpisode, DeleteTitle, GetEpisode, GetTitle, LibraryService,
    ListTitles, RemoveVideo, RenameTitle, UpdateEpisode,
};
use crate::services::subtitle::{AddSubtitle, DeleteSubtitle};
use crate::services::{Base, Manage};
use app_protobuf::stream::api as pb;
use app_protobuf::stream::api::library_service_server::LibraryService as LibraryApi;
use base::rpc::convert::uuid;
use base::rpc::guard;
use bytes::Bytes;
use kanau::processor::Processor;
use membership::services::resolver::PermissionResolver;
use rebac::Organization;
use tonic::{Request, Response, Status};

/// The library over gRPC.
#[derive(Clone)]
pub struct LibraryRpc {
    library: LibraryService,
    resolver: PermissionResolver,
}

impl LibraryRpc {
    pub const fn new(library: LibraryService, resolver: PermissionResolver) -> Self {
        Self { library, resolver }
    }
}

#[tonic::async_trait]
impl LibraryApi for LibraryRpc {
    #[tracing::instrument(name = "grpc:LibraryService.ListTitles", skip_all, err, fields(identity = tracing::field::Empty))]
    async fn list_titles(
        &self,
        request: Request<pb::ListTitlesRequest>,
    ) -> Result<Response<pb::ListTitlesResponse>, Status> {
        let caller = base::rpc::caller(&request)?;
        let guard = guard::<_, Base>(&self.resolver, caller, Organization).await?;
        let titles = self.library.process(ListTitles { guard }).await?;
        Ok(Response::new(pb::ListTitlesResponse {
            titles: titles.into_iter().map(title).collect(),
        }))
    }

    #[tracing::instrument(name = "grpc:LibraryService.GetTitle", skip_all, err, fields(identity = tracing::field::Empty))]
    async fn get_title(
        &self,
        request: Request<pb::GetTitleRequest>,
    ) -> Result<Response<pb::GetTitleResponse>, Status> {
        let caller = base::rpc::caller(&request)?;
        let id = TitleId(uuid(&request.get_ref().id)?);
        let guard = guard::<_, Base>(&self.resolver, caller, Organization).await?;
        let (found, episodes) = self.library.process(GetTitle { guard, id }).await?;
        Ok(Response::new(pb::GetTitleResponse {
            title: Some(title(found)),
            episodes: episodes.into_iter().map(episode).collect(),
        }))
    }

    #[tracing::instrument(name = "grpc:LibraryService.CreateTitle", skip_all, err, fields(identity = tracing::field::Empty))]
    async fn create_title(
        &self,
        request: Request<pb::CreateTitleRequest>,
    ) -> Result<Response<pb::Title>, Status> {
        let caller = base::rpc::caller(&request)?;
        let name = request.into_inner().name;
        let guard = guard::<_, Manage>(&self.resolver, caller, Organization).await?;
        let created = self.library.process(CreateTitle { guard, name }).await?;
        Ok(Response::new(title(created)))
    }

    #[tracing::instrument(name = "grpc:LibraryService.RenameTitle", skip_all, err, fields(identity = tracing::field::Empty))]
    async fn rename_title(
        &self,
        request: Request<pb::RenameTitleRequest>,
    ) -> Result<Response<pb::Title>, Status> {
        let caller = base::rpc::caller(&request)?;
        let request = request.into_inner();
        let id = TitleId(uuid(&request.id)?);
        let guard = guard::<_, Manage>(&self.resolver, caller, Organization).await?;
        let renamed = self
            .library
            .process(RenameTitle {
                guard,
                id,
                name: request.name,
            })
            .await?;
        Ok(Response::new(title(renamed)))
    }

    #[tracing::instrument(name = "grpc:LibraryService.DeleteTitle", skip_all, err, fields(identity = tracing::field::Empty))]
    async fn delete_title(
        &self,
        request: Request<pb::DeleteTitleRequest>,
    ) -> Result<Response<()>, Status> {
        let caller = base::rpc::caller(&request)?;
        let id = TitleId(uuid(&request.get_ref().id)?);
        let guard = guard::<_, Manage>(&self.resolver, caller, Organization).await?;
        self.library.process(DeleteTitle { guard, id }).await?;
        Ok(Response::new(()))
    }

    #[tracing::instrument(name = "grpc:LibraryService.GetEpisode", skip_all, err, fields(identity = tracing::field::Empty))]
    async fn get_episode(
        &self,
        request: Request<pb::GetEpisodeRequest>,
    ) -> Result<Response<pb::GetEpisodeResponse>, Status> {
        let caller = base::rpc::caller(&request)?;
        let id = EpisodeId(uuid(&request.get_ref().id)?);
        let guard = guard::<_, Base>(&self.resolver, caller, Organization).await?;
        let detail = self.library.process(GetEpisode { guard, id }).await?;
        Ok(Response::new(pb::GetEpisodeResponse {
            title: Some(title(detail.title)),
            episode: Some(episode(detail.episode)),
            subtitles: detail.subtitles.into_iter().map(subtitle).collect(),
        }))
    }

    #[tracing::instrument(name = "grpc:LibraryService.CreateEpisode", skip_all, err, fields(identity = tracing::field::Empty))]
    async fn create_episode(
        &self,
        request: Request<pb::CreateEpisodeRequest>,
    ) -> Result<Response<pb::Episode>, Status> {
        let caller = base::rpc::caller(&request)?;
        let request = request.into_inner();
        let title = TitleId(uuid(&request.title_id)?);
        let guard = guard::<_, Manage>(&self.resolver, caller, Organization).await?;
        let created = self
            .library
            .process(CreateEpisode {
                guard,
                title,
                number: request.number,
                name: request.name,
            })
            .await?;
        Ok(Response::new(episode(created)))
    }

    #[tracing::instrument(name = "grpc:LibraryService.UpdateEpisode", skip_all, err, fields(identity = tracing::field::Empty))]
    async fn update_episode(
        &self,
        request: Request<pb::UpdateEpisodeRequest>,
    ) -> Result<Response<pb::Episode>, Status> {
        let caller = base::rpc::caller(&request)?;
        let request = request.into_inner();
        let id = EpisodeId(uuid(&request.id)?);
        let guard = guard::<_, Manage>(&self.resolver, caller, Organization).await?;
        let updated = self
            .library
            .process(UpdateEpisode {
                guard,
                id,
                number: request.number,
                name: request.name,
            })
            .await?;
        Ok(Response::new(episode(updated)))
    }

    #[tracing::instrument(name = "grpc:LibraryService.DeleteEpisode", skip_all, err, fields(identity = tracing::field::Empty))]
    async fn delete_episode(
        &self,
        request: Request<pb::DeleteEpisodeRequest>,
    ) -> Result<Response<()>, Status> {
        let caller = base::rpc::caller(&request)?;
        let id = EpisodeId(uuid(&request.get_ref().id)?);
        let guard = guard::<_, Manage>(&self.resolver, caller, Organization).await?;
        self.library.process(DeleteEpisode { guard, id }).await?;
        Ok(Response::new(()))
    }

    #[tracing::instrument(name = "grpc:LibraryService.RemoveVideo", skip_all, err, fields(identity = tracing::field::Empty))]
    async fn remove_video(
        &self,
        request: Request<pb::RemoveVideoRequest>,
    ) -> Result<Response<()>, Status> {
        let caller = base::rpc::caller(&request)?;
        let episode = EpisodeId(uuid(&request.get_ref().episode_id)?);
        let guard = guard::<_, Manage>(&self.resolver, caller, Organization).await?;
        self.library.process(RemoveVideo { guard, episode }).await?;
        Ok(Response::new(()))
    }

    #[tracing::instrument(name = "grpc:LibraryService.AddSubtitle", skip_all, err, fields(identity = tracing::field::Empty))]
    async fn add_subtitle(
        &self,
        request: Request<pb::AddSubtitleRequest>,
    ) -> Result<Response<pb::Subtitle>, Status> {
        let caller = base::rpc::caller(&request)?;
        let request = request.into_inner();
        let episode = EpisodeId(uuid(&request.episode_id)?);
        let guard = guard::<_, Manage>(&self.resolver, caller, Organization).await?;
        let added = self
            .library
            .process(AddSubtitle {
                guard,
                episode,
                language: request.language,
                label: request.label,
                filename: request.filename,
                data: Bytes::from(request.data),
            })
            .await?;
        Ok(Response::new(subtitle(added)))
    }

    #[tracing::instrument(name = "grpc:LibraryService.DeleteSubtitle", skip_all, err, fields(identity = tracing::field::Empty))]
    async fn delete_subtitle(
        &self,
        request: Request<pb::DeleteSubtitleRequest>,
    ) -> Result<Response<()>, Status> {
        let caller = base::rpc::caller(&request)?;
        let id = uuid(&request.get_ref().id)?;
        let guard = guard::<_, Manage>(&self.resolver, caller, Organization).await?;
        self.library.process(DeleteSubtitle { guard, id }).await?;
        Ok(Response::new(()))
    }
}
