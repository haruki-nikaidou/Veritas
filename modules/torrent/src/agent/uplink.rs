//! The link to `app-server`: one bidirectional stream, kept up for as long as
//! the agent runs.

use super::copy::Copies;
use super::merge::{SyncState, merge};
use super::qbit::{Poll, Version};
use super::sync::SyncData;
use crate::model::{
    AgentHello, AgentMessage, Command, CommandOutcome, IssuedCommand, MAX_MESSAGE_BYTES,
    StateUpdate,
};
use app_protobuf::torrent::api as pb;
use kanau::processor::Processor;
use object_store::ObjectStore;
use pb::agent_service_client::AgentServiceClient;
use std::convert::Infallible;
use std::fmt::Display;
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::mpsc;
use tokio::time::MissedTickBehavior;
use tokio_stream::wrappers::ReceiverStream;
use tokio_util::sync::CancellationToken;
use tonic::metadata::{Ascii, MetadataValue};
use tonic::transport::{ClientTlsConfig, Endpoint};
use tonic::{Request, Streaming};
use tracing::Instrument;
use url::Url;

/// The wait before the first reconnect; it doubles up to [`BACKOFF_MAX`].
const BACKOFF_MIN: Duration = Duration::from_secs(1);
const BACKOFF_MAX: Duration = Duration::from_secs(30);
/// Messages, and commands, that may wait for the other side.
const QUEUE: usize = 64;

pub struct AgentConfig {
    /// `app-server`'s `api` gRPC listener; `https` is dialled with TLS.
    pub api_url: Url,
    /// The secret of a service account holding `torrents.agent`.
    pub secret: String,
    /// How often qBittorrent is asked, and the state sent.
    pub poll_interval: Duration,
    /// The storage bucket copies upload to; `None`: copies fail.
    pub store: Option<Arc<dyn ObjectStore>>,
}

/// What the agent needs of qBittorrent. Implemented by everything that
/// processes the three inputs, so a test can stand in for it.
pub trait Qbittorrent:
    Processor<Poll, Output = SyncData, Error: Display + Send>
    + Processor<Version, Output = String, Error: Display + Send>
    + Processor<Command, Output = CommandOutcome, Error = Infallible>
    + Clone
    + Send
    + Sync
    + 'static
{
}

impl<T> Qbittorrent for T where
    T: Processor<Poll, Output = SyncData, Error: Display + Send>
        + Processor<Version, Output = String, Error: Display + Send>
        + Processor<Command, Output = CommandOutcome, Error = Infallible>
        + Clone
        + Send
        + Sync
        + 'static
{
}

