//! `app.home_agent.api.FileService`.

use super::{session_id, use_guard};
use crate::entities::db::session::SessionId;
use crate::services::files::{
    DeleteFile, FilesService, ListFiles, ReadFile, UploadFile, WriteFile,
};
use agent_fs::Entry;
use app_protobuf::home_agent::api as pb;
use app_protobuf::home_agent::api::file_service_server::FileService as FileApi;
use base::rpc::convert::timestamp;
use bytes::Bytes;
use kanau::processor::Processor;
use membership::services::resolver::PermissionResolver;
use tonic::{Request, Response, Status};

/// The agent's files over gRPC.
#[derive(Clone)]
pub struct FileRpc {
    files: FilesService,
    resolver: PermissionResolver,
}

impl FileRpc {
    pub const fn new(files: FilesService, resolver: PermissionResolver) -> Self {
        Self { files, resolver }
    }
}

fn entry(entry: Entry) -> pb::FileEntry {
    pb::FileEntry {
        path: entry.path,
        size_bytes: entry.size_bytes,
        modified: Some(timestamp(entry.modified)),
    }
}

/// An optional session from the wire; empty is none.
fn session(text: Option<&str>) -> Result<Option<SessionId>, Status> {
    match text {
        Some(text) if !text.is_empty() => Ok(Some(session_id(text)?)),
        _ => Ok(None),
    }
}

#[tonic::async_trait]
impl FileApi for FileRpc {
    #[tracing::instrument(name = "grpc:FileService.ListFiles", skip_all, err, fields(identity = tracing::field::Empty))]
    async fn list_files(
        &self,
        request: Request<pb::ListFilesRequest>,
    ) -> Result<Response<pb::ListFilesResponse>, Status> {
        let guard = use_guard(&self.resolver, &request).await?;
        let body = request.into_inner();
        let files = self
            .files
            .process(ListFiles {
                guard,
                session: session(body.session_id.as_deref())?,
                path: body.path,
            })
            .await?;
        Ok(Response::new(pb::ListFilesResponse {
            files: files.into_iter().map(entry).collect(),
        }))
    }

    #[tracing::instrument(name = "grpc:FileService.ReadFile", skip_all, err, fields(identity = tracing::field::Empty))]
    async fn read_file(
        &self,
        request: Request<pb::FileRequest>,
    ) -> Result<Response<pb::FileContent>, Status> {
        let guard = use_guard(&self.resolver, &request).await?;
        let body = request.into_inner();
        let data = self
            .files
            .process(ReadFile {
                guard,
                session: session(body.session_id.as_deref())?,
                path: body.path,
            })
            .await?;
        Ok(Response::new(pb::FileContent {
            data: data.to_vec(),
        }))
    }

    #[tracing::instrument(name = "grpc:FileService.WriteFile", skip_all, err, fields(identity = tracing::field::Empty))]
    async fn write_file(
        &self,
        request: Request<pb::WriteFileRequest>,
    ) -> Result<Response<pb::FileEntry>, Status> {
        let guard = use_guard(&self.resolver, &request).await?;
        let body = request.into_inner();
        let written = self
            .files
            .process(WriteFile {
                guard,
                session: session(body.session_id.as_deref())?,
                path: body.path,
                body: Bytes::from(body.data),
            })
            .await?;
        Ok(Response::new(entry(written)))
    }

    #[tracing::instrument(name = "grpc:FileService.UploadFile", skip_all, err, fields(identity = tracing::field::Empty))]
    async fn upload_file(
        &self,
        request: Request<pb::UploadFileRequest>,
    ) -> Result<Response<pb::FileEntry>, Status> {
        let guard = use_guard(&self.resolver, &request).await?;
        let body = request.into_inner();
        let uploaded = self
            .files
            .process(UploadFile {
                guard,
                session: session_id(&body.session_id)?,
                filename: body.filename,
                body: Bytes::from(body.data),
            })
            .await?;
        Ok(Response::new(entry(uploaded)))
    }

    #[tracing::instrument(name = "grpc:FileService.DeleteFile", skip_all, err, fields(identity = tracing::field::Empty))]
    async fn delete_file(
        &self,
        request: Request<pb::FileRequest>,
    ) -> Result<Response<pb::DeleteFileResponse>, Status> {
        let guard = use_guard(&self.resolver, &request).await?;
        let body = request.into_inner();
        let deleted = self
            .files
            .process(DeleteFile {
                guard,
                session: session(body.session_id.as_deref())?,
                path: body.path,
            })
            .await?;
        Ok(Response::new(pb::DeleteFileResponse { deleted }))
    }
}
