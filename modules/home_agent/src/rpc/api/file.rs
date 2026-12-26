//! `app.home_agent.api.FileService`.

use super::{session_id, use_guard};
use crate::entities::db::session::SessionId;
use crate::services::files::{
    DeleteDirectory, DeleteFile, DownloadFile, FilesService, ListFiles, UploadFile, WriteFile,
};
use agent_fs::{Child, Entry};
use app_protobuf::home_agent::api as pb;
use app_protobuf::home_agent::api::file_service_server::FileService as FileApi;
use base::rpc::convert::timestamp;
use bytes::Bytes;
use kanau::processor::Processor;
use membership::services::resolver::PermissionResolver;
use service_storage::services::transfer::ObjectReader;
use std::pin::Pin;
use tokio::sync::mpsc;
use tokio_stream::Stream;
use tokio_stream::wrappers::ReceiverStream;
use tokio_util::sync::CancellationToken;
use tonic::{Request, Response, Status};
use tracing::Instrument;

/// The most bytes of a file one message of a download carries.
const PIECE_BYTES: usize = 1024 * 1024;

/// How many messages of a download wait for a slow reader before reading
/// pauses.
const BUFFERED_PIECES: usize = 2;

/// The agent's files over gRPC.
#[derive(Clone)]
pub struct FileRpc {
    files: FilesService,
    resolver: PermissionResolver,
    /// Cancelled when the server shuts down: downloads fail then.
    shutdown: CancellationToken,
}

impl FileRpc {
    pub const fn new(
        files: FilesService,
        resolver: PermissionResolver,
        shutdown: CancellationToken,
    ) -> Self {
        Self {
            files,
            resolver,
            shutdown,
        }
    }
}

type DownloadSender = mpsc::Sender<Result<pb::DownloadFileResponse, Status>>;

/// Send `part`, the first of `file`, and the parts after it to `sender`,
/// until the end of the file or the reader hangs up.
async fn send_parts(
    mut file: ObjectReader,
    mut part: Option<Bytes>,
    sender: &DownloadSender,
) -> Result<(), Status> {
    while let Some(mut rest) = part {
        while !rest.is_empty() {
            let data = rest.split_to(rest.len().min(PIECE_BYTES));
            let piece = pb::DownloadFileResponse { data };
            if sender.send(Ok(piece)).await.is_err() {
                return Ok(());
            }
        }
        part = file
            .next()
            .await
            .inspect_err(|error| tracing::warn!(%error, "a download was cut short"))?;
    }
    Ok(())
}

/// [`send_parts`], ending in an error when it fails or the server shuts
/// down: a file cut short never looks whole.
async fn forward(
    file: ObjectReader,
    first: Option<Bytes>,
    sender: DownloadSender,
    shutdown: CancellationToken,
) {
    let sent = tokio::select! {
        () = shutdown.cancelled() => Err(Status::unavailable("the server is shutting down")),
        sent = send_parts(file, first, &sender) => sent,
    };
    if let Err(status) = sent {
        let _ = sender.send(Err(status)).await;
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
    type DownloadFileStream =
        Pin<Box<dyn Stream<Item = Result<pb::DownloadFileResponse, Status>> + Send>>;

    #[tracing::instrument(name = "grpc:FileService.ListFiles", skip_all, err, fields(identity = tracing::field::Empty))]
    async fn list_files(
        &self,
        request: Request<pb::ListFilesRequest>,
    ) -> Result<Response<pb::ListFilesResponse>, Status> {
        let guard = use_guard(&self.resolver, &request).await?;
        let body = request.into_inner();
        let children = self
            .files
            .process(ListFiles {
                guard,
                session: session(body.session_id.as_deref())?,
                path: body.path,
            })
            .await?;
        let mut listed = pb::ListFilesResponse::default();
        for child in children {
            match child {
                Child::File(file) => listed.files.push(entry(file)),
                Child::Directory(path) => listed.directories.push(path),
            }
        }
        Ok(Response::new(listed))
    }

    #[tracing::instrument(name = "grpc:FileService.DownloadFile", skip_all, err, fields(identity = tracing::field::Empty))]
    async fn download_file(
        &self,
        request: Request<pb::FileRequest>,
    ) -> Result<Response<Self::DownloadFileStream>, Status> {
        let guard = use_guard(&self.resolver, &request).await?;
        let body = request.into_inner();
        let mut file = self
            .files
            .process(DownloadFile {
                guard,
                session: session(body.session_id.as_deref())?,
                path: body.path,
            })
            .await?;
        // Read before answering: a bucket that fails refuses the call
        // rather than cutting the download short.
        let first = file.next().await?;
        let (sender, receiver) = mpsc::channel(BUFFERED_PIECES);
        let span = telemetry::detached(tracing::info_span!(
            parent: None,
            "grpc:FileService.DownloadFile.forward"
        ));
        tokio::spawn(forward(file, first, sender, self.shutdown.clone()).instrument(span));
        Ok(Response::new(Box::pin(ReceiverStream::new(receiver))))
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

    #[tracing::instrument(name = "grpc:FileService.DeleteDirectory", skip_all, err, fields(identity = tracing::field::Empty))]
    async fn delete_directory(
        &self,
        request: Request<pb::FileRequest>,
    ) -> Result<Response<pb::DeleteDirectoryResponse>, Status> {
        let guard = use_guard(&self.resolver, &request).await?;
        let body = request.into_inner();
        let deleted = self
            .files
            .process(DeleteDirectory {
                guard,
                session: session(body.session_id.as_deref())?,
                path: body.path,
            })
            .await?;
        Ok(Response::new(pb::DeleteDirectoryResponse { deleted }))
    }
}
