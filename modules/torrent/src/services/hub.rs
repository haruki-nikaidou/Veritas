//! [`AgentHub`]: the one in-memory home of the agent link and of the live
//! state the agent reports.
//!
//! It lives in the process that holds the agent's stream. Nothing here is
//! guarded: the services calling it hold the guard.
//!
//! Only the link's life and [`Dispatch`], which waits for the agent, have
//! spans. The rest is a moment under a lock: [`Apply`] at every poll of the
//! agent, [`Resolve`] to end a [`Dispatch`], and the reads.

use crate::error::Error;
use crate::model::{
    AgentHello, COMMAND_TIMEOUT, Command, CommandOutcome, InfoHash, IssuedCommand, LiveTorrent,
    QbCategory, StateUpdate, TransferInfo,
};
use anyhow::anyhow;
use kanau::processor::Processor;
use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError, RwLock, RwLockReadGuard, RwLockWriteGuard};
use time::OffsetDateTime;
use tokio::sync::{mpsc, oneshot};

/// Commands waiting for the agent's stream to take them.
const COMMAND_QUEUE: usize = 64;

/// The agent link and the live state. Cloning shares them.
#[derive(Clone, Default)]
pub struct AgentHub {
    inner: Arc<Inner>,
}

#[derive(Default)]
struct Inner {
    state: RwLock<State>,
    /// The commands sent to the current link and not answered yet. Locked
    /// only while `state` is, so a command is never left waiting on a link
    /// that is gone.
    pending: Mutex<HashMap<u64, oneshot::Sender<CommandOutcome>>>,
    /// The next ID of a link or a command.
    next_id: AtomicU64,
}

#[derive(Default)]
struct State {
    link: Option<Link>,
    qbittorrent_reachable: bool,
    qbittorrent_version: String,
    torrents: HashMap<InfoHash, Arc<LiveTorrent>>,
    transfer: TransferInfo,
    qb_categories: Vec<QbCategory>,
    qb_tags: Vec<String>,
}

struct Link {
    id: LinkId,
    commands: mpsc::Sender<IssuedCommand>,
    hello: AgentHello,
    connected_at: OffsetDateTime,
}

/// One connection of the agent.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LinkId(u64);

impl AgentHub {
    pub fn new() -> Self {
        Self::default()
    }

    fn next_id(&self) -> u64 {
        self.inner.next_id.fetch_add(1, Ordering::Relaxed)
    }
}

// A panic while a lock is held leaves the maps consistent: every critical
// section below is a few assignments.
impl Inner {
    fn read(&self) -> RwLockReadGuard<'_, State> {
        self.state.read().unwrap_or_else(PoisonError::into_inner)
    }

    fn write(&self) -> RwLockWriteGuard<'_, State> {
        self.state.write().unwrap_or_else(PoisonError::into_inner)
    }

    fn pending(&self) -> MutexGuard<'_, HashMap<u64, oneshot::Sender<CommandOutcome>>> {
        self.pending.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

impl State {
    fn is_current(&self, link: LinkId) -> bool {
        self.link.as_ref().is_some_and(|current| current.id == link)
    }
}

/// A new link of the agent. It replaces the current one.
#[derive(Debug, Clone)]
pub struct Attach {
    pub hello: AgentHello,
}

/// A link: its ID, and the commands to send down its stream. The stream
/// ends when `commands` does.
#[derive(Debug)]
pub struct Attached {
    pub link: LinkId,
    pub commands: mpsc::Receiver<IssuedCommand>,
}

impl Processor<Attach> for AgentHub {
    type Output = Attached;
    type Error = Error;

    #[tracing::instrument(name = "Service:AgentHub.Attach", skip_all, err)]
    async fn process(&self, input: Attach) -> Result<Attached, Error> {
        let (commands, receiver) = mpsc::channel(COMMAND_QUEUE);
        let link = LinkId(self.next_id());
        let mut state = self.inner.write();
        // Dropping the old link's sender ends its stream. The torrents stay
        // until the new link's first full update.
        state.link = Some(Link {
            id: link,
            commands,
            hello: input.hello,
            connected_at: OffsetDateTime::now_utc(),
        });
        // The old link cannot answer any more: dropping the senders fails
        // its commands as `AgentOffline`.
        self.inner.pending().clear();
        Ok(Attached {
            link,
            commands: receiver,
        })
    }
}

