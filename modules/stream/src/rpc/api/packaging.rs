//! `app.stream.api.PackagingService`: the stream agent's calls.

use crate::error::Error;
use crate::model::{Chapter, Failure, Refusal, Track};
use crate::services::AgentRule;
use crate::services::packaging::{Claim, Finish, Outcome, Report, WorkOrder};
use crate::services::submission::SubmissionService;
use app_protobuf::stream::api as pb;
use app_protobuf::stream::api::packaging_service_server::PackagingService as PackagingApi;
use base::rpc::convert::uuid;
use base::rpc::guard;
use kanau::processor::Processor;
use membership::services::resolver::PermissionResolver;
use rebac::Organization;
use tonic::{Request, Response, Status};

/// The agent's calls over gRPC.
#[derive(Clone)]
pub struct PackagingRpc {
    submissions: SubmissionService,
    resolver: PermissionResolver,
}

impl PackagingRpc {
    pub const fn new(submissions: SubmissionService, resolver: PermissionResolver) -> Self {
        Self {
            submissions,
            resolver,
        }
    }
}

fn work(order: WorkOrder) -> pb::Work {
    pb::Work {
        submission_id: order.id.to_string(),
        lease_id: order.lease.to_string(),
        source_path: order.source_path,
        size_bytes: i64::try_from(order.size_bytes).unwrap_or(i64::MAX),
        output_prefix: order.output_prefix,
    }
}

/// The outcome a finish request states; `InvalidInput` without one or with
/// a value that is not one.
fn outcome(outcome: Option<pb::finish_submission_request::Outcome>) -> Result<Outcome, Error> {
    use pb::finish_submission_request::Outcome as Wire;
    let invalid = || Error::from(base::Error::InvalidInput);
    match outcome {
        Some(Wire::Packaged(packaged)) => Ok(Outcome::Packaged {
            duration_ms: u64::try_from(packaged.duration_ms).map_err(|_| invalid())?,
            tracks: packaged
                .tracks
                .into_iter()
                .map(Track::try_from)
                .collect::<Result<_, _>>()
                .map_err(|()| invalid())?,
            chapters: packaged
                .chapters
                .into_iter()
                .map(Chapter::try_from)
                .collect::<Result<_, _>>()
                .map_err(|()| invalid())?,
            thumbnail: packaged.thumbnail,
        }),
        Some(Wire::Refused(refused)) => {
            let refusal = pb::Refusal::try_from(refused.refusal)
                .ok()
                .and_then(|refusal| Refusal::try_from(refusal).ok())
                .ok_or_else(invalid)?;
            Ok(Outcome::Refused {
                refusal,
                detail: refused.detail,
            })
        }
        Some(Wire::Failed(failure)) => {
            let failure = pb::Failure::try_from(failure)
                .ok()
                .and_then(|failure| Failure::try_from(failure).ok())
                .ok_or_else(invalid)?;
            Ok(Outcome::Failed(failure))
        }
        None => Err(invalid()),
    }
}

#[tonic::async_trait]
impl PackagingApi for PackagingRpc {
    #[tracing::instrument(name = "grpc:PackagingService.ClaimSubmission", skip_all, err, fields(identity = tracing::field::Empty))]
    async fn claim_submission(
        &self,
        request: Request<pb::ClaimSubmissionRequest>,
    ) -> Result<Response<pb::ClaimSubmissionResponse>, Status> {
        let caller = base::rpc::caller(&request)?;
        let guard = guard::<_, AgentRule>(&self.resolver, caller, Organization).await?;
        let order = self
            .submissions
            .process(Claim {
                guard,
                version: request.into_inner().agent_version,
            })
            .await?;
        Ok(Response::new(pb::ClaimSubmissionResponse {
            work: order.map(work),
        }))
    }

    #[tracing::instrument(name = "grpc:PackagingService.ReportProgress", skip_all, err, fields(identity = tracing::field::Empty))]
    async fn report_progress(
        &self,
        request: Request<pb::ReportProgressRequest>,
    ) -> Result<Response<()>, Status> {
        let caller = base::rpc::caller(&request)?;
        let request = request.into_inner();
        let (submission, lease) = (uuid(&request.submission_id)?, uuid(&request.lease_id)?);
        let guard = guard::<_, AgentRule>(&self.resolver, caller, Organization).await?;
        self.submissions
            .process(Report {
                guard,
                submission,
                lease,
                progress: request.progress,
            })
            .await?;
        Ok(Response::new(()))
    }

    #[tracing::instrument(name = "grpc:PackagingService.FinishSubmission", skip_all, err, fields(identity = tracing::field::Empty))]
    async fn finish_submission(
        &self,
        request: Request<pb::FinishSubmissionRequest>,
    ) -> Result<Response<()>, Status> {
        let caller = base::rpc::caller(&request)?;
        let request = request.into_inner();
        let (submission, lease) = (uuid(&request.submission_id)?, uuid(&request.lease_id)?);
        let outcome = outcome(request.outcome)?;
        let guard = guard::<_, AgentRule>(&self.resolver, caller, Organization).await?;
        self.submissions
            .process(Finish {
                guard,
                submission,
                lease,
                outcome,
            })
            .await?;
        Ok(Response::new(()))
    }
}
