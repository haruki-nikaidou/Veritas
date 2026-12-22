//! `app.stream.api.IntakeService`: browser uploads and the queue.

use super::convert::submission;
use crate::entities::db::episode::EpisodeId;
use crate::services::Manage;
use crate::services::submission::{
    BeginUpload, DismissSubmission, ListSubmissions, SubmissionService,
};
use app_protobuf::stream::api as pb;
use app_protobuf::stream::api::intake_service_server::IntakeService as IntakeApi;
use app_protobuf::stream::api::upload_video_request::Part;
use base::rpc::convert::uuid;
use base::rpc::guard;
use bytes::Bytes;
use kanau::processor::Processor;
use membership::services::resolver::PermissionResolver;
use rebac::Organization;
use tokio_stream::StreamExt;
use tonic::{Request, Response, Status, Streaming};

/// Uploads and the queue over gRPC.
#[derive(Clone)]
pub struct IntakeRpc {
    submissions: SubmissionService,
    resolver: PermissionResolver,
}

impl IntakeRpc {
    pub const fn new(submissions: SubmissionService, resolver: PermissionResolver) -> Self {
        Self {
            submissions,
            resolver,
        }
    }
}

#[tonic::async_trait]
impl IntakeApi for IntakeRpc {
    #[tracing::instrument(name = "grpc:IntakeService.UploadVideo", skip_all, err, fields(identity = tracing::field::Empty))]
    async fn upload_video(
        &self,
        request: Request<Streaming<pb::UploadVideoRequest>>,
    ) -> Result<Response<pb::Submission>, Status> {
        let caller = base::rpc::caller(&request)?;
        let mut messages = request.into_inner();
        let Some(pb::UploadVideoRequest {
            part: Some(Part::Start(start)),
        }) = messages.message().await?
        else {
            return Err(Status::invalid_argument("the first message must be start"));
        };
        let episode = EpisodeId(uuid(&start.episode_id)?);
        let declared = u64::try_from(start.size_bytes)
            .map_err(|_| Status::invalid_argument("negative size"))?;
        let guard = guard::<_, Manage>(&self.resolver, caller, Organization).await?;
        let started = self
            .submissions
            .process(BeginUpload {
                guard,
                episode,
                size_bytes: declared,
            })
            .await?;
        let mut total = 0_u64;
        let chunks = messages.map(move |message| {
            let message = message.map_err(std::io::Error::other)?;
            match message.part {
                Some(Part::Data(data)) => {
                    total = total.saturating_add(data.len() as u64);
                    if total > declared {
                        return Err(std::io::Error::other("more bytes than declared"));
                    }
                    Ok(Bytes::from(data))
                }
                _ => Err(std::io::Error::other(
                    "a message after start that is not data",
                )),
            }
        });
        let queued = self.submissions.receive_upload(&started, chunks).await?;
        Ok(Response::new(submission(queued)))
    }

    #[tracing::instrument(name = "grpc:IntakeService.ListSubmissions", skip_all, err, fields(identity = tracing::field::Empty))]
    async fn list_submissions(
        &self,
        request: Request<pb::ListSubmissionsRequest>,
    ) -> Result<Response<pb::ListSubmissionsResponse>, Status> {
        let caller = base::rpc::caller(&request)?;
        let guard = guard::<_, Manage>(&self.resolver, caller, Organization).await?;
        let (rows, agent_online) = self.submissions.process(ListSubmissions { guard }).await?;
        Ok(Response::new(pb::ListSubmissionsResponse {
            submissions: rows.into_iter().map(submission).collect(),
            agent_online,
        }))
    }

    #[tracing::instrument(name = "grpc:IntakeService.DismissSubmission", skip_all, err, fields(identity = tracing::field::Empty))]
    async fn dismiss_submission(
        &self,
        request: Request<pb::DismissSubmissionRequest>,
    ) -> Result<Response<()>, Status> {
        let caller = base::rpc::caller(&request)?;
        let id = uuid(&request.get_ref().id)?;
        let guard = guard::<_, Manage>(&self.resolver, caller, Organization).await?;
        self.submissions
            .process(DismissSubmission { guard, id })
            .await?;
        Ok(Response::new(()))
    }
}
