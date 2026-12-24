//! `TurnService`: a turn, one message and the agent's reply.
//!
//! A turn starts in the request ([`SendMessage`], [`DecideApproval`]): it
//! takes the session's lock, marks the turn running and live and answers
//! its ID. The run then goes on in a task of the process that took the
//! request, and streams its events through Redis ([`TURN_STREAM`]), so the
//! member can follow it from any replica ([`SubscribeTurn`]). PostgreSQL
//! keeps what the turn did as it goes: each tool batch once it settles,
//! then the reply, or on a stop or a failure the text streamed so far, cut
//! off. A turn is not resumed after a restart: the lock and the live marker
//! expire within a minute, and whoever takes the lock next ends the turn as
//! interrupted ([`interrupt_stale`]). After a session's first reply, the
//! turn releases the lock, has the model title the session and tells its
//! followers the title before its stream ends.

mod follow;
mod notice;
mod tasks;
mod titling;
mod transcript;

pub use notice::DeliverNotices;

use crate::config::HomeAgentConfig;
use crate::entities::db::approval::{ApprovalState, DecideApproval as DecideApprovalRow};
use crate::entities::db::message::{
    AppendMessages, ListHistory, MessageEntity, MessageKind, NewMessage,
};
use crate::entities::db::preference::UpsertPreference;
use crate::entities::db::session::{
    AddTokens, FindSession, FinishTurn, NameSession, SessionEntity, SessionId, SetSummary,
    TouchSession,
};
use crate::entities::db::turn::{EndTurn, ListRunningTurns, StartTurn, TurnState};
use crate::entities::redis::turn::{
    Cancelled, LIVE_TURN, LiveTurn, TURN_CANCEL, TURN_LOCK, TURN_STREAM, TurnChunk, TurnFailure,
    turn_key,
};
use crate::error::Error;
use crate::services::approval::ApprovalGate;
use crate::services::files::{FilesService, GrantOrigin};
use crate::services::hosts::files::AgentFiles;
use crate::services::hosts::memory::MemoryHost;
use crate::services::hosts::skills::SkillsHost;
use crate::services::hosts::turn::TurnHost;
use crate::services::hosts::utils::utils;
use crate::services::hosts::web::WebHost;
use crate::services::memory::MemoryBank;
use crate::services::notice::NoticeService;
use crate::services::prompt::{
    INSTRUCTIONS, TASKS_INSTRUCTIONS, WEB_INSTRUCTIONS, context, internal_message, user_message,
};
use crate::services::skills::SkillService;
use crate::services::web::WebService;
use crate::services::{UseGuard, member_of, now_utc};
use crate::utils::compaction::{self, cut, estimate_tokens, lines};
use crate::utils::title;
use ai_agent::services::memory::{Configured, MemoryService, Recall, Retain};
use ai_agent::services::run::{AgentService, Complete, FailureReason, MeteredRun, StartRun};
use ai_background_task::services::task::TaskService;
use automation_script::HostObject;
use base::entities::redis::RedisDb;
use base::events::Publisher;
use base::services::config::{ConfigLoader, LoadConfig};
use kanau::processor::Processor;
use membership::entities::db::member::MemberId;
use redis::aio::ConnectionManager;
use rig::completion::Message;
use serde_json::{Value, json};
use std::pin::Pin;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::SystemTime;
use time::OffsetDateTime;
use tracing::Instrument;
use transcript::{Segment, history_of, notice_row, row_of, stopped_rows};
use uuid::Uuid;
use wakuwaku::entity::Db;
use wakuwaku::entity::ReadWrite;
use wakuwaku::entity::redis::collection::lock::{Lock, LockToken};
use wakuwaku::entity::redis::dynamic::stream_buffer::StreamBufferSubscription;
use wakuwaku::entity::redis::watch_hub::WatchHub;
use wakuwaku::entity::sqlx::backend::PgSource;

const MAX_TEXT_CHARS: usize = 32_000;
const MAX_ATTACHMENTS: usize = 10;
/// The longest summary kept, in characters.
const MAX_SUMMARY_CHARS: usize = 12_000;