/// Why a link ended, or never came up.
#[derive(Debug, thiserror::Error)]
enum LinkError {
    #[error("the API URL cannot be dialled: {0}")]
    Endpoint(#[source] tonic::transport::Error),
    #[error("connecting: {0}")]
    Connect(#[source] tonic::transport::Error),
    #[error("the server refused the link: {0}")]
    Refused(#[source] tonic::Status),
    #[error("the link broke: {0}")]
    Broken(#[source] tonic::Status),
    #[error("the server ended the link")]
    Closed,
}

/// Runs until `shutdown`: connect, serve the link, reconnect after a
/// backoff of 1 s doubling to 30 s (back to 1 s once a link was up). The
/// copies run beside, across links.
pub async fn run<Q: Qbittorrent>(config: AgentConfig, qbit: Q, shutdown: CancellationToken) {
    let mut token = match MetadataValue::try_from(format!("Bearer {}", config.secret)) {
        Ok(token) => token,
        Err(_) => {
            // No retry can mend it.
            tracing::error!("the agent secret cannot be sent in a header; not connecting");
            return;
        }
    };
    token.set_sensitive(true);
    let server = config.api_url.origin().ascii_serialization();
    let copies = Copies::default();
    tokio::spawn(
        copies
            .clone()
            .work(qbit.clone(), config.store.clone(), shutdown.clone()),
    );

    let mut backoff = BACKOFF_MIN;
    loop {
        let mut was_up = false;
        let reason = tokio::select! {
            () = shutdown.cancelled() => return,
            reason = session(&config, &token, &qbit, &copies, &mut was_up) => reason,
        };
        if was_up {
            backoff = BACKOFF_MIN;
        }
        tracing::warn!(%server, %reason, retry_in = ?backoff, "not linked to the server");
        tokio::select! {
            () = shutdown.cancelled() => return,
            () = tokio::time::sleep(backoff) => {}
        }
        backoff = backoff.saturating_mul(2).min(BACKOFF_MAX);
    }
}

/// One link, from dialling to its end. `was_up` is set once the server has
/// accepted it.
async fn session<Q: Qbittorrent>(
    config: &AgentConfig,
    token: &MetadataValue<Ascii>,
    qbit: &Q,
    copies: &Copies,
    was_up: &mut bool,
) -> LinkError {
    let (up, down) = match open(config, token).await {
        Ok(link) => link,
        Err(reason) => return reason,
    };
    *was_up = true;
    tracing::info!(
        server = %config.api_url.origin().ascii_serialization(),
        "linked to the server"
    );
    copies.attach(up.clone()).await;

    let (queue, queued) = mpsc::channel(QUEUE);
    // The parts share this task: when one ends, the others stop with it,
    // and dropping `up` and `down` closes the stream.
    let reason = tokio::select! {
        reason = receive(down, &up, queue) => reason,
        () = poll(qbit, config.poll_interval, &up) => LinkError::Closed,
        () = work(qbit, copies, queued, &up) => LinkError::Closed,
        () = copies.report(&up) => LinkError::Closed,
    };
    copies.detach(&up);
    reason
}

/// Dial the server and open the stream, `hello` first.
async fn open(
    config: &AgentConfig,
    token: &MetadataValue<Ascii>,
) -> Result<(mpsc::Sender<pb::AgentMessage>, Streaming<pb::ServerMessage>), LinkError> {
    let mut endpoint = Endpoint::from_shared(config.api_url.to_string())
        .map_err(LinkError::Endpoint)?
        .connect_timeout(Duration::from_secs(10))
        .http2_keep_alive_interval(Duration::from_secs(20))
        .keep_alive_timeout(Duration::from_secs(10))
        .keep_alive_while_idle(true);
    if config.api_url.scheme() == "https" {
        endpoint = endpoint
            .tls_config(ClientTlsConfig::new().with_enabled_roots())
            .map_err(LinkError::Endpoint)?;
    }
    let channel = endpoint.connect().await.map_err(LinkError::Connect)?;

    let token = token.clone();
    let mut client =
        AgentServiceClient::with_interceptor(channel, move |mut request: Request<()>| {
            request
                .metadata_mut()
                .insert("authorization", token.clone());
            Ok(request)
        })
        .max_decoding_message_size(MAX_MESSAGE_BYTES)
        .max_encoding_message_size(MAX_MESSAGE_BYTES);

    let (up, outbound) = mpsc::channel::<pb::AgentMessage>(QUEUE);
    let hello = AgentMessage::Hello(AgentHello {
        agent_version: env!("CARGO_PKG_VERSION").to_owned(),
    });
    // The queue is new and empty: this cannot fail, and does not wait.
    up.send(hello.into()).await.map_err(|_| LinkError::Closed)?;
    let down = client
        .link(ReceiverStream::new(outbound))
        .await
        .map_err(LinkError::Refused)?
        .into_inner();
    Ok((up, down))
}

/// Ask qBittorrent every `interval` and send what it said, changed or not:
/// the server takes the silence of a link for its death. Ends with the link.
async fn poll<Q: Qbittorrent>(qbit: &Q, interval: Duration, up: &mpsc::Sender<pb::AgentMessage>) {
    // `interval` refuses a period of zero.
    let mut ticker = tokio::time::interval(interval.max(Duration::from_millis(1)));
    ticker.set_missed_tick_behavior(MissedTickBehavior::Delay);
    let mut state = SyncState::default();
    let mut version = String::new();
    // Logged when it changes, not every tick.
    let mut reachable = None;
    loop {
        ticker.tick().await;
        let update = match ask(qbit, &mut state, &mut version).await {
            Ok(update) => {
                if reachable != Some(true) {
                    tracing::info!(%version, "qBittorrent is reachable");
                }
                update
            }
            Err(error) => {
                if reachable != Some(false) {
                    tracing::warn!(%error, "qBittorrent is unreachable");
                }
                // Asks for everything again, so the next answer is `full`.
                state = SyncState::default();
                StateUpdate::default()
            }
        };
        reachable = Some(update.qbittorrent_reachable);
        if up.send(AgentMessage::State(update).into()).await.is_err() {
            return;
        }
    }
}

/// One poll. The version is asked for with every full answer: that is when
/// qBittorrent may have been restarted as another one.
async fn ask<Q: Qbittorrent>(
    qbit: &Q,
    state: &mut SyncState,
    version: &mut String,
) -> Result<StateUpdate, String> {
    let data = Processor::<Poll>::process(qbit, Poll { rid: state.rid() })
        .await
        .map_err(|error| error.to_string())?;
    let mut update = merge(state, data);
    if update.full {
        *version = Processor::<Version>::process(qbit, Version)
            .await
            .map_err(|error| error.to_string())?;
    }
    update.qbittorrent_version = version.clone();
    Ok(update)
}

/// Queue every command of the server for [`work`]. Returns why the link
/// ended.
async fn receive(
    mut down: Streaming<pb::ServerMessage>,
    up: &mpsc::Sender<pb::AgentMessage>,
    queue: mpsc::Sender<IssuedCommand>,
) -> LinkError {
    loop {
        let message = match down.message().await {
            Ok(Some(message)) => message,
            Ok(None) => return LinkError::Closed,
            Err(status) => return LinkError::Broken(status),
        };
        let id = message
            .body
            .as_ref()
            .map(|pb::server_message::Body::Command(command)| command.id);
        let sent = match (IssuedCommand::try_from(message), id) {
            (Ok(command), _) => queue.send(command).await.is_ok(),
            // A command of a newer server: answer, so it does not wait.
            (Err(_), Some(id)) => {
                tracing::warn!(id, "the server sent a command this agent does not know");
                let outcome = CommandOutcome::Error("the agent does not know this command".into());
                up.send(AgentMessage::Result { id, outcome }.into())
                    .await
                    .is_ok()
            }
            (Err(_), None) => {
                tracing::warn!("the server sent a message this agent does not know");
                true
            }
        };
        if !sent {
            return LinkError::Closed;
        }
    }
}

/// Carry out the queued commands one at a time, in order, and answer each.
async fn work<Q: Qbittorrent>(
    qbit: &Q,
    copies: &Copies,
    mut queued: mpsc::Receiver<IssuedCommand>,
    up: &mpsc::Sender<pb::AgentMessage>,
) {
    while let Some(issued) = queued.recv().await {
        let id = issued.id;
        let outcome = carry_out(qbit, copies, issued).await;
        if up
            .send(AgentMessage::Result { id, outcome }.into())
            .await
            .is_err()
        {
            return;
        }
    }
}

/// Carry out one command. A copy is queued for the copies and answered at
/// once.
#[tracing::instrument(name = "Service:IssuedCommand", parent = None, skip_all, fields(id = issued.id))]
async fn carry_out<Q: Qbittorrent>(
    qbit: &Q,
    copies: &Copies,
    issued: IssuedCommand,
) -> CommandOutcome {
    let IssuedCommand { id, command } = issued;
    match command {
        Command::Copy(order) => {
            if copies.queue(order) {
                CommandOutcome::Done
            } else {
                CommandOutcome::Error("the agent has too many copies waiting".into())
            }
        }
        command => {
            // In a task of its own: qbit-rs panics on some answers of
            // qBittorrent, and that must cost one command, not the link.
            let qbit = qbit.clone();
            let task = tokio::spawn(
                async move {
                    let Ok(outcome) = Processor::<Command>::process(&qbit, command).await;
                    outcome
                }
                .in_current_span(),
            );
            task.await.unwrap_or_else(|error| {
                tracing::error!(id, %error, "the qBittorrent client failed on a command");
                CommandOutcome::Error("qBittorrent client failed".into())
            })
        }
    }
}
