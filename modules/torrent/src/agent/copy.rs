//! Copies: uploading files of a completed torrent to the storage bucket, one
//! copy at a time, files in order. A copy outlives the link it came on: its
//! progress goes up whichever link is up, and its result waits for one.

use super::uplink::Qbittorrent;
use crate::model::{
    AgentMessage, COPY_PROGRESS_EVERY, Command, CommandOutcome, CopyFailure, CopyOrder,
};
use app_protobuf::torrent::api as pb;
use kanau::processor::Processor;
use object_store::ObjectStore;
use object_store::path::Path as BucketPath;
use std::collections::VecDeque;
use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use tokio::sync::{Notify, mpsc};
use tokio::time::MissedTickBehavior;
use tokio_util::sync::CancellationToken;
use tracing::Instrument;
use uuid::Uuid;

/// Copies that may wait behind the running one.
const MAX_WAITING: usize = 16;

/// The copy being uploaded, and the bytes it moved.
struct Active {
    copy_id: Uuid,
    bytes_done: Arc<AtomicU64>,
}

#[derive(Default)]
struct State {
    waiting: VecDeque<CopyOrder>,
    active: Option<Active>,
    /// Results no link took yet, oldest first.
    unsent: Vec<AgentMessage>,
    /// The link that is up.
    link: Option<mpsc::Sender<pb::AgentMessage>>,
}

/// The copies of the agent: shared by [`work`](Self::work), which uploads,
/// and each link, which takes orders and carries reports.
#[derive(Clone, Default)]
pub(super) struct Copies {
    state: Arc<Mutex<State>>,
    wake: Arc<Notify>,
}

impl Copies {
    fn state(&self) -> MutexGuard<'_, State> {
        // A panic while holding the lock leaves plain data behind.
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Queue `order`; `false` when too many copies wait already.
    pub(super) fn queue(&self, order: CopyOrder) -> bool {
        {
            let mut state = self.state();
            if state.waiting.len() >= MAX_WAITING {
                return false;
            }
            state.waiting.push_back(order);
        }
        self.wake.notify_one();
        true
    }

    /// A link came up: reports go on it, and the results that waited go
    /// first.
    pub(super) async fn attach(&self, up: mpsc::Sender<pb::AgentMessage>) {
        self.state().link = Some(up);
        self.flush().await;
    }

    /// The link `up` ended.
    pub(super) fn detach(&self, up: &mpsc::Sender<pb::AgentMessage>) {
        let mut state = self.state();
        if state
            .link
            .as_ref()
            .is_some_and(|link| link.same_channel(up))
        {
            state.link = None;
        }
    }

    /// Send the results no link took yet; those a link refuses wait for the
    /// next one.
    async fn flush(&self) {
        let (link, unsent) = {
            let mut state = self.state();
            let Some(link) = state.link.clone() else {
                return;
            };
            (link, std::mem::take(&mut state.unsent))
        };
        let mut unsent = unsent.into_iter();
        while let Some(message) = unsent.next() {
            if link.send(message.clone().into()).await.is_err() {
                let mut state = self.state();
                let mut kept: Vec<AgentMessage> = std::iter::once(message).chain(unsent).collect();
                kept.append(&mut state.unsent);
                state.unsent = kept;
                return;
            }
        }
    }

    /// Every [`COPY_PROGRESS_EVERY`] while `up` is up, the bytes of the
    /// running copy, and 0 for each waiting one: the server takes a silent
    /// copy for a lost one. Ends with the link.
    pub(super) async fn report(&self, up: &mpsc::Sender<pb::AgentMessage>) {
        let mut ticks = tokio::time::interval(COPY_PROGRESS_EVERY);
        ticks.set_missed_tick_behavior(MissedTickBehavior::Delay);
        loop {
            ticks.tick().await;
            let reports: Vec<AgentMessage> = {
                let state = self.state();
                let active = state
                    .active
                    .iter()
                    .map(|active| AgentMessage::CopyProgress {
                        copy_id: active.copy_id,
                        bytes_done: i64::try_from(active.bytes_done.load(Ordering::Relaxed))
                            .unwrap_or(i64::MAX),
                    });
                let waiting = state
                    .waiting
                    .iter()
                    .map(|order| AgentMessage::CopyProgress {
                        copy_id: order.copy_id,
                        bytes_done: 0,
                    });
                active.chain(waiting).collect()
            };
            for report in reports {
                if up.send(report.into()).await.is_err() {
                    return;
                }
            }
        }
    }