/// A turn.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct TurnId(pub Uuid);

/// The lock of one session's turns.
pub(crate) type TurnLock = LockToken<Lock<[u8]>>;

/// Runs turns.
#[derive(Clone)]
pub struct TurnService {
    db: Db<PgSource, ReadWrite>,
    redis: RedisDb<ReadWrite>,
    hub: WatchHub,
    config: ConfigLoader,
    agents: AgentService,
    hindsight: MemoryService,
    bank: MemoryBank,
    files: FilesService,
    skills: SkillService,
    web: WebService,
    tasks: TaskService,
    notices: NoticeService,
    publisher: Publisher,
}

impl TurnService {
    #[allow(clippy::too_many_arguments)]
    pub const fn new(
        db: Db<PgSource, ReadWrite>,
        redis: RedisDb<ReadWrite>,
        hub: WatchHub,
        config: ConfigLoader,
        agents: AgentService,
        hindsight: MemoryService,
        bank: MemoryBank,
        files: FilesService,
        skills: SkillService,
        web: WebService,
        tasks: TaskService,
        notices: NoticeService,
        publisher: Publisher,
    ) -> Self {
        Self {
            db,
            redis,
            hub,
            config,
            agents,
            hindsight,
            bank,
            files,
            skills,
            web,
            tasks,
            notices,
            publisher,
        }
    }
}

/// What a turn answers.
#[derive(Debug, Clone)]
enum Origin {
    /// The member's message and the files it carries, `(path, size)`, with
    /// the notices that waited for it.
    Member {
        text: String,
        attachments: Vec<(String, u64)>,
        notices: Vec<String>,
    },
    /// Veritas's notice on the member's behalf.
    Internal { text: String },
    /// Veritas started the turn for work that ended; nobody may be there.
    Notice { text: String },
}

/// What a started turn needs.
struct Start {
    guard: UseGuard,
    member: MemberId,
    session: SessionEntity,
    turn: TurnId,
    lock: TurnLock,
    origin: Origin,
}

/// How a turn's run ended.
enum Ending {
    Finished {
        output: String,
        /// What the run added after its last tool batch.
        messages: Vec<Message>,
    },
    Failed(TurnFailure),
    Cancelled,
}

/// What a turn's run did besides its ending.
#[derive(Default)]
struct Progress {
    /// The tokens its last model call read and wrote.
    context_tokens: Option<u64>,
    /// What it streamed since it last committed a tool batch.
    segment: Segment,
    /// How many of the turn's operations its committed batches attempted.
    ops_committed: usize,
}

/// The turn failure an `ai_agent` failure is.
fn failure_of(error: &Error) -> TurnFailure {
    match error {
        Error::Agent(ai_agent::error::Error::BudgetExhausted) => TurnFailure::BudgetExhausted,
        Error::Agent(ai_agent::error::Error::NoModel) => TurnFailure::NoModel,
        Error::Agent(ai_agent::error::Error::Provider(_)) => TurnFailure::Provider,
        _ => TurnFailure::Internal,
    }
}

const fn turn_failure(reason: FailureReason) -> TurnFailure {
    match reason {
        FailureReason::BudgetExhausted => TurnFailure::BudgetExhausted,
        FailureReason::Provider => TurnFailure::Provider,
        FailureReason::MaxTurns => TurnFailure::MaxTurns,
        FailureReason::Internal => TurnFailure::Internal,
    }
}

/// The operations attempted after the first `committed` of `ops`.
fn attempted(ops: &Mutex<Vec<String>>, committed: usize) -> Vec<String> {
    ops.lock()
        .map(|ops| ops.get(committed..).unwrap_or_default().to_vec())
        .unwrap_or_default()
}

