//! What the agent's stream does: attach a link, take in its messages, and
//! detach it.

use crate::error::Error;
use crate::model::{AgentHello, AgentMessage};
use crate::services::AgentGuard;
use crate::services::catalog::{CatalogService, SyncCatalog};
use crate::services::copy::{CopyEnded, CopyProgressed, CopyService};
use crate::services::hub::{self, AgentHub, Attached, LinkId};
use kanau::processor::Processor;

/// The server end of the agent link.
#[derive(Clone)]
pub struct AgentLinkService {
    hub: AgentHub,
    catalog: CatalogService,
    copies: CopyService,
}

impl AgentLinkService {
    pub const fn new(hub: AgentHub, catalog: CatalogService, copies: CopyService) -> Self {
        Self {
            hub,
            catalog,
            copies,
        }
    }
}

/// Begin a link of the agent, replacing the current one.
pub struct Attach {
    pub guard: AgentGuard,
    pub hello: AgentHello,
}

impl Processor<Attach> for AgentLinkService {
    type Output = Attached;
    type Error = Error;

    #[tracing::instrument(name = "Service:Attach", skip_all, err, fields(identity = %input.guard.subject().caller.subject()))]
    async fn process(&self, input: Attach) -> Result<Attached, Error> {
        let attached = self.hub.process(hub::Attach { hello: input.hello }).await?;
        tracing::info!(link = ?attached.link, "torrent agent connected");
        Ok(attached)
    }
}

/// A message received on `link`, which [`Attach`] began: the guard was
/// proven there.
///
/// Fails with [`Error::LinkReplaced`] once a newer link took over, and
/// `InvalidInput` on a second `hello`; the stream ends on either.
#[derive(Debug, Clone)]
pub struct Receive {
    pub link: LinkId,
    pub message: AgentMessage,
}

impl Processor<Receive> for AgentLinkService {
    type Output = ();
    type Error = Error;

    // `debug`: the agent sends its state every second for days. What a message
    // sets off has spans of its own; a failure is logged whatever the level.
    #[tracing::instrument(name = "Service:Receive", level = "debug", skip_all, err)]
    async fn process(&self, input: Receive) -> Result<(), Error> {
        let link = input.link;
        match input.message {
            AgentMessage::State(update) => {
                let change = self.hub.process(hub::Apply { link, update }).await?;
                // The live state is in: a catalog that cannot be written now
                // catches up on the next full update, so the link stays up.
                if change != hub::CatalogChange::default()
                    && let Err(error) = self.catalog.process(SyncCatalog { change }).await
                {
                    tracing::warn!(%error, "torrent catalog not updated");
                }
                Ok(())
            }
            AgentMessage::Result { id, outcome } => {
                self.hub.process(hub::Resolve { link, id, outcome }).await
            }
            // A copy outlives the link it began on: its messages are kept
            // whichever link carries them, and a failure to keep one ends
            // neither the copy nor the link (the lost-copy job ends it).
            AgentMessage::CopyProgress {
                copy_id,
                bytes_done,
            } => {
                let progressed = CopyProgressed {
                    copy_id,
                    bytes_done,
                };
                if let Err(error) = self.copies.process(progressed).await {
                    tracing::warn!(%error, %copy_id, "the progress of a copy was not kept");
                }
                Ok(())
            }
            AgentMessage::CopyResult { copy_id, outcome } => {
                let ended = CopyEnded {
                    copy_id,
                    outcome: outcome.map_err(Into::into),
                };
                if let Err(error) = self.copies.process(ended).await {
                    tracing::warn!(%error, %copy_id, "the end of a copy was not kept");
                }
                Ok(())
            }
            AgentMessage::Hello(_) => Err(base::Error::InvalidInput.into()),
        }
    }
}

/// `link` ended.
#[derive(Debug, Clone, Copy)]
pub struct Detach {
    pub link: LinkId,
}

impl Processor<Detach> for AgentLinkService {
    type Output = ();
    type Error = Error;

    #[tracing::instrument(name = "Service:Detach", skip_all, err)]
    async fn process(&self, input: Detach) -> Result<(), Error> {
        self.hub.process(hub::Detach { link: input.link }).await?;
        tracing::info!(link = ?input.link, "torrent agent disconnected");
        Ok(())
    }
}