    /// Upload the queued copies until `shutdown`, telling each one's end.
    pub(super) async fn work<Q: Qbittorrent>(
        self,
        qbit: Q,
        store: Option<Arc<dyn ObjectStore>>,
        shutdown: CancellationToken,
    ) {
        loop {
            let next = self.state().waiting.pop_front();
            let Some(order) = next else {
                tokio::select! {
                    () = shutdown.cancelled() => return,
                    () = self.wake.notified() => continue,
                }
            };
            let bytes_done = Arc::new(AtomicU64::new(0));
            self.state().active = Some(Active {
                copy_id: order.copy_id,
                bytes_done: bytes_done.clone(),
            });
            let copy_id = order.copy_id;
            let outcome = tokio::select! {
                () = shutdown.cancelled() => return,
                outcome = copy(&qbit, store.as_deref(), order, &bytes_done) => outcome,
            };
            if let Err(failure) = outcome {
                tracing::warn!(%copy_id, ?failure, "a copy failed");
            } else {
                tracing::info!(%copy_id, "a copy finished");
            }
            {
                let mut state = self.state();
                state.active = None;
                state
                    .unsent
                    .push(AgentMessage::CopyResult { copy_id, outcome });
            }
            self.flush().await;
        }
    }
}

/// Upload the files of `order`; the first failure ends it.
#[tracing::instrument(
    name = "Service:CopyOrder",
    parent = None,
    skip_all,
    fields(copy_id = %order.copy_id, files = order.files.len())
)]
async fn copy<Q: Qbittorrent>(
    qbit: &Q,
    store: Option<&dyn ObjectStore>,
    order: CopyOrder,
    bytes_done: &Arc<AtomicU64>,
) -> Result<(), CopyFailure> {
    let store = store.ok_or(CopyFailure::NoStorage)?;
    // In a task of its own: qbit-rs panics on some answers of qBittorrent.
    let asked = {
        let qbit = qbit.clone();
        let command = Command::GetDetail(order.info_hash.clone());
        tokio::spawn(
            async move {
                let Ok(outcome) = Processor::<Command>::process(&qbit, command).await;
                outcome
            }
            .in_current_span(),
        )
        .await
    };
    let Ok(CommandOutcome::Detail(detail)) = asked else {
        return Err(CopyFailure::FileMissing);
    };
    let save_path = Path::new(&detail.properties.save_path);
    let root = tokio::fs::canonicalize(save_path)
        .await
        .map_err(|_| CopyFailure::FileMissing)?;
    let moved = {
        let bytes_done = bytes_done.clone();
        move |bytes: u64| {
            bytes_done.fetch_add(bytes, Ordering::Relaxed);
        }
    };
    for ordered in &order.files {
        let file = detail
            .files
            .iter()
            .find(|file| file.index == ordered.index)
            .ok_or(CopyFailure::FileMissing)?;
        if file.size != ordered.size || file.progress < 1.0 {
            return Err(CopyFailure::FileChanged);
        }
        // A name of `..` or a link must not reach outside the torrent's
        // folder.
        let path = tokio::fs::canonicalize(save_path.join(&file.name))
            .await
            .map_err(|_| CopyFailure::FileMissing)?;
        if !path.starts_with(&root) {
            return Err(CopyFailure::FileMissing);
        }
        let metadata = tokio::fs::metadata(&path)
            .await
            .map_err(|_| CopyFailure::FileMissing)?;
        if !metadata.is_file() || i64::try_from(metadata.len()).ok() != Some(ordered.size) {
            return Err(CopyFailure::FileChanged);
        }
        let to = BucketPath::from(ordered.bucket_path.as_str());
        if let Err(error) = bucket_client::upload_file(store, &to, &path, &moved).await {
            tracing::warn!(%error, copy_id = %order.copy_id, "a file of a copy was not uploaded");
            return Err(CopyFailure::Upload);
        }
    }
    Ok(())
}