/// End session `session`'s turns still marked running as interrupted, each
/// with its notice. Holding the session's lock proves no process runs them
/// any more.
pub(crate) async fn interrupt_stale(
    db: &Db<PgSource, ReadWrite>,
    session: SessionId,
    _lock: &TurnLock,
) -> Result<(), Error> {
    for turn in db.process(ListRunningTurns { session }).await? {
        let ended = db
            .process(EndTurn {
                id: turn,
                state: TurnState::Interrupted,
                at: now_utc(),
            })
            .await?;
        if ended {
            db.process(AppendMessages {
                session,
                turn,
                rows: vec![notice_row(json!({ "notice": "interrupted" }))],
            })
            .await?;
        }
    }
    Ok(())
}

fn now() -> OffsetDateTime {
    SystemTime::now().into()
}

impl TurnService {
    async fn find(&self, member: MemberId, id: SessionId) -> Result<SessionEntity, Error> {
        Ok(self
            .db
            .process(FindSession { id, member })
            .await?
            .ok_or(base::Error::NotFound)?)
    }

    /// Take session `session`'s lock; [`Error::Busy`] while a turn holds it.
    async fn lock(&self, session: SessionId) -> Result<TurnLock, Error> {
        self.redis
            .process(TURN_LOCK.try_lock(session.0.as_bytes()))
            .await?
            .ok_or(Error::Busy)
    }

    /// End the session's stale turns, mark the turn running and live, open
    /// its stream and run it in the background.
    async fn start(
        &self,
        guard: UseGuard,
        member: MemberId,
        session: SessionEntity,
        lock: TurnLock,
        origin: Origin,
    ) -> Result<TurnId, Error> {
        let turn = TurnId(Uuid::now_v7());
        let sign_in = guard.subject().caller.credential();
        let key = turn_key(session.id.0, turn.0);
        let opened = async {
            interrupt_stale(&self.db, session.id, &lock).await?;
            self.redis
                .process(LIVE_TURN.put(session.id.0.as_bytes(), LiveTurn { turn_id: turn.0 }))
                .await?;
            self.redis
                .process(TURN_STREAM.append(&key, TurnChunk::Started))
                .await?;
            self.db
                .process(StartTurn {
                    id: turn.0,
                    session: session.id,
                    sign_in,
                    at: now_utc(),
                })
                .await?;
            Ok::<_, Error>(())
        }
        .await;
        if let Err(error) = opened {
            self.release(session.id, lock).await;
            return Err(error);
        }
        tokio::spawn(self.clone().drive(Start {
            guard,
            member,
            session,
            turn,
            lock,
            origin,
        }));
        Ok(turn)
    }

    /// Forget the live turn and release the lock; failures are logged.
    async fn release(&self, session: SessionId, lock: TurnLock) {
        if let Err(error) = self
            .redis
            .process(LIVE_TURN.remove(session.0.as_bytes()))
            .await
        {
            tracing::warn!(%error, "a live turn marker stays until it expires");
        }
        if let Err(error) = self.redis.process(lock.release()).await {
            tracing::warn!(%error, "a turn lock stays until it expires");
        }
    }

    /// Append `chunk` to the turn's stream; a failure is logged.
    async fn emit(&self, key: &[u8; 32], chunk: TurnChunk) {
        if let Err(error) = self.redis.process(TURN_STREAM.append(key, chunk)).await {
            tracing::warn!(%error, "a turn event was lost");
        }
    }

    /// Append `rows` to the session as turn `turn`'s; a failure is logged.
    async fn keep(&self, session: SessionId, turn: TurnId, rows: Vec<NewMessage>) {
        let kept = self
            .db
            .process(AppendMessages {
                session,
                turn: turn.0,
                rows,
            })
            .await;
        if let Err(error) = kept {
            tracing::error!(%error, turn = %turn.0, "what a turn did was not kept");
        }
    }

    /// Count `tokens` that a model call of the session read and wrote; a
    /// failure is logged.
    async fn count(&self, session: SessionId, tokens: u64) {
        let counted = self
            .db
            .process(AddTokens {
                id: session,
                tokens: i64::try_from(tokens).unwrap_or(i64::MAX),
            })
            .await;
        if let Err(error) = counted {
            tracing::warn!(%error, "a model call's tokens were not counted");
        }
    }