/// What the agent saw at one poll, received on `link`.
#[derive(Debug, Clone)]
pub struct Apply {
    pub link: LinkId,
    pub update: StateUpdate,
}

/// What an update means for the catalog of torrents.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct CatalogChange {
    /// `(info_hash, name)` of the torrents that are new or renamed: all of
    /// them on a full update.
    pub seen: Vec<(InfoHash, String)>,
    /// The torrents qBittorrent removed. Not those merely missing from a
    /// full update: another qBittorrent behind the agent must not erase the
    /// metadata of this one's torrents.
    pub removed: Vec<InfoHash>,
}

impl Processor<Apply> for AgentHub {
    type Output = CatalogChange;
    type Error = Error;

    async fn process(&self, input: Apply) -> Result<CatalogChange, Error> {
        let update = input.update;
        let mut state = self.inner.write();
        if !state.is_current(input.link) {
            return Err(Error::LinkReplaced);
        }
        state.qbittorrent_reachable = update.qbittorrent_reachable;
        if !update.qbittorrent_reachable {
            return Ok(CatalogChange::default());
        }
        // Sent with full updates only.
        if !update.qbittorrent_version.is_empty() {
            state.qbittorrent_version = update.qbittorrent_version;
        }
        if update.full {
            state.torrents.clear();
        }
        let mut seen = Vec::new();
        for torrent in update.torrents {
            let known = state
                .torrents
                .get(&torrent.info_hash)
                .is_some_and(|current| current.name == torrent.name);
            if !known {
                seen.push((torrent.info_hash.clone(), torrent.name.clone()));
            }
            state
                .torrents
                .insert(torrent.info_hash.clone(), Arc::new(torrent));
        }
        for hash in &update.removed {
            state.torrents.remove(hash);
        }
        if let Some(transfer) = update.transfer {
            state.transfer = transfer;
        }
        if let Some(categories) = update.categories {
            state.qb_categories = categories;
        }
        if let Some(tags) = update.tags {
            state.qb_tags = tags;
        }
        Ok(CatalogChange {
            seen,
            removed: update.removed,
        })
    }
}

/// The agent's answer to the command `id`, received on `link`. An answer
/// nobody waits for is dropped.
#[derive(Debug, Clone)]
pub struct Resolve {
    pub link: LinkId,
    pub id: u64,
    pub outcome: CommandOutcome,
}

impl Processor<Resolve> for AgentHub {
    type Output = ();
    type Error = Error;

    async fn process(&self, input: Resolve) -> Result<(), Error> {
        let state = self.inner.read();
        if !state.is_current(input.link) {
            return Ok(());
        }
        if let Some(waiter) = self.inner.pending().remove(&input.id) {
            // The waiter gave up: nothing to tell.
            let _ = waiter.send(input.outcome);
        }
        Ok(())
    }
}

/// `link` ended. The torrents stay as last reported.
#[derive(Debug, Clone, Copy)]
pub struct Detach {
    pub link: LinkId,
}

impl Processor<Detach> for AgentHub {
    type Output = ();
    type Error = Error;

    #[tracing::instrument(name = "Service:AgentHub.Detach", skip_all, err)]
    async fn process(&self, input: Detach) -> Result<(), Error> {
        let mut state = self.inner.write();
        if state.is_current(input.link) {
            state.link = None;
            self.inner.pending().clear();
        }
        Ok(())
    }
}

/// Send a command to the agent and wait for its answer.
///
/// Fails with [`Error::AgentOffline`] without a link or when the link ends
/// first, [`Error::AgentTimeout`] after [`COMMAND_TIMEOUT`], and
/// [`Error::Qbittorrent`] when qBittorrent refused.
#[derive(Debug, Clone)]
pub struct Dispatch {
    pub command: Command,
}

