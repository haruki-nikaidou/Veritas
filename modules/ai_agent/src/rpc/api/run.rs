//! `app.ai_agent.api.RunService`: a member follows its runs.

use crate::entities::redis::run::{FailureReason, RunChunk};
use crate::services::run::{AgentService, RunId, RunSubscription, SubscribeRun};
use app_protobuf::ai_agent::api as pb;
use app_protobuf::ai_agent::api::run_service_server::RunService as RunApi;
use base::Error;
use base::rpc::convert::uuid;
use base::rpc::guard;
use kanau::processor::Processor;
use membership::entities::db::member::MemberId;
use membership::services::access::MemberObject;
use membership::services::resolver::PermissionResolver;
use rebac::{IsSelf, Subject};
use std::pin::Pin;
use tokio::sync::mpsc;
use tokio_stream::Stream;
use tokio_stream::wrappers::ReceiverStream;
use tokio_util::sync::CancellationToken;
use tonic::{Request, Response, Status};

/// How many events wait for a slow follower before the run's reading
/// pauses.
const BUFFERED_EVENTS: usize = 64;

/// The runs over gRPC.
#[derive(Clone)]
pub struct RunRpc {
    agents: AgentService,
    resolver: PermissionResolver,
    /// Cancelled when the server shuts down: open streams end then.
    shutdown: CancellationToken,
}

impl RunRpc {
    pub const fn new(
        agents: AgentService,
        resolver: PermissionResolver,
        shutdown: CancellationToken,
    ) -> Self {
        Self {
            agents,
            resolver,
            shutdown,
        }
    }
}

fn failure(reason: FailureReason) -> pb::FailureReason {
    match reason {
        FailureReason::BudgetExhausted => pb::FailureReason::BudgetExhausted,
        FailureReason::Provider => pb::FailureReason::Provider,
        FailureReason::MaxTurns => pb::FailureReason::MaxTurns,
        FailureReason::Internal => pb::FailureReason::Internal,
    }
}

fn event(chunk: RunChunk) -> pb::RunEvent {
    use pb::run_event::Event;
    let event = match chunk {
        RunChunk::Text(text) => Event::TextDelta(text),
        RunChunk::Reasoning(text) => Event::ReasoningDelta(text),
        RunChunk::ToolCall {
            call_id,
            name,
            arguments_json,
        } => Event::ToolCall(pb::ToolCall {
            call_id,
            name,
            arguments_json,
        }),
        RunChunk::ToolResult { call_id } => Event::ToolResult(pb::ToolResult { call_id }),
        RunChunk::TurnRetried => Event::TurnRetried(pb::TurnRetried {}),
        RunChunk::Completed { output } => Event::Completed(pb::Completed { output }),
        RunChunk::Failed(reason) => Event::Failed(pb::Failed {
            reason: failure(reason).into(),
        }),
    };
    pb::RunEvent { event: Some(event) }
}

/// Send `subscription`'s chunks to `sender` until the run ends, the
/// follower hangs up or the server shuts down.
async fn forward(
    mut subscription: RunSubscription,
    sender: mpsc::Sender<Result<pb::RunEvent, Status>>,
    shutdown: CancellationToken,
) {
    loop {
        let next = tokio::select! {
            () = shutdown.cancelled() => break,
            next = subscription.next() => next,
        };
        let item = match next {
            Ok(Some(chunk)) => Ok(event(chunk)),
            Ok(None) => break,
            Err(error) => {
                tracing::warn!(%error, "following a run failed");
                Err(Status::from(error))
            }
        };
        let failed = item.is_err();
        if sender.send(item).await.is_err() || failed {
            break;
        }
    }
}

#[tonic::async_trait]
impl RunApi for RunRpc {
    type SubscribeRunStream = Pin<Box<dyn Stream<Item = Result<pb::RunEvent, Status>> + Send>>;

    #[tracing::instrument(skip_all, err)]
    async fn subscribe_run(
        &self,
        request: Request<pb::SubscribeRunRequest>,
    ) -> Result<Response<Self::SubscribeRunStream>, Status> {
        let caller = base::rpc::caller(&request)?;
        let run = RunId(uuid(&request.get_ref().run_id)?);
        let from = request.get_ref().from_index;
        let Subject::Member(member) = caller.subject() else {
            return Err(Error::NotFound.into());
        };
        let guard = guard::<_, IsSelf<PermissionResolver>>(
            &self.resolver,
            caller,
            MemberObject(MemberId(member)),
        )
        .await?;
        let subscription = self
            .agents
            .process(SubscribeRun { guard, run, from })
            .await?;
        let (sender, receiver) = mpsc::channel(BUFFERED_EVENTS);
        tokio::spawn(forward(subscription, sender, self.shutdown.clone()));
        Ok(Response::new(Box::pin(ReceiverStream::new(receiver))))
    }
}