    /// The run of a started turn, boxed: a turn that ends may start the next
    /// one ([`DeliverNotices`]), so its type cannot contain itself.
    fn drive(self, start: Start) -> Pin<Box<dyn Future<Output = ()> + Send>> {
        let span = telemetry::detached(tracing::info_span!(
            parent: None,
            "Service:TurnService.drive",
            identity = %rebac::Subject::Member(start.member.0),
            session = %start.session.id.0,
            turn = %start.turn.0,
            outcome = tracing::field::Empty,
        ));
        Box::pin(self.run(start).instrument(span))
    }

    /// Run the turn to its end, keep what it did, and close it. After a
    /// session's first reply to the member, title the session; then start a
    /// turn for the notices that waited for this one.
    async fn run(self, start: Start) {
        let Start {
            guard,
            member,
            session,
            turn,
            lock,
            origin,
        } = start;
        let key = turn_key(session.id.0, turn.0);
        let ops = Arc::new(Mutex::new(Vec::new()));
        let notify_user = Arc::new(AtomicBool::new(false));
        let (ending, progress) = match self
            .prepare(
                guard,
                member,
                &session,
                turn,
                &origin,
                &key,
                ops.clone(),
                notify_user.clone(),
            )
            .await
        {
            Ok(run) => self.follow(run, &session, turn, &key, &lock, &ops).await,
            Err(error) => {
                tracing::warn!(%error, turn = %turn.0, "a turn failed to start");
                (Ending::Failed(failure_of(&error)), Progress::default())
            }
        };
        let outcome = match &ending {
            Ending::Finished { .. } => "finished",
            Ending::Failed(reason) => reason.as_str(),
            Ending::Cancelled => "cancelled",
        };
        tracing::Span::current().record("outcome", outcome);
        self.record(
            member, &session, turn, &key, &origin, &ending, progress, &ops,
        )
        .await;
        // The next turn need not wait for the title.
        self.release(session.id, lock).await;
        self.after_turn(
            member,
            &session,
            turn,
            &ending,
            notify_user.load(Ordering::Relaxed),
        )
        .await;
        if let (Ending::Finished { output, .. }, Origin::Member { text, .. }) = (&ending, &origin)
            && session.title.is_empty()
            && let Some(title) = self.title(member, &session, text, output).await
        {
            self.emit(&key, TurnChunk::Titled(title)).await;
        }
        if let Err(error) = self.redis.process(TURN_STREAM.finish(&key)).await {
            tracing::warn!(%error, "a turn's stream was not finished");
        }
    }

