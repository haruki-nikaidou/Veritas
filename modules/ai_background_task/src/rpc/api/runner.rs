//! `app.ai_background_task.api.RunnerService`: the task runner's calls.

use crate::error::Error;
use crate::model::Failure;
use crate::services::RunnerRule;
use crate::services::runner::{Claim, Finish, Outcome, Report, ReserveOutputs, TaskOrder};
use crate::services::task::TaskService;
use app_protobuf::ai_background_task::api as pb;
use app_protobuf::ai_background_task::api::runner_service_server::RunnerService as RunnerApi;
use base::rpc::convert::uuid;
use base::rpc::guard;
use kanau::processor::Processor;
use membership::services::resolver::PermissionResolver;
use rebac::Organization;
use tonic::{Request, Response, Status};

/// The runner's calls over gRPC.
#[derive(Clone)]
pub struct RunnerRpc {
    tasks: TaskService,
    resolver: PermissionResolver,
}

impl RunnerRpc {
    pub const fn new(tasks: TaskService, resolver: PermissionResolver) -> Self {
        Self { tasks, resolver }
    }
}

fn task(order: TaskOrder) -> pb::Task {
    pb::Task {
        id: order.id.to_string(),
        lease_id: order.lease.to_string(),
        job: Some(order.job.into()),
        inputs: order
            .inputs
            .into_iter()
            .map(|(name, objects)| pb::Input {
                name,
                objects: objects
                    .into_iter()
                    .map(|object| pb::InputObject {
                        path: object.rel,
                        bucket_path: object.bucket_path,
                        size_bytes: i64::try_from(object.size_bytes).unwrap_or(i64::MAX),
                    })
                    .collect(),
            })
            .collect(),
    }
}

/// The outcome a finish request states; `InvalidInput` without one.
fn outcome(outcome: Option<pb::finish_task_request::Outcome>) -> Result<Outcome, Error> {
    use pb::finish_task_request::Outcome as Wire;
    match outcome {
        Some(Wire::Succeeded(())) => Ok(Outcome::Succeeded),
        Some(Wire::Cancelled(())) => Ok(Outcome::Cancelled),
        Some(Wire::Failed(failed)) => {
            let failure = pb::Failure::try_from(failed.failure)
                .ok()
                .and_then(|failure| Failure::try_from(failure).ok())
                .ok_or(base::Error::InvalidInput)?;
            Ok(Outcome::Failed {
                failure,
                exit_code: failed.exit_code,
            })
        }
        None => Err(base::Error::InvalidInput.into()),
    }
}

#[tonic::async_trait]
impl RunnerApi for RunnerRpc {
    #[tracing::instrument(name = "grpc:RunnerService.ClaimTask", skip_all, err, fields(identity = tracing::field::Empty))]
    async fn claim_task(
        &self,
        request: Request<pb::ClaimTaskRequest>,
    ) -> Result<Response<pb::ClaimTaskResponse>, Status> {
        let caller = base::rpc::caller(&request)?;
        let guard = guard::<_, RunnerRule>(&self.resolver, caller, Organization).await?;
        let order = self
            .tasks
            .process(Claim {
                guard,
                version: request.into_inner().runner_version,
            })
            .await?;
        Ok(Response::new(pb::ClaimTaskResponse {
            task: order.map(task),
        }))
    }

    #[tracing::instrument(name = "grpc:RunnerService.ReportProgress", skip_all, err, fields(identity = tracing::field::Empty))]
    async fn report_progress(
        &self,
        request: Request<pb::ReportProgressRequest>,
    ) -> Result<Response<pb::ReportProgressResponse>, Status> {
        let caller = base::rpc::caller(&request)?;
        let request = request.into_inner();
        let (task, lease) = (uuid(&request.task_id)?, uuid(&request.lease_id)?);
        let guard = guard::<_, RunnerRule>(&self.resolver, caller, Organization).await?;
        let cancel = self
            .tasks
            .process(Report {
                guard,
                task,
                lease,
                progress: request.progress,
                log_tail: request.log_tail,
            })
            .await?;
        Ok(Response::new(pb::ReportProgressResponse { cancel }))
    }

    #[tracing::instrument(name = "grpc:RunnerService.ReserveOutputs", skip_all, err, fields(identity = tracing::field::Empty))]
    async fn reserve_outputs(
        &self,
        request: Request<pb::ReserveOutputsRequest>,
    ) -> Result<Response<pb::ReserveOutputsResponse>, Status> {
        let caller = base::rpc::caller(&request)?;
        let request = request.into_inner();
        let (task, lease) = (uuid(&request.task_id)?, uuid(&request.lease_id)?);
        let outputs = request
            .outputs
            .into_iter()
            .map(|output| {
                u64::try_from(output.size_bytes)
                    .map(|size| (output.path, size))
                    .map_err(|_| base::Error::InvalidInput)
            })
            .collect::<Result<Vec<_>, _>>()?;
        let guard = guard::<_, RunnerRule>(&self.resolver, caller, Organization).await?;
        let reserved = self
            .tasks
            .process(ReserveOutputs {
                guard,
                task,
                lease,
                outputs,
            })
            .await?;
        Ok(Response::new(pb::ReserveOutputsResponse {
            outputs: reserved
                .into_iter()
                .map(|(path, bucket_path)| pb::ReservedOutput { path, bucket_path })
                .collect(),
        }))
    }

    #[tracing::instrument(name = "grpc:RunnerService.FinishTask", skip_all, err, fields(identity = tracing::field::Empty))]
    async fn finish_task(
        &self,
        request: Request<pb::FinishTaskRequest>,
    ) -> Result<Response<()>, Status> {
        let caller = base::rpc::caller(&request)?;
        let request = request.into_inner();
        let (task, lease) = (uuid(&request.task_id)?, uuid(&request.lease_id)?);
        let outcome = outcome(request.outcome)?;
        let guard = guard::<_, RunnerRule>(&self.resolver, caller, Organization).await?;
        self.tasks
            .process(Finish {
                guard,
                task,
                lease,
                outcome,
                log_tail: request.log_tail,
            })
            .await?;
        Ok(Response::new(()))
    }
}
