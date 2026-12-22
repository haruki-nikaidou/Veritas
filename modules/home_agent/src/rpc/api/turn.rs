//! `app.home_agent.api.TurnService`.

use super::session::{approval_event, failure};
use super::{session_id, use_guard};
use crate::entities::redis::turn::TurnChunk;
use crate::services::turn::{
    CancelTurn, DecideApproval, SendMessage, SubscribeTurn, TurnId, TurnService, TurnSubscription,
};
use app_protobuf::home_agent::api as pb;
use app_protobuf::home_agent::api::turn_service_server::TurnService as TurnApi;
use base::rpc::convert::uuid;
use kanau::processor::Processor;
use membership::services::resolver::PermissionResolver;
use std::pin::Pin;
use tokio::sync::mpsc;
use tokio_stream::Stream;
use tokio_stream::wrappers::ReceiverStream;
use tokio_util::sync::CancellationToken;
use tonic::{Request, Response, Status};

/// How many events wait for a slow follower before reading pauses.
const BUFFERED_EVENTS: usize = 64;

/// The turns over gRPC.
#[derive(Clone)]
pub struct TurnRpc {
    turns: TurnService,
    resolver: PermissionResolver,
    /// Cancelled when the server shuts down: open streams end then.
    shutdown: CancellationToken,
}

impl TurnRpc {
    pub const fn new(
        turns: TurnService,
        resolver: PermissionResolver,
        shutdown: CancellationToken,
    ) -> Self {
        Self {
            turns,
            resolver,
            shutdown,
        }
    }
}

fn started(turn: TurnId) -> pb::TurnStarted {
    pb::TurnStarted {
        turn_id: turn.0.to_string(),
    }
}

fn event(chunk: TurnChunk) -> pb::TurnEvent {
    use pb::turn_event::Event;
    let event = match chunk {
        TurnChunk::Started => Event::Started(pb::Started {}),
        TurnChunk::Compacted => Event::Compacted(pb::Compacted {}),
        TurnChunk::Text(text) => Event::TextDelta(text),
        TurnChunk::Reasoning(text) => Event::ReasoningDelta(text),
        TurnChunk::ToolCall {
            call_id,
            name,
            arguments_json,
        } => Event::ToolCall(pb::ToolCallStarted {
            call_id,
            name,
            arguments_json,
        }),
        TurnChunk::ToolResult {
            call_id,
            output,
            is_error,
        } => Event::ToolResult(pb::ToolCallResult {
            call_id,
            output,
            is_error,
        }),
        TurnChunk::TurnRetried => Event::TurnRetried(pb::TurnRetried {}),
        TurnChunk::ApprovalRequested {
            approval_id,
            toolset,
            op,
            args_json,
        } => Event::ApprovalRequested(approval_event(approval_id, toolset, op, args_json)),
        TurnChunk::Completed => Event::Completed(pb::Completed {}),
        TurnChunk::Failed(reason) => Event::Failed(failure(reason).into()),
        TurnChunk::Cancelled => Event::Cancelled(pb::Cancelled {}),
        TurnChunk::Titled(title) => Event::Titled(title),
    };
    pb::TurnEvent { event: Some(event) }
}

/// Send `subscription`'s events to `sender` until the turn ends, the
/// follower hangs up or the server shuts down.
async fn forward(
    mut subscription: TurnSubscription,
    sender: mpsc::Sender<Result<pb::TurnEvent, Status>>,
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
                tracing::warn!(%error, "following a turn failed");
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
impl TurnApi for TurnRpc {
    type SubscribeTurnStream = Pin<Box<dyn Stream<Item = Result<pb::TurnEvent, Status>> + Send>>;

    #[tracing::instrument(name = "grpc:TurnService.SendMessage", skip_all, err, fields(identity = tracing::field::Empty))]
    async fn send_message(
        &self,
        request: Request<pb::SendMessageRequest>,
    ) -> Result<Response<pb::TurnStarted>, Status> {
        let guard = use_guard(&self.resolver, &request).await?;
        let body = request.into_inner();
        let turn = self
            .turns
            .process(SendMessage {
                guard,
                session: session_id(&body.session_id)?,
                text: body.text,
                attachments: body.attachments,
            })
            .await?;
        Ok(Response::new(started(turn)))
    }

    #[tracing::instrument(name = "grpc:TurnService.DecideApproval", skip_all, err, fields(identity = tracing::field::Empty))]
    async fn decide_approval(
        &self,
        request: Request<pb::DecideApprovalRequest>,
    ) -> Result<Response<pb::TurnStarted>, Status> {
        let guard = use_guard(&self.resolver, &request).await?;
        let body = request.into_inner();
        let turn = self
            .turns
            .process(DecideApproval {
                guard,
                session: session_id(&body.session_id)?,
                approval: uuid(&body.approval_id)?,
                approve: body.approve,
            })
            .await?;
        Ok(Response::new(started(turn)))
    }

    #[tracing::instrument(name = "grpc:TurnService.CancelTurn", skip_all, err, fields(identity = tracing::field::Empty))]
    async fn cancel_turn(
        &self,
        request: Request<pb::CancelTurnRequest>,
    ) -> Result<Response<pb::CancelTurnResponse>, Status> {
        let guard = use_guard(&self.resolver, &request).await?;
        let session = session_id(&request.get_ref().session_id)?;
        self.turns.process(CancelTurn { guard, session }).await?;
        Ok(Response::new(pb::CancelTurnResponse {}))
    }

    #[tracing::instrument(name = "grpc:TurnService.SubscribeTurn", skip_all, err, fields(identity = tracing::field::Empty))]
    async fn subscribe_turn(
        &self,
        request: Request<pb::SubscribeTurnRequest>,
    ) -> Result<Response<Self::SubscribeTurnStream>, Status> {
        let guard = use_guard(&self.resolver, &request).await?;
        let body = request.into_inner();
        let subscription = self
            .turns
            .process(SubscribeTurn {
                guard,
                session: session_id(&body.session_id)?,
                turn: TurnId(uuid(&body.turn_id)?),
                from: body.from_index,
            })
            .await?;
        let (sender, receiver) = mpsc::channel(BUFFERED_EVENTS);
        tokio::spawn(forward(subscription, sender, self.shutdown.clone()));
        Ok(Response::new(Box::pin(ReceiverStream::new(receiver))))
    }
}