    /// Steps before the run: the history, the user message, a summary when
    /// the session is long, and the run itself. In a turn a notice started,
    /// the agent sets `notify_user` to have the member notified of its end.
    #[allow(clippy::too_many_arguments)]
    async fn prepare(
        &self,
        guard: UseGuard,
        member: MemberId,
        session: &SessionEntity,
        turn: TurnId,
        origin: &Origin,
        key: &[u8; 32],
        ops: Arc<Mutex<Vec<String>>>,
        notify_user: Arc<AtomicBool>,
    ) -> Result<MeteredRun, Error> {
        let config = self
            .config
            .process(LoadConfig::<HomeAgentConfig>::new())
            .await?;
        let mut rows = self
            .db
            .process(ListHistory {
                session: session.id,
                after_seq: session.summary_through_seq,
            })
            .await?;
        let mut history = history_of(&rows).map_err(|id| {
            tracing::error!(message = %id, "a stored message no longer parses");
            base::Error::Io(anyhow::anyhow!("message {id} no longer parses"))
        })?;

        let prompt = self.user_turn(member, session, turn, origin).await?;

        let mut summary = session.summary.clone();
        if i64::from(config.compact_at_tokens) <= session.context_tokens {
            match self
                .compact(member, session, &rows, &config, summary.as_deref())
                .await
            {
                Ok(Some((through, new_summary))) => {
                    rows.retain(|row| row.seq > through);
                    history = history_of(&rows).map_err(|id| {
                        base::Error::Io(anyhow::anyhow!("message {id} no longer parses"))
                    })?;
                    summary = Some(new_summary);
                    self.emit(key, TurnChunk::Compacted).await;
                }
                Ok(None) => {}
                Err(error @ Error::Agent(ai_agent::error::Error::BudgetExhausted)) => {
                    return Err(error);
                }
                Err(error) => tracing::warn!(%error, "a session was not summarized"),
            }
        }

        let vfs = self.files.vfs(member, Some(session.id));
        let (tasks_host, builtin) = self.runner_extras(member).await?;
        let files = AgentFiles::new(
            vfs.clone(),
            self.files.clone(),
            GrantOrigin {
                member,
                session: session.id,
                turn: turn.0,
            },
        );
        let mut hosts: Vec<Arc<dyn HostObject>> = vec![Arc::new(SkillsHost::new(
            self.skills.clone(),
            member,
            builtin.clone(),
        ))];
        let hindsight = self
            .hindsight
            .process(Configured)
            .await?
            .then(|| self.hindsight.clone());
        hosts.push(Arc::new(MemoryHost::new(
            self.bank.clone(),
            member,
            hindsight,
        )));
        hosts.push(Arc::new(TurnHost::new(
            matches!(origin, Origin::Notice { .. }).then_some(notify_user),
        )));
        let search = self.web.search_configured().await?;
        let mut instructions = INSTRUCTIONS.to_owned();
        if search || session.internet {
            hosts.push(Arc::new(WebHost::new(
                self.web.clone(),
                vfs,
                session.id,
                search,
                session.internet,
            )));
            instructions.push_str("\n\n");
            instructions.push_str(WEB_INSTRUCTIONS);
        }
        if let Some(tasks_host) = tasks_host {
            hosts.push(Arc::new(tasks_host));
            instructions.push_str("\n\n");
            instructions.push_str(TASKS_INSTRUCTIONS);
        }
        let mut skills = self.skills.index(member).await?;
        tasks::add_builtin(&mut skills, &builtin);
        let pinned = self.bank.pinned(member).await?;
        let approver =
            ApprovalGate::new(self.db.clone(), self.redis.clone(), session.id, *key, ops);
        Ok(self
            .agents
            .process(StartRun {
                guard,
                model: session.model_id,
                reasoning: session.reasoning.map(|level| level.as_str().to_owned()),
                instructions,
                context: context(&skills, &pinned, summary.as_deref()),
                history,
                prompt,
                toolsets: session.toolsets.clone(),
                approver: Arc::new(approver),
                hosts,
                files: Some(Arc::new(files)),
                namespaces: vec![Arc::new(utils())],
            })
            .await?)
    }

    /// Keep the turn's user message, and name the session after the
    /// member's first one.
    async fn user_turn(
        &self,
        member: MemberId,
        session: &SessionEntity,
        turn: TurnId,
        origin: &Origin,
    ) -> Result<Message, Error> {
        let (text, display) = match origin {
            Origin::Member {
                text,
                attachments,
                notices,
            } => {
                let recalled = match self
                    .hindsight
                    .process(Recall {
                        member,
                        query: text.clone(),
                    })
                    .await
                {
                    Ok(recalled) => recalled,
                    Err(error) => {
                        tracing::warn!(%error, "recalling memories failed");
                        Vec::new()
                    }
                };
                let paths: Vec<&String> = attachments.iter().map(|(path, _)| path).collect();
                (
                    user_message(notices, text, attachments, &recalled, now()),
                    json!({
                        "text": text,
                        "attachments": paths,
                        "notices": notices,
                        "internal": false,
                    }),
                )
            }
            Origin::Internal { text } | Origin::Notice { text } => (
                internal_message(text, now()),
                json!({ "text": text, "attachments": [], "internal": true }),
            ),
        };
        let message = Message::user(text);
        self.db
            .process(AppendMessages {
                session: session.id,
                turn: turn.0,
                rows: vec![NewMessage {
                    id: Uuid::now_v7(),
                    kind: MessageKind::User,
                    content: serde_json::to_value(&message).ok(),
                    display: Some(display),
                }],
            })
            .await?;
        self.db
            .process(TouchSession {
                id: session.id,
                at: now_utc(),
            })
            .await?;
        if let Origin::Member { text, .. } = origin {
            self.db
                .process(NameSession {
                    id: session.id,
                    title: title::from_text(text),
                })
                .await?;
        }
        Ok(message)
    }

