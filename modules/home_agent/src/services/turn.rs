//! `TurnService`: a turn, one message and the agent's reply.
//!
//! A turn starts in the request ([`SendMessage`], [`DecideApproval`]): it
//! takes the session's lock, marks the turn live and answers its ID. The
//! run then goes on in a task of the process that took the request, and
//! streams its events through Redis ([`TURN_STREAM`]), so the member can
//! follow it from any replica ([`SubscribeTurn`]). What the turn said is
//! kept in PostgreSQL as it ends. A turn is not resumed after a restart:
//! the lock and the live marker expire within a minute, and the next turn
//! tells the model that no reply was produced.

use crate::config::HomeAgentConfig;
use crate::entities::db::approval::{ApprovalState, DecideApproval as DecideApprovalRow};
use crate::entities::db::message::{
    AppendMessages, ListHistory, MessageEntity, MessageKind, NewMessage,
};
use crate::entities::db::session::{
    FindSession, FinishTurn, NameSession, SessionEntity, SessionId, SetSummary, TouchSession,
};
use crate::entities::redis::turn::{
    Cancelled, LIVE_TURN, LiveTurn, TURN_CANCEL, TURN_LOCK, TURN_STREAM, TurnChunk, TurnFailure,
    turn_key,
};
use crate::error::Error;
use crate::services::approval::ApprovalGate;
use crate::services::files::FilesService;
use crate::services::hosts::files::FilesHost;
use crate::services::hosts::memory::MemoryHost;
use crate::services::hosts::skills::SkillsHost;
use crate::services::hosts::web::WebHost;
use crate::services::memory::MemoryBank;
use crate::services::prompt::{
    INSTRUCTIONS, WEB_INSTRUCTIONS, context, internal_message, user_message,
};
use crate::services::skills::SkillService;
use crate::services::web::WebService;
use crate::services::{UseGuard, member_of, now_utc};
use crate::utils::compaction::{self, cut, estimate_tokens, lines};
use crate::utils::title;
use ai_agent::services::memory::{Configured, MemoryService, Recall, Retain};
use ai_agent::services::run::{AgentService, Complete, FailureReason, RunEvent, StartRun};
use automation_script::HostObject;
use base::entities::redis::RedisDb;
use base::services::config::{ConfigLoader, LoadConfig};
use kanau::processor::Processor;
use membership::entities::db::member::MemberId;
use redis::aio::ConnectionManager;
use rig::completion::Message;
use serde_json::{Value, json};
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime};
use time::OffsetDateTime;
use uuid::Uuid;
use wakuwaku::entity::Db;
use wakuwaku::entity::ReadWrite;
use wakuwaku::entity::redis::collection::lock::{Lock, LockToken};
use wakuwaku::entity::redis::dynamic::stream_buffer::StreamBufferSubscription;
use wakuwaku::entity::redis::watch_hub::WatchHub;
use wakuwaku::entity::sqlx::backend::PgSource;

const MAX_TEXT_CHARS: usize = 32_000;
const MAX_ATTACHMENTS: usize = 10;
/// How much of a tool result a turn's followers are sent.
const MAX_RESULT_BYTES: usize = 16 * 1024;
/// How often a running turn renews its lock and live marker.
const HEARTBEAT: Duration = Duration::from_secs(20);
/// How long a turn listens for its cancel signal.
const CANCEL_WAIT: Duration = Duration::from_secs(3600);
/// What the model is told in place of a reply that never came.
const NO_REPLY: &str = "[No reply was produced for the previous message.]";
/// The longest summary kept, in characters.
const MAX_SUMMARY_CHARS: usize = 12_000;

/// A turn.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct TurnId(pub Uuid);

/// The lock of one session's turns.
type TurnLock = LockToken<Lock<[u8]>>;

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
        }
    }
}

/// What a turn answers.
#[derive(Debug, Clone)]
enum Origin {
    /// The member's message and the files it carries, `(path, size)`.
    Member {
        text: String,
        attachments: Vec<(String, u64)>,
    },
    /// Veritas's notice on the member's behalf.
    Internal { text: String },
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
        messages: Vec<Message>,
    },
    Failed {
        reason: TurnFailure,
        messages: Vec<Message>,
    },
    Cancelled,
}