/// Forgets a pending command when its `Dispatch` ends, however it ends.
struct Waiting<'a> {
    inner: &'a Inner,
    id: u64,
}

impl Drop for Waiting<'_> {
    fn drop(&mut self) {
        self.inner.pending().remove(&self.id);
    }
}

impl Processor<Dispatch> for AgentHub {
    type Output = CommandOutcome;
    type Error = Error;

    // No `err`: the operation that asked logs the same failure, and a refusal
    // of qBittorrent is an answer.
    #[tracing::instrument(name = "Service:Dispatch", skip_all)]
    async fn process(&self, input: Dispatch) -> Result<CommandOutcome, Error> {
        let id = self.next_id();
        let (waiter, answer) = oneshot::channel();
        let commands = {
            let state = self.inner.read();
            let link = state.link.as_ref().ok_or(Error::AgentOffline)?;
            self.inner.pending().insert(id, waiter);
            link.commands.clone()
        };
        let _waiting = Waiting {
            inner: &self.inner,
            id,
        };
        let issued = IssuedCommand {
            id,
            command: input.command,
        };
        let outcome = tokio::time::timeout(COMMAND_TIMEOUT, async {
            commands
                .send(issued)
                .await
                .map_err(|_| Error::AgentOffline)?;
            answer.await.map_err(|_| Error::AgentOffline)
        })
        .await
        .map_err(|_| Error::AgentTimeout)??;
        match outcome {
            CommandOutcome::Error(message) => Err(Error::Qbittorrent(message)),
            outcome => Ok(outcome),
        }
    }
}

/// The agent answered a [`Dispatch`] with the answer of another kind.
pub fn unexpected(outcome: &CommandOutcome) -> Error {
    base::Error::Io(anyhow!(
        "unexpected answer of the torrent agent: {outcome:?}"
    ))
    .into()
}

/// Whether qBittorrent has the torrent, as last reported.
#[derive(Debug, Clone)]
pub struct Holds {
    pub info_hash: InfoHash,
}

impl Processor<Holds> for AgentHub {
    type Output = bool;
    type Error = Error;

    async fn process(&self, input: Holds) -> Result<bool, Error> {
        Ok(self.inner.read().torrents.contains_key(&input.info_hash))
    }
}

/// The link and the state right now.
#[derive(Debug, Clone, Copy)]
pub struct Snapshot;

/// The agent and its qBittorrent.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct AgentStatus {
    pub connected: bool,
    /// Whether the connected agent reaches qBittorrent.
    pub qbittorrent_reachable: bool,
    /// Of the connected agent; empty while there is none.
    pub agent_version: String,
    /// As last reported.
    pub qbittorrent_version: String,
    /// `None` while not connected.
    pub connected_at: Option<OffsetDateTime>,
}

/// The state the agent last reported: the last known one while it is away.
#[derive(Debug, Clone)]
pub struct HubSnapshot {
    pub agent: AgentStatus,
    pub torrents: Vec<Arc<LiveTorrent>>,
    pub transfer: TransferInfo,
    pub qb_categories: Vec<QbCategory>,
    pub qb_tags: Vec<String>,
}

impl Processor<Snapshot> for AgentHub {
    type Output = HubSnapshot;
    type Error = Error;