    /// Summarize `rows` but the newest turns: the `seq` summarized through
    /// and the summary, or `None` when nothing is old enough.
    async fn compact(
        &self,
        member: MemberId,
        session: &SessionEntity,
        rows: &[MessageEntity],
        config: &HomeAgentConfig,
        summary: Option<&str>,
    ) -> Result<Option<(i64, String)>, Error> {
        let estimates: Vec<(i64, Uuid, u64)> = rows
            .iter()
            .filter_map(|row| {
                let content = row.content.as_ref()?;
                Some((row.seq, row.turn_id, estimate_tokens(content)))
            })
            .collect();
        let Some(through) = cut(&estimates, u64::from(config.keep_recent_tokens)) else {
            return Ok(None);
        };
        let parsed: Vec<(Message, Option<Value>)> = rows
            .iter()
            .filter(|row| row.seq <= through)
            .filter_map(|row| {
                let message = serde_json::from_value(row.content.clone()?).ok()?;
                Some((message, row.display.clone()))
            })
            .collect();
        let max_chars = usize::try_from(config.compact_at_tokens)
            .unwrap_or(usize::MAX)
            .saturating_mul(6);
        let conversation = lines(
            parsed
                .iter()
                .map(|(message, display)| (message, display.as_ref())),
            max_chars,
        );
        let answer = self
            .agents
            .process(Complete {
                member,
                model: session.model_id,
                reasoning: None,
                instructions: compaction::INSTRUCTIONS.to_owned(),
                prompt: format!(
                    "Previous summary:\n{}\n\nConversation:\n{conversation}",
                    summary.unwrap_or("none")
                ),
            })
            .await?;
        self.count(session.id, answer.tokens).await;
        let new_summary: String = answer.text.trim().chars().take(MAX_SUMMARY_CHARS).collect();
        self.db
            .process(SetSummary {
                id: session.id,
                summary: new_summary.clone(),
                through_seq: through,
                at: now_utc(),
            })
            .await?;
        Ok(Some((through, new_summary)))
    }