impl Ending {
    const fn failed(reason: TurnFailure) -> Self {
        Self::Failed {
            reason,
            messages: Vec::new(),
        }
    }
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

/// The model's history from `rows`: each user, assistant and tool row's
/// content, with a placeholder reply after a member message that got none.
/// The ID of a row whose content no longer parses.
fn history_of(rows: &[MessageEntity]) -> Result<Vec<Message>, Uuid> {
    let mut history = Vec::with_capacity(rows.len());
    let mut last_user = false;
    for row in rows {
        if row.kind == MessageKind::Notice {
            continue;
        }
        let content = row.content.clone().ok_or(row.id)?;
        let message: Message = serde_json::from_value(content).map_err(|_| row.id)?;
        if row.kind == MessageKind::User && last_user {
            history.push(Message::assistant(NO_REPLY));
        }
        last_user = row.kind == MessageKind::User;
        history.push(message);
    }
    if last_user {
        history.push(Message::assistant(NO_REPLY));
    }
    Ok(history)
}

/// The row a message of a run is kept as; system messages are not kept.
fn row_of(message: &Message) -> Option<NewMessage> {
    let kind = match message {
        Message::Assistant(_) => MessageKind::Assistant,
        Message::User { .. } => MessageKind::Tool,
        Message::System { .. } => return None,
    };
    Some(NewMessage {
        id: Uuid::now_v7(),
        kind,
        content: serde_json::to_value(message).ok(),
        display: None,
    })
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

    /// Mark the turn live, open its stream and run it in the background.
    async fn start(
        &self,
        guard: UseGuard,
        member: MemberId,
        session: SessionEntity,
        lock: TurnLock,
        origin: Origin,
    ) -> Result<TurnId, Error> {
        let turn = TurnId(Uuid::now_v7());
        let key = turn_key(session.id.0, turn.0);
        let opened = async {
            self.redis
                .process(LIVE_TURN.put(session.id.0.as_bytes(), LiveTurn { turn_id: turn.0 }))
                .await?;
            self.redis
                .process(TURN_STREAM.append(&key, TurnChunk::Started))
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

    /// Run the turn to its end, keep what it said, and close it.
    async fn drive(self, start: Start) {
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
        let ending = match self
            .prepare(guard, member, &session, turn, &origin, &key, ops.clone())
            .await
        {
            Ok(run) => self.follow(run, &session, &key, &lock).await,
            Err(error) => {
                tracing::warn!(%error, turn = %turn.0, "a turn failed to start");
                (Ending::failed(failure_of(&error)), None)
            }
        };
        let (ending, context_tokens) = ending;
        self.record(
            member,
            &session,
            turn,
            &key,
            &origin,
            ending,
            context_tokens,
            &ops,
        )
        .await;
        if let Err(error) = self.redis.process(TURN_STREAM.finish(&key)).await {
            tracing::warn!(%error, "a turn's stream was not finished");
        }
        self.release(session.id, lock).await;
    }

    /// Steps before the run: the history, the user message, a summary when
    /// the session is long, and the run itself.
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
    ) -> Result<ai_agent::services::run::MeteredRun, Error> {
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
        let mut hosts: Vec<Arc<dyn HostObject>> = vec![
            Arc::new(FilesHost::new(vfs.clone())),
            Arc::new(SkillsHost::new(self.skills.clone(), member)),
        ];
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
        let search = self.web.search_configured().await?;
        let mut instructions = INSTRUCTIONS.to_owned();
        if search || session.internet {
            hosts.push(Arc::new(WebHost::new(
                self.web.clone(),
                vfs,
                search,
                session.internet,
            )));
            instructions.push_str("\n\n");
            instructions.push_str(WEB_INSTRUCTIONS);
        }
        let skills = self.skills.index(member).await?;
        let pinned = self.bank.pinned(member).await?;
        let gate = ApprovalGate::new(self.db.clone(), self.redis.clone(), session.id, *key, ops);
        Ok(self
            .agents
            .process(StartRun {
                guard,
                model: session.model_id,
                instructions,
                context: context(&skills, &pinned, summary.as_deref()),
                history,
                prompt,
                toolsets: session.toolsets.clone(),
                gate: Some(Arc::new(gate)),
                hosts,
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
            Origin::Member { text, attachments } => {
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
                    user_message(text, attachments, &recalled, now()),
                    json!({ "text": text, "attachments": paths, "internal": false }),
                )
            }
            Origin::Internal { text } => (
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
        let output = self
            .agents
            .process(Complete {
                member,
                model: session.model_id,
                instructions: compaction::INSTRUCTIONS.to_owned(),
                prompt: format!(
                    "Previous summary:\n{}\n\nConversation:\n{conversation}",
                    summary.unwrap_or("none")
                ),
            })
            .await?;
        let new_summary: String = output.trim().chars().take(MAX_SUMMARY_CHARS).collect();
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

    /// Stream the run's events to the turn's followers until it ends or is
    /// cancelled, renewing the lock and the live marker meanwhile. The
    /// ending and the tokens of its last model call.
    async fn follow(
        &self,
        mut run: ai_agent::services::run::MeteredRun,
        session: &SessionEntity,
        key: &[u8; 32],
        lock: &TurnLock,
    ) -> (Ending, Option<u64>) {
        // The run makes progress in a task of its own, so neither a tick
        // nor the cancel signal interrupts it half-way through an event.
        let (events, mut received) = tokio::sync::mpsc::channel(16);
        let pump = tokio::spawn(async move {
            while let Some(event) = run.next().await {
                if events.send(event).await.is_err() {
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
        let mut context_tokens = None;
        let ending = loop {
            tokio::select! {
                event = received.recv() => {
                    let Some(event) = event else {
                        break Ending::failed(TurnFailure::Internal);
                    };
                    match event {
                        RunEvent::Text(text) => self.emit(key, TurnChunk::Text(text)).await,
                        RunEvent::Reasoning(text) => {
                            self.emit(key, TurnChunk::Reasoning(text)).await;
                        }
                        RunEvent::ToolCall { call_id, name, arguments } => {
                            self.emit(key, TurnChunk::ToolCall {
                                call_id,
                                name,
                                arguments_json: arguments.to_string(),
                            })
                            .await;
                        }
                        RunEvent::ToolResult { call_id, output, is_error } => {
                            self.emit(key, TurnChunk::ToolResult {
                                call_id,
                                output: cut_bytes(output, MAX_RESULT_BYTES),
                                is_error,
                            })
                            .await;
                        }
                        RunEvent::TurnRetried => self.emit(key, TurnChunk::TurnRetried).await,
                        RunEvent::Usage { input_tokens, output_tokens } => {
                            context_tokens = Some(input_tokens.saturating_add(output_tokens));
                        }
                        RunEvent::Finished { output, messages } => {
                            break Ending::Finished { output, messages };
                        }
                        RunEvent::Failed { reason, messages } => {
                            break Ending::Failed { reason: turn_failure(reason), messages };
                        }
                    }
                }
                cancelled = &mut cancel, if listening => {
                    match cancelled {
                        Ok(Some(Cancelled)) => break Ending::Cancelled,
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
        (ending, context_tokens)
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

    /// Keep what the turn said, tell its followers how it ended, and keep
    /// a finished exchange in long-term memory.
    #[allow(clippy::too_many_arguments)]
    async fn record(
        &self,
        member: MemberId,
        session: &SessionEntity,
        turn: TurnId,
        key: &[u8; 32],
        origin: &Origin,
        ending: Ending,
        context_tokens: Option<u64>,
        ops: &Mutex<Vec<String>>,
    ) {
        let (messages, notice, chunk) = match &ending {
            Ending::Finished { messages, .. } => (messages.as_slice(), None, TurnChunk::Completed),
            Ending::Failed { reason, messages } => (
                messages.as_slice(),
                Some(json!({ "notice": "failed", "reason": reason.as_str() })),
                TurnChunk::Failed(*reason),
            ),
            Ending::Cancelled => (
                [].as_slice(),
                Some(json!({ "notice": "cancelled" })),
                TurnChunk::Cancelled,
            ),
        };
        let mut rows: Vec<NewMessage> = messages.iter().filter_map(row_of).collect();
        if let Some(display) = notice {
            rows.push(NewMessage {
                id: Uuid::now_v7(),
                kind: MessageKind::Notice,
                content: None,
                display: Some(display),
            });
        }
        let kept = self
            .db
            .process(AppendMessages {
                session: session.id,
                turn: turn.0,
                rows,
            })
            .await;
        if let Err(error) = kept {
            tracing::error!(%error, turn = %turn.0, "what a turn said was not kept");
        }
        if let (Ending::Finished { .. }, Some(tokens)) = (&ending, context_tokens) {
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
        if let (Ending::Finished { output, .. }, Origin::Member { text, .. }) = (&ending, origin) {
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

    #[tracing::instrument(skip_all, err)]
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
        let lock = self.lock(session.id).await?;
        self.start(
            input.guard,
            member,
            session,
            lock,
            Origin::Member {
                text: text.to_owned(),
                attachments,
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

    #[tracing::instrument(skip_all, err)]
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

    #[tracing::instrument(skip_all, err)]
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

    #[tracing::instrument(skip_all, err)]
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

#[cfg(test)]
mod tests {
    use super::*;
    use time::macros::datetime;

    fn row(seq: i64, kind: MessageKind, content: Option<Message>) -> MessageEntity {
        MessageEntity {
            id: Uuid::from_u128(seq as u128),
            session_id: SessionId(Uuid::nil()),
            seq,
            turn_id: Uuid::nil(),
            kind,
            content: content.map(|message| serde_json::to_value(message).unwrap()),
            display: None,
            created_at: datetime!(2026-12-20 10:00),
        }
    }

    #[test]
    fn a_member_message_without_a_reply_gets_a_placeholder() {
        let rows = [
            row(1, MessageKind::User, Some(Message::user("one"))),
            row(2, MessageKind::Notice, None),
            row(3, MessageKind::User, Some(Message::user("two"))),
            row(4, MessageKind::Assistant, Some(Message::assistant("ok"))),
            row(5, MessageKind::User, Some(Message::user("three"))),
        ];
        let history = history_of(&rows).unwrap();
        let placeholder = Message::assistant(NO_REPLY);
        assert_eq!(
            history,
            [
                Message::user("one"),
                placeholder.clone(),
                Message::user("two"),
                Message::assistant("ok"),
                Message::user("three"),
                placeholder,
            ]
        );
    }

    #[test]
    fn a_result_is_cut_on_a_character_boundary() {
        assert_eq!(cut_bytes("aé".into(), 2), "a");
        assert_eq!(cut_bytes("abc".into(), 5), "abc");
    }
}
