//! `app.stream.api.LibraryService`: titles, their covers, episodes, their
//! thumbnails and subtitles.

use super::convert::{episode, subtitle, title};
use crate::entities::db::episode::EpisodeId;
use crate::entities::db::title::TitleId;
use crate::entities::db::watch::WatchEntity;
use crate::services::cover::{GetCover, RemoveCover, SetCover};
use crate::services::library::{
    CreateEpisode, CreateTitle, DeleteEpisode, DeleteTitle, GetEpisode, GetTitle, LibraryService,
    ListTitles, RemoveVideo, Resume, UpdateEpisode, UpdateTitle,
};
use crate::services::subtitle::{AddSubtitle, DeleteSubtitle};
use crate::services::thumbnail::GetThumbnail;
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

fn watched(watch: WatchEntity) -> pb::Watched {
    pb::Watched {
        episode_id: watch.episode_id.0.to_string(),
        position_ms: watch.position_ms,
        duration_ms: watch.duration_ms,
        finished: watch.finished,
    }
}

fn resume(resume: Resume) -> pb::Resume {
    pb::Resume {
        episode_id: resume.episode.0.to_string(),
        position_ms: resume.position_ms,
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
        let detail = self.library.process(GetTitle { guard, id }).await?;
        Ok(Response::new(pb::GetTitleResponse {
            title: Some(title(detail.title)),
            episodes: detail.episodes.into_iter().map(episode).collect(),
            watched: detail.watched.into_iter().map(watched).collect(),
            resume: detail.resume.map(resume),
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

    #[tracing::instrument(name = "grpc:LibraryService.UpdateTitle", skip_all, err, fields(identity = tracing::field::Empty))]
    async fn update_title(
        &self,
        request: Request<pb::UpdateTitleRequest>,
    ) -> Result<Response<pb::Title>, Status> {
        let caller = base::rpc::caller(&request)?;
        let request = request.into_inner();
        let id = TitleId(uuid(&request.id)?);
        let year = match request.year {
            0 => None,
            year => Some(i32::try_from(year).map_err(|_| base::Error::InvalidInput)?),
        };
        let guard = guard::<_, Manage>(&self.resolver, caller, Organization).await?;
        let updated = self
            .library
            .process(UpdateTitle {
                guard,
                id,
                name: request.name,
                original_name: request.original_name,
                synopsis: request.synopsis,
                year,
                category: request.category,
                tags: request.tags,
            })
            .await?;
        Ok(Response::new(title(updated)))
    }

    #[tracing::instrument(name = "grpc:LibraryService.SetCover", skip_all, err, fields(identity = tracing::field::Empty))]
    async fn set_cover(
        &self,
        request: Request<pb::SetCoverRequest>,
    ) -> Result<Response<pb::Title>, Status> {
        let caller = base::rpc::caller(&request)?;
        let request = request.into_inner();
        let id = TitleId(uuid(&request.title_id)?);
        let guard = guard::<_, Manage>(&self.resolver, caller, Organization).await?;
        let updated = self
            .library
            .process(SetCover {
                guard,
                title: id,
                data: Bytes::from(request.data),
            })
            .await?;
        Ok(Response::new(title(updated)))
    }

    #[tracing::instrument(name = "grpc:LibraryService.RemoveCover", skip_all, err, fields(identity = tracing::field::Empty))]
    async fn remove_cover(
        &self,
        request: Request<pb::RemoveCoverRequest>,
    ) -> Result<Response<pb::Title>, Status> {
        let caller = base::rpc::caller(&request)?;
        let id = TitleId(uuid(&request.get_ref().title_id)?);
        let guard = guard::<_, Manage>(&self.resolver, caller, Organization).await?;
        let updated = self
            .library
            .process(RemoveCover { guard, title: id })
            .await?;
        Ok(Response::new(title(updated)))
    }

    #[tracing::instrument(name = "grpc:LibraryService.GetCover", skip_all, err, fields(identity = tracing::field::Empty))]
    async fn get_cover(
        &self,
        request: Request<pb::GetCoverRequest>,
    ) -> Result<Response<pb::Cover>, Status> {
        let caller = base::rpc::caller(&request)?;
        let cover = uuid(&request.get_ref().cover_id)?;
        let guard = guard::<_, Base>(&self.resolver, caller, Organization).await?;
        let cover = self.library.process(GetCover { guard, cover }).await?;
        Ok(Response::new(pb::Cover {
            content_type: cover.content_type.to_owned(),
            data: cover.data.into(),
        }))
    }

    #[tracing::instrument(name = "grpc:LibraryService.GetThumbnail", skip_all, err, fields(identity = tracing::field::Empty))]
    async fn get_thumbnail(
        &self,
        request: Request<pb::GetThumbnailRequest>,
    ) -> Result<Response<pb::Thumbnail>, Status> {
        let caller = base::rpc::caller(&request)?;
        let thumbnail = uuid(&request.get_ref().thumbnail_id)?;
        let guard = guard::<_, Base>(&self.resolver, caller, Organization).await?;
        let data = self
            .library
            .process(GetThumbnail { guard, thumbnail })
            .await?;
        Ok(Response::new(pb::Thumbnail { data: data.into() }))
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