    /// Keep how the turn ended: its reply, or what it streamed since its
    /// last batch, cut off, and a notice naming the operations its dropped
    /// batch attempted. Tell its followers, and keep a finished exchange in
    /// long-term memory.
    #[allow(clippy::too_many_arguments)]
    async fn record(
        &self,
        member: MemberId,
        session: &SessionEntity,
        turn: TurnId,
        key: &[u8; 32],
        origin: &Origin,
        ending: &Ending,
        progress: Progress,
        ops: &Mutex<Vec<String>>,
    ) {
        let Progress {
            context_tokens,
            segment,
            ops_committed,
        } = progress;
        let (rows, state, chunk) = match ending {
            Ending::Finished { messages, .. } => (
                messages.iter().filter_map(row_of).collect(),
                TurnState::Finished,
                TurnChunk::Completed,
            ),
            Ending::Failed(reason) => (
                stopped_rows(
                    segment,
                    "the turn failed",
                    json!({
                        "notice": "failed",
                        "reason": reason.as_str(),
                        "attempted": attempted(ops, ops_committed),
                    }),
                ),
                TurnState::Failed,
                TurnChunk::Failed(*reason),
            ),
            Ending::Cancelled => (
                stopped_rows(
                    segment,
                    "the member stopped the turn",
                    json!({ "notice": "cancelled", "attempted": attempted(ops, ops_committed) }),
                ),
                TurnState::Cancelled,
                TurnChunk::Cancelled,
            ),
        };
        self.keep(session.id, turn, rows).await;
        let ended = self
            .db
            .process(EndTurn {
                id: turn.0,
                state,
                at: now_utc(),
            })
            .await;
        if let Err(error) = ended {
            tracing::warn!(%error, turn = %turn.0, "how a turn ended was not kept");
        }
        if let (Ending::Finished { .. }, Some(tokens)) = (ending, context_tokens) {
            let finished = self
                .db
                .process(FinishTurn {
                    id: session.id,
                    context_tokens: i64::try_from(tokens).unwrap_or(i64::MAX),
                    at: now_utc(),
                })
                .await;
            if let Err(error) = finished {
                tracing::warn!(%error, "a turn's token count was not kept");
            }
        }
        self.emit(key, chunk).await;
        if let (Ending::Finished { output, .. }, Origin::Member { text, .. }) = (ending, origin) {
            let mut content = format!("Member: {text}\nAssistant: {output}");
            let called = ops.lock().map(|ops| ops.join(", ")).unwrap_or_default();
            if !called.is_empty() {
                content.push_str(&format!("\nOperations called: {called}"));
            }
            let named = if session.title.is_empty() {
                title::from_text(text)
            } else {
                session.title.clone()
            };
            let retained = self
                .hindsight
                .process(Retain {
                    member,
                    content,
                    context: format!("home-agent: {named}"),
                    document_id: turn.0,
                })
                .await;
            if let Err(error) = retained {
                tracing::warn!(%error, "keeping a turn in long-term memory failed");
            }
        }
    }
}

/// Answer the member's `text` in session `session`, with `attachments`
/// (paths of files under `/session`). `InvalidInput` for a blank text or
/// one over 32 000 characters, more than 10 attachments, or one that is not
/// an existing file under `/session/`; [`Error::Busy`] while a turn runs.
pub struct SendMessage {
    pub guard: UseGuard,
    pub session: SessionId,
    pub text: String,
    pub attachments: Vec<String>,
}

impl Processor<SendMessage> for TurnService {
    type Output = TurnId;
    type Error = Error;

    #[tracing::instrument(name = "Service:SendMessage", skip_all, err, fields(identity = %input.guard.subject().caller.subject()))]
    async fn process(&self, input: SendMessage) -> Result<TurnId, Error> {
        let member = member_of(&input.guard.subject().caller)?;
        let text = input.text.trim();
        if text.is_empty()
            || text.chars().count() > MAX_TEXT_CHARS
            || input.attachments.len() > MAX_ATTACHMENTS
        {
            return Err(base::Error::InvalidInput.into());
        }
        let session = self.find(member, input.session).await?;
        let vfs = self.files.vfs(member, Some(session.id));
        let mut attachments = Vec::with_capacity(input.attachments.len());
        for path in input.attachments {
            if !path.starts_with("/session/") {
                return Err(base::Error::InvalidInput.into());
            }
            let entry = vfs
                .stat(&path)
                .await
                .map_err(|_| base::Error::InvalidInput)?
                .ok_or(base::Error::InvalidInput)?;
            attachments.push((entry.path, entry.size_bytes));
        }
        // A message sent is a use of the session's model and level.
        self.db
            .process(UpsertPreference {
                member,
                model: session.model_id,
                reasoning: session.reasoning,
                at: now_utc(),
            })
            .await?;
        let lock = self.lock(session.id).await?;
        // The ends of work that waited for the member go with this message.
        let notices = match self.notices.take(session.id).await {
            Ok(notices) => notices.into_iter().map(|notice| notice.text).collect(),
            Err(error) => {
                self.release(session.id, lock).await;
                return Err(error);
            }
        };
        self.start(
            input.guard,
            member,
            session,
            lock,
            Origin::Member {
                text: text.to_owned(),
                attachments,
                notices,
            },
        )
        .await
    }
}

