//! `app.torrent.api.AgentService`: the stream the torrent agent holds.

use crate::model::{AgentMessage, HELLO_TIMEOUT, LINK_IDLE_TIMEOUT};
use crate::services::AgentRule;
use crate::services::hub::LinkId;
use crate::services::link::{AgentLinkService, Attach, Detach, Receive};
use app_protobuf::torrent::api as pb;
use app_protobuf::torrent::api::agent_service_server::AgentService as AgentApi;
use base::rpc::guard;
use kanau::processor::Processor;
use membership::services::resolver::PermissionResolver;
use rebac::Organization;
use std::pin::Pin;
use tokio_stream::wrappers::ReceiverStream;
use tokio_stream::{Stream, StreamExt};
use tokio_util::sync::CancellationToken;
use tonic::{Request, Response, Status, Streaming};

/// The agent link over gRPC.
#[derive(Clone)]
pub struct AgentRpc {
    link: AgentLinkService,
    resolver: PermissionResolver,
    /// Cancelled when the server shuts down: open streams end then, so the
    /// graceful shutdown does not wait for the agent to hang up.
    shutdown: CancellationToken,
}

impl AgentRpc {
    pub const fn new(
        link: AgentLinkService,
        resolver: PermissionResolver,
        shutdown: CancellationToken,
    ) -> Self {
        Self {
            link,
            resolver,
            shutdown,
        }
    }

    /// Take in what the agent sends on `link` until the stream ends, goes
    /// quiet, breaks or is replaced, or the server shuts down; then detach
    /// the link, which ends the commands going down.
    async fn receive(self, link: LinkId, mut inbound: Streaming<pb::AgentMessage>) {
        loop {
            let received = tokio::select! {
                () = self.shutdown.cancelled() => break,
                received = tokio::time::timeout(LINK_IDLE_TIMEOUT, inbound.message()) => received,
            };
            let message = match received {
                Ok(Ok(Some(message))) => message,
                Ok(Ok(None)) => break,
                Ok(Err(status)) => {
                    tracing::info!(%status, "the torrent agent's stream broke");
                    break;
                }
                Err(_) => {
                    tracing::warn!("the torrent agent went quiet");
                    break;
                }
            };
            let Ok(message) = AgentMessage::try_from(message) else {
                tracing::warn!("the torrent agent sent a malformed message");
                break;
            };
            // The failure is logged by the service.
            if self.link.process(Receive { link, message }).await.is_err() {
                break;
            }
        }
        // Infallible but for its signature.
        let _ = self.link.process(Detach { link }).await;
    }
}

#[tonic::async_trait]
impl AgentApi for AgentRpc {
    type LinkStream = Pin<Box<dyn Stream<Item = Result<pb::ServerMessage, Status>> + Send>>;

    #[tracing::instrument(name = "grpc:AgentService.Link", skip_all, err, fields(identity = tracing::field::Empty))]
    async fn link(
        &self,
        request: Request<Streaming<pb::AgentMessage>>,
    ) -> Result<Response<Self::LinkStream>, Status> {
        // The call was authenticated when the stream opened; the rule is
        // proven once, for the life of the link.
        let caller = base::rpc::caller(&request)?;
        let guard = guard::<_, AgentRule>(&self.resolver, caller, Organization).await?;

        let mut inbound = request.into_inner();
        let first = tokio::time::timeout(HELLO_TIMEOUT, inbound.message())
            .await
            .map_err(|_| Status::invalid_argument("expected hello"))??;
        let Some(pb::agent_message::Body::Hello(hello)) = first.and_then(|message| message.body)
        else {
            return Err(Status::invalid_argument("expected hello"));
        };

        let attached = self
            .link
            .process(Attach {
                guard,
                hello: hello.into(),
            })
            .await?;
        // Not in this call's span: the link lasts for days. What a message
        // sets off, and the end, are traces of their own.
        tokio::spawn(self.clone().receive(attached.link, inbound));

        // Ends when the link is detached or replaced: its sender is dropped.
        let commands = ReceiverStream::new(attached.commands)
            .map(|issued| Ok(pb::ServerMessage::from(issued)));
        Ok(Response::new(Box::pin(commands)))
    }
}
