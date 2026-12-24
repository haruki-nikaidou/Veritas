//! Following a turn's run: its events streamed to the turn's followers,
//! each settled tool batch kept as it comes, the lock renewed meanwhile.

use super::transcript::row_of;
use super::{Ending, Progress, TurnId, TurnLock, TurnService, turn_failure};
use crate::entities::db::session::{SessionEntity, SessionId};
use crate::entities::redis::turn::{
    Cancelled, LIVE_TURN, LiveTurn, TURN_CANCEL, TurnChunk, TurnFailure,
};
use ai_agent::services::run::{MeteredRun, RunEvent};
use kanau::processor::Processor;
use std::sync::{Arc, Mutex};
use std::time::Duration;
use uuid::Uuid;

/// How much of a tool result a turn's followers are sent.
const MAX_RESULT_BYTES: usize = 16 * 1024;
/// How often a running turn renews its lock and live marker.
const HEARTBEAT: Duration = Duration::from_secs(20);
/// How long a turn listens for its cancel signal.
const CANCEL_WAIT: Duration = Duration::from_secs(3600);

/// `text` cut to at most `bytes` bytes on a character boundary.
fn cut_bytes(mut text: String, bytes: usize) -> String {
    if text.len() > bytes {
        let mut end = bytes;
        while !text.is_char_boundary(end) {
            end = end.saturating_sub(1);
        }
        text.truncate(end);
    }
    text
}

impl TurnService {
    /// Stream the run's events to the turn's followers and keep each tool
    /// batch as it settles, until the run ends or is cancelled, renewing the
    /// lock and the live marker meanwhile.
    pub(super) async fn follow(
        &self,
        mut run: MeteredRun,
        session: &SessionEntity,
        turn: TurnId,
        key: &[u8; 32],
        lock: &TurnLock,
        ops: &Arc<Mutex<Vec<String>>>,
    ) -> (Ending, Progress) {
        // The run makes progress in a task of its own, so neither a tick
        // nor the cancel signal interrupts it half-way through an event.
        // Each event goes with how many operations the turn had called when
        // the run handed it out: the run may be well into its next batch
        // by the time it is taken. The run brings its own span.
        let (events, mut received) = tokio::sync::mpsc::channel(16);
        let called = ops.clone();
        let pump = tokio::spawn(async move {
            while let Some(event) = run.next().await {
                let ops = called.lock().map(|ops| ops.len()).unwrap_or_default();
                if events.send((event, ops)).await.is_err() {
                    break;
                }
            }
        });
        let cancel = self
            .redis
            .process(TURN_CANCEL.wait(key, &self.hub, CANCEL_WAIT));
        tokio::pin!(cancel);
        let mut listening = true;
        let mut heartbeat = tokio::time::interval(HEARTBEAT);
        heartbeat.tick().await;
        let mut progress = Progress::default();
        let ending = loop {
            tokio::select! {
                event = received.recv() => {
                    let Some(event) = event else {
                        break Ending::Failed(TurnFailure::Internal);
                    };
                    if let Some(ending) =
                        self.take(event, session.id, turn, key, &mut progress).await
                    {
                        break ending;
                    }
                }
                cancelled = &mut cancel, if listening => {
                    match cancelled {
                        Ok(Some(Cancelled)) => {
                            pump.abort();
                            // What the run sent before the stop still
                            // counts: a batch that settled is kept, and a
                            // run that ended is not stopped.
                            let mut ending = Ending::Cancelled;
                            while let Ok(event) = received.try_recv() {
                                if let Some(ended) =
                                    self.take(event, session.id, turn, key, &mut progress).await
                                {
                                    ending = ended;
                                    break;
                                }
                            }
                            break ending;
                        }
                        Ok(None) => listening = false,
                        Err(error) => {
                            tracing::warn!(%error, "a turn can no longer be cancelled");
                            listening = false;
                        }
                    }
                }
                _ = heartbeat.tick() => self.renew(session.id, key, lock).await,
            }
        };
        pump.abort();
        (ending, progress)
    }

    /// Show `event` to the turn's followers and keep the batch it commits,
    /// noting in `progress` what the run did; the run's ending, for its
    /// last event. `called`: how many operations the turn had called when
    /// the run handed the event out.
    async fn take(
        &self,
        (event, called): (RunEvent, usize),
        session: SessionId,
        turn: TurnId,
        key: &[u8; 32],
        progress: &mut Progress,
    ) -> Option<Ending> {
        match event {
            RunEvent::Text(text) => {
                progress.segment.text(&text);
                self.emit(key, TurnChunk::Text(text)).await;
            }
            RunEvent::Reasoning(text) => {
                progress.segment.reasoning(&text);
                self.emit(key, TurnChunk::Reasoning(text)).await;
            }
            RunEvent::ToolCall {
                call_id,
                name,
                arguments,
            } => {
                let chunk = TurnChunk::ToolCall {
                    call_id,
                    name,
                    arguments_json: arguments.to_string(),
                };
                self.emit(key, chunk).await;
            }
            RunEvent::ToolResult {
                call_id,
                output,
                is_error,
            } => {
                let chunk = TurnChunk::ToolResult {
                    call_id,
                    output: cut_bytes(output, MAX_RESULT_BYTES),
                    is_error,
                };
                self.emit(key, chunk).await;
            }
            RunEvent::TurnRetried => {
                progress.segment.clear();
                self.emit(key, TurnChunk::TurnRetried).await;
            }
            RunEvent::Usage {
                input_tokens,
                output_tokens,
            } => {
                let tokens = input_tokens.saturating_add(output_tokens);
                progress.context_tokens = Some(tokens);
                self.count(session, tokens).await;
            }
            RunEvent::Committed(messages) => {
                self.keep(session, turn, messages.iter().filter_map(row_of).collect())
                    .await;
                progress.segment.clear();
                progress.ops_committed = called;
            }
            RunEvent::Finished { output, messages } => {
                return Some(Ending::Finished { output, messages });
            }
            RunEvent::Failed { reason } => return Some(Ending::Failed(turn_failure(reason))),
        }
        None
    }

    /// Restart the lock's lease and put the live marker again.
    async fn renew(&self, session: SessionId, key: &[u8; 32], lock: &TurnLock) {
        let mut turn = [0; 16];
        turn.copy_from_slice(&key[16..]);
        let renewed = async {
            self.redis.process(lock.extend()).await?;
            self.redis
                .process(LIVE_TURN.put(
                    session.0.as_bytes(),
                    LiveTurn {
                        turn_id: Uuid::from_bytes(turn),
                    },
                ))
                .await?;
            Ok::<_, redis::RedisError>(())
        }
        .await;
        if let Err(error) = renewed {
            tracing::warn!(%error, "a running turn's lock was not renewed");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_result_is_cut_on_a_character_boundary() {
        assert_eq!(cut_bytes("aé".into(), 2), "a");
        assert_eq!(cut_bytes("abc".into(), 5), "abc");
    }
}