/// Allow or refuse pending approval `approval` of session `session`, and
/// start a turn telling the agent. `NotFound` for no such pending approval;
/// [`Error::Busy`] while a turn runs.
pub struct DecideApproval {
    pub guard: UseGuard,
    pub session: SessionId,
    pub approval: Uuid,
    pub approve: bool,
}

impl Processor<DecideApproval> for TurnService {
    type Output = TurnId;
    type Error = Error;

    #[tracing::instrument(name = "Service:DecideApproval", skip_all, err, fields(identity = %input.guard.subject().caller.subject()))]
    async fn process(&self, input: DecideApproval) -> Result<TurnId, Error> {
        let member = member_of(&input.guard.subject().caller)?;
        let session = self.find(member, input.session).await?;
        let lock = self.lock(session.id).await?;
        let decided = self
            .db
            .process(DecideApprovalRow {
                id: input.approval,
                session: session.id,
                state: if input.approve {
                    ApprovalState::Approved
                } else {
                    ApprovalState::Denied
                },
                at: now_utc(),
            })
            .await;
        let approval = match decided {
            Ok(Some(approval)) => approval,
            Ok(None) => {
                self.release(session.id, lock).await;
                return Err(base::Error::NotFound.into());
            }
            Err(error) => {
                self.release(session.id, lock).await;
                return Err(error.into());
            }
        };
        let text = if input.approve {
            format!(
                "The member approved {}.{} with the arguments {}. Call it now with exactly these \
                 arguments.",
                approval.toolset, approval.op, approval.args
            )
        } else {
            format!(
                "The member denied {}.{} with the arguments {}. Do not call it; go on without it.",
                approval.toolset, approval.op, approval.args
            )
        };
        self.start(
            input.guard,
            member,
            session,
            lock,
            Origin::Internal { text },
        )
        .await
    }
}

/// Stop session `session`'s running turn, if any.
pub struct CancelTurn {
    pub guard: UseGuard,
    pub session: SessionId,
}

impl Processor<CancelTurn> for TurnService {
    type Output = ();
    type Error = Error;

    #[tracing::instrument(name = "Service:CancelTurn", skip_all, err, fields(identity = %input.guard.subject().caller.subject()))]
    async fn process(&self, input: CancelTurn) -> Result<(), Error> {
        let member = member_of(&input.guard.subject().caller)?;
        let session = self.find(member, input.session).await?;
        if let Some(live) = self
            .redis
            .process(LIVE_TURN.get(session.id.0.as_bytes()))
            .await?
        {
            self.redis
                .process(TURN_CANCEL.complete(&turn_key(session.id.0, live.turn_id), Cancelled))
                .await?;
        }
        Ok(())
    }
}

/// Follow turn `turn` of session `session` from event `from` on.
/// `NotFound` for another member's session.
pub struct SubscribeTurn {
    pub guard: UseGuard,
    pub session: SessionId,
    pub turn: TurnId,
    pub from: u64,
}

/// A turn's events, as they come.
pub struct TurnSubscription {
    inner: StreamBufferSubscription<TurnChunk, ConnectionManager>,
}

impl TurnSubscription {
    /// The next event, waiting for it; `None` after the turn's last one.
    pub async fn next(&mut self) -> Result<Option<TurnChunk>, Error> {
        Ok(self.inner.recv().await?)
    }
}

impl Processor<SubscribeTurn> for TurnService {
    type Output = TurnSubscription;
    type Error = Error;

    #[tracing::instrument(name = "Service:SubscribeTurn", skip_all, err, fields(identity = %input.guard.subject().caller.subject()))]
    async fn process(&self, input: SubscribeTurn) -> Result<TurnSubscription, Error> {
        let member = member_of(&input.guard.subject().caller)?;
        let session = self.find(member, input.session).await?;
        let inner = self
            .redis
            .process(TURN_STREAM.subscribe(
                &turn_key(session.id.0, input.turn.0),
                input.from,
                &self.hub,
            ))
            .await?;
        Ok(TurnSubscription { inner })
    }
}