    async fn process(&self, _: Snapshot) -> Result<HubSnapshot, Error> {
        let state = self.inner.read();
        let link = state.link.as_ref();
        Ok(HubSnapshot {
            agent: AgentStatus {
                connected: link.is_some(),
                qbittorrent_reachable: link.is_some() && state.qbittorrent_reachable,
                agent_version: link
                    .map(|link| link.hello.agent_version.clone())
                    .unwrap_or_default(),
                qbittorrent_version: state.qbittorrent_version.clone(),
                connected_at: link.map(|link| link.connected_at),
            },
            torrents: state.torrents.values().cloned().collect(),
            transfer: state.transfer.clone(),
            qb_categories: state.qb_categories.clone(),
            qb_tags: state.qb_tags.clone(),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{ManageAction, ManageKind, TorrentState};

    fn hash(digit: char) -> InfoHash {
        InfoHash::parse(&digit.to_string().repeat(40)).unwrap()
    }

    fn torrent(digit: char, name: &str) -> LiveTorrent {
        LiveTorrent {
            info_hash: hash(digit),
            name: name.to_owned(),
            state: TorrentState::Downloading,
            progress: 0.0,
            size: 0,
            total_size: 0,
            downloaded: 0,
            uploaded: 0,
            amount_left: 0,
            download_speed: 0,
            upload_speed: 0,
            eta_seconds: 0,
            ratio: 0.0,
            seeds_connected: 0,
            seeds_total: 0,
            leechers_connected: 0,
            leechers_total: 0,
            category: String::new(),
            tags: Vec::new(),
            save_path: String::new(),
            content_path: String::new(),
            tracker: String::new(),
            added_at: 0,
            completed_at: 0,
            last_activity_at: 0,
            download_limit: 0,
            upload_limit: 0,
            priority: 0,
            force_start: false,
            sequential_download: false,
            private: false,
            availability: 0.0,
        }
    }

    fn stop(digit: char) -> Dispatch {
        Dispatch {
            command: Command::Manage(ManageAction {
                hashes: vec![hash(digit)],
                kind: ManageKind::Stop,
            }),
        }
    }

    async fn attach(hub: &AgentHub) -> Attached {
        let hello = AgentHello {
            agent_version: "1.0.0".to_owned(),
        };
        hub.process(Attach { hello }).await.unwrap()
    }

    fn update(full: bool, torrents: Vec<LiveTorrent>, removed: Vec<InfoHash>) -> StateUpdate {
        StateUpdate {
            qbittorrent_reachable: true,
            full,
            torrents,
            removed,
            ..StateUpdate::default()
        }
    }

    #[tokio::test]
    async fn a_command_without_a_link_is_refused() {
        let hub = AgentHub::new();
        assert!(matches!(
            hub.process(stop('a')).await,
            Err(Error::AgentOffline)
        ));
    }

    #[tokio::test]
    async fn a_command_reaches_the_link_and_returns_its_answer() {
        let hub = AgentHub::new();
        let mut link = attach(&hub).await;
        let dispatch = tokio::spawn({
            let hub = hub.clone();
            async move { hub.process(stop('a')).await }
        });

        let issued = link.commands.recv().await.unwrap();
        assert_eq!(issued.command, stop('a').command);
        hub.process(Resolve {
            link: link.link,
            id: issued.id,
            outcome: CommandOutcome::Done,
        })
        .await
        .unwrap();
        assert_eq!(dispatch.await.unwrap().unwrap(), CommandOutcome::Done);
    }

    #[tokio::test]
    async fn what_qbittorrent_refuses_fails_the_command_with_its_words() {
        let hub = AgentHub::new();
        let mut link = attach(&hub).await;
        let dispatch = tokio::spawn({
            let hub = hub.clone();
            async move { hub.process(stop('a')).await }
        });

        let issued = link.commands.recv().await.unwrap();
        hub.process(Resolve {
            link: link.link,
            id: issued.id,
            outcome: CommandOutcome::Error("Torrent not found".to_owned()),
        })
        .await
        .unwrap();
        assert!(matches!(
            dispatch.await.unwrap(),
            Err(Error::Qbittorrent(message)) if message == "Torrent not found"
        ));
    }

    #[tokio::test]
    async fn a_newer_link_replaces_the_older_one() {
        let hub = AgentHub::new();
        let mut first = attach(&hub).await;
        let dispatch = tokio::spawn({
            let hub = hub.clone();
            async move { hub.process(stop('a')).await }
        });
        // The command is on the first link, unanswered.
        first.commands.recv().await.unwrap();

        let second = attach(&hub).await;
        assert!(matches!(dispatch.await.unwrap(), Err(Error::AgentOffline)));
        // The first link's stream ends, and its updates are refused.
        assert!(first.commands.recv().await.is_none());
        let stale = hub
            .process(Apply {
                link: first.link,
                update: update(true, vec![], vec![]),
            })
            .await;
        assert!(matches!(stale, Err(Error::LinkReplaced)));
        // Its late detach leaves the second link up.
        hub.process(Detach { link: first.link }).await.unwrap();
        assert!(hub.process(Snapshot).await.unwrap().agent.connected);
        drop(second);
    }

    #[tokio::test]
    async fn updates_become_the_snapshot_and_the_catalog_change() {
        let hub = AgentHub::new();
        let link = attach(&hub).await.link;

        let full = hub
            .process(Apply {
                link,
                update: update(
                    true,
                    vec![torrent('a', "alpha"), torrent('b', "beta")],
                    vec![],
                ),
            })
            .await
            .unwrap();
        let mut seen = full.seen;
        seen.sort();
        assert_eq!(
            seen,
            [
                (hash('a'), "alpha".to_owned()),
                (hash('b'), "beta".to_owned())
            ]
        );
        assert!(full.removed.is_empty());

        // `a` only changes its numbers, `b` is renamed, `c` is new, `a` is
        // then removed.
        let mut moved = torrent('a', "alpha");
        moved.downloaded = 5;
        let delta = hub
            .process(Apply {
                link,
                update: update(
                    false,
                    vec![moved, torrent('b', "gamma"), torrent('c', "delta")],
                    vec![hash('a')],
                ),
            })
            .await
            .unwrap();
        assert_eq!(
            delta,
            CatalogChange {
                seen: vec![
                    (hash('b'), "gamma".to_owned()),
                    (hash('c'), "delta".to_owned())
                ],
                removed: vec![hash('a')],
            }
        );

        let snapshot = hub.process(Snapshot).await.unwrap();
        assert!(snapshot.agent.connected && snapshot.agent.qbittorrent_reachable);
        let mut names: Vec<_> = snapshot
            .torrents
            .iter()
            .map(|torrent| torrent.name.as_str())
            .collect();
        names.sort_unstable();
        assert_eq!(names, ["delta", "gamma"]);

        // A full update drops what it does not list, without reporting it
        // as removed.
        let again = hub
            .process(Apply {
                link,
                update: update(true, vec![torrent('c', "delta")], vec![]),
            })
            .await
            .unwrap();
        assert_eq!(again.seen, [(hash('c'), "delta".to_owned())]);
        assert!(again.removed.is_empty());
        assert_eq!(hub.process(Snapshot).await.unwrap().torrents.len(), 1);
    }

    #[tokio::test]
    async fn a_detached_link_keeps_the_torrents_and_reports_the_agent_away() {
        let hub = AgentHub::new();
        let link = attach(&hub).await.link;
        hub.process(Apply {
            link,
            update: update(true, vec![torrent('a', "alpha")], vec![]),
        })
        .await
        .unwrap();

        hub.process(Detach { link }).await.unwrap();
        let snapshot = hub.process(Snapshot).await.unwrap();
        assert!(!snapshot.agent.connected && !snapshot.agent.qbittorrent_reachable);
        assert_eq!(snapshot.torrents.len(), 1);
        assert!(matches!(
            hub.process(stop('a')).await,
            Err(Error::AgentOffline)
        ));
    }

    #[tokio::test(start_paused = true)]
    async fn an_unanswered_command_times_out() {
        let hub = AgentHub::new();
        let mut link = attach(&hub).await;
        let dispatch = tokio::spawn({
            let hub = hub.clone();
            async move { hub.process(stop('a')).await }
        });
        let issued = link.commands.recv().await.unwrap();

        assert!(matches!(dispatch.await.unwrap(), Err(Error::AgentTimeout)));
        // A late answer finds nobody waiting.
        hub.process(Resolve {
            link: link.link,
            id: issued.id,
            outcome: CommandOutcome::Done,
        })
        .await
        .unwrap();
        assert!(hub.inner.pending().is_empty());
    }
}
