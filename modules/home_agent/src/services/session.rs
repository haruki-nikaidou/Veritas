//! `SessionService`: a member's conversations, and what the web app shows
//! of them. Every operation reaches only the guard's member's sessions:
//! another member's is `NotFound`.

use crate::entities::db::approval::{ApprovalEntity, ListPendingApprovals};
use crate::entities::db::message::{ListPage, MessageEntity, MessageKind};
use crate::entities::db::session::{
    DeleteSession as DeleteSessionRow, FindSession, InsertSession, ListSessions as ListSessionRows,
    SessionEntity, SessionId, UpdateSession as UpdateSessionRow,
};
use crate::entities::db::turn::ListRunningTurns;
use crate::entities::redis::turn::{LIVE_TURN, TURN_LOCK, TurnFailure};
use crate::error::Error;
use crate::services::files::FilesService;
use crate::services::turn::interrupt_stale;
use crate::services::web::WebService;
use crate::services::{UseGuard, member_of, now_utc};
use ai_agent::services::run::{AgentService, UsableModels};
use ai_toolset::Toolsets;
use base::entities::redis::RedisDb;
use kanau::processor::Processor;
use rig::completion::Message;
use rig::completion::message::{AssistantContent, StopReason, UserContent};
use serde_json::Value;
use uuid::Uuid;
use wakuwaku::entity::sqlx::backend::PgSource;
use wakuwaku::entity::{Db, ReadWrite};

/// Toolsets a new session starts without.
const OFF_BY_DEFAULT: &[&str] = &["applications"];
/// The most sessions a listing answers.
const MAX_SESSIONS: i64 = 200;
/// The most messages a page answers.
const PAGE_MESSAGES: i64 = 300;
const MAX_TITLE_CHARS: usize = 120;

/// Keeps and shows sessions.
#[derive(Clone)]
pub struct SessionService {
    db: Db<PgSource, ReadWrite>,
    redis: RedisDb<ReadWrite>,
    agents: AgentService,
    toolsets: Toolsets,
    files: FilesService,
    web: WebService,
}

impl SessionService {
    pub const fn new(
        db: Db<PgSource, ReadWrite>,
        redis: RedisDb<ReadWrite>,
        agents: AgentService,
        toolsets: Toolsets,
        files: FilesService,
        web: WebService,
    ) -> Self {
        Self {
            db,
            redis,
            agents,
            toolsets,
            files,
            web,
        }
    }

    /// What the guard's member may choose for a session.
    async fn options(&self, guard: UseGuard) -> Result<Options, Error> {
        let caller = guard.subject().caller.clone();
        let mut toolsets = Vec::new();
        for toolset in self.toolsets.iter() {
            let permitted = toolset.permitted(&caller).await.map_err(|error| {
                base::Error::Io(anyhow::anyhow!("the toolsets' permission gate: {error}"))
            })?;
            if !permitted.is_empty() {
                toolsets.push(ToolsetChoice {
                    namespace: toolset.namespace().to_owned(),
                    description: toolset.description().to_owned(),
                    default_on: !OFF_BY_DEFAULT.contains(&toolset.namespace()),
                });
            }
        }
        let models = self.agents.process(UsableModels { guard }).await?;
        Ok(Options {
            models: models.models,
            default_model: models.default_model,
            toolsets,
            search: self.web.search_configured().await?,
        })
    }

    /// End session `session`'s turns that are still marked running while
    /// no turn holds its lock: the process running them stopped. Nothing
    /// when a turn holds the lock.
    async fn interrupt_stale(&self, session: SessionId) -> Result<(), Error> {
        if self
            .db
            .process(ListRunningTurns { session })
            .await?
            .is_empty()
        {
            return Ok(());
        }
        let Some(lock) = self
            .redis
            .process(TURN_LOCK.try_lock(session.0.as_bytes()))
            .await?
        else {
            return Ok(());
        };
        let interrupted = interrupt_stale(&self.db, session, &lock).await;
        if let Err(error) = self.redis.process(lock.release()).await {
            tracing::warn!(%error, "a turn lock stays until it expires");
        }
        interrupted
    }
}

/// `InvalidInput` unless `model` and every namespace of `toolsets` are
/// among `options`.
fn check_choice(options: &Options, model: Option<Uuid>, toolsets: &[String]) -> Result<(), Error> {
    let model_ok = model.is_none_or(|model| options.models.iter().any(|(id, _)| *id == model));
    let toolsets_ok = toolsets.iter().all(|namespace| {
        options
            .toolsets
            .iter()
            .any(|choice| &choice.namespace == namespace)
    });
    if model_ok && toolsets_ok {
        Ok(())
    } else {
        Err(base::Error::InvalidInput.into())
    }
}

/// A toolset a session may use.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ToolsetChoice {
    pub namespace: String,
    pub description: String,
    /// Whether a new session starts with it.
    pub default_on: bool,
}

/// What a member may choose for a session.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Options {
    /// `(id, display name)` by display name.
    pub models: Vec<(Uuid, String)>,
    pub default_model: Option<Uuid>,
    /// The toolsets the member may use something of.
    pub toolsets: Vec<ToolsetChoice>,
    /// Whether a web search backend is configured.
    pub search: bool,
}

/// What the guard's member may choose for a session.
pub struct GetOptions {
    pub guard: UseGuard,
}

impl Processor<GetOptions> for SessionService {
    type Output = Options;
    type Error = Error;

    #[tracing::instrument(skip_all, err)]
    async fn process(&self, input: GetOptions) -> Result<Options, Error> {
        self.options(input.guard).await
    }
}

/// Start a session of the guard's member. `InvalidInput` for a model or a
/// toolset not among its options.
pub struct CreateSession {
    pub guard: UseGuard,
    pub model: Option<Uuid>,
    pub toolsets: Vec<String>,
    pub internet: bool,
}

impl Processor<CreateSession> for SessionService {
    type Output = SessionEntity;
    type Error = Error;

    #[tracing::instrument(skip_all, err)]
    async fn process(&self, input: CreateSession) -> Result<SessionEntity, Error> {
        let member = member_of(&input.guard.subject().caller)?;
        let options = self.options(input.guard).await?;
        check_choice(&options, input.model, &input.toolsets)?;
        Ok(self
            .db
            .process(InsertSession {
                id: SessionId::generate(),
                member,
                model: input.model,
                toolsets: input.toolsets,
                internet: input.internet,
            })
            .await?)
    }
}

/// The guard's member's 200 most recently updated sessions.
pub struct ListSessions {
    pub guard: UseGuard,
}

impl Processor<ListSessions> for SessionService {
    type Output = Vec<SessionEntity>;
    type Error = Error;

    #[tracing::instrument(skip_all, err)]
    async fn process(&self, input: ListSessions) -> Result<Vec<SessionEntity>, Error> {
        let member = member_of(&input.guard.subject().caller)?;
        Ok(self
            .db
            .process(ListSessionRows {
                member,
                limit: MAX_SESSIONS,
            })
            .await?)
    }
}

/// A tool call's result.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ToolOutput {
    pub output: String,
    pub is_error: bool,
}

/// A part of the agent's message.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Part {
    Text(String),
    Reasoning(String),
    ToolCall {
        call_id: String,
        name: String,
        arguments_json: String,
        /// `None`: no result was kept.
        result: Option<ToolOutput>,
    },
}

/// Why the member is told about a turn.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Notice {
    Failed(TurnFailure),
    Cancelled,
    /// The process running it stopped.
    Interrupted,
}

/// A message as the web app shows it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MessageView {
    User {
        id: Uuid,
        seq: i64,
        text: String,
        attachments: Vec<String>,
        /// Written by Veritas (an approval decision), not the member.
        internal: bool,
    },
    Assistant {
        id: Uuid,
        seq: i64,
        parts: Vec<Part>,
        /// Cut off when its turn stopped or failed.
        stopped: bool,
    },
    Notice {
        id: Uuid,
        seq: i64,
        notice: Notice,
        /// The operations a tool batch the turn dropped had attempted, as
        /// `<toolset>.<op>`; they may have taken effect.
        attempted: Vec<String>,
    },
}

/// The text of a tool result's parts.
fn tool_text(content: &[rig::completion::message::ToolResultContent]) -> String {
    content
        .iter()
        .map(|part| part.to_text("[binary]"))
        .collect::<Vec<_>>()
        .join("\n")
}

/// `rows`, in order, as the web app shows them: a `tool` row's results
/// join the calls of the nearest assistant message before it.
pub fn views(rows: Vec<MessageEntity>) -> Vec<MessageView> {
    let mut views: Vec<MessageView> = Vec::with_capacity(rows.len());
    for row in rows {
        match row.kind {
            MessageKind::User => {
                let display = row.display.unwrap_or(Value::Null);
                views.push(MessageView::User {
                    id: row.id,
                    seq: row.seq,
                    text: display
                        .get("text")
                        .and_then(Value::as_str)
                        .unwrap_or_default()
                        .to_owned(),
                    attachments: display
                        .get("attachments")
                        .and_then(Value::as_array)
                        .map(|paths| {
                            paths
                                .iter()
                                .filter_map(Value::as_str)
                                .map(str::to_owned)
                                .collect()
                        })
                        .unwrap_or_default(),
                    internal: display
                        .get("internal")
                        .and_then(Value::as_bool)
                        .unwrap_or(false),
                });
            }
            MessageKind::Assistant => {
                let Some(Message::Assistant(turn)) = row
                    .content
                    .and_then(|content| serde_json::from_value(content).ok())
                else {
                    continue;
                };
                let stopped = matches!(turn.stop, Some(StopReason::Aborted(_)));
                let parts = turn
                    .content
                    .into_iter()
                    .filter_map(|part| match part {
                        AssistantContent::Text(text) => Some(Part::Text(text.text)),
                        AssistantContent::Reasoning(reasoning) => {
                            Some(Part::Reasoning(reasoning.text))
                        }
                        AssistantContent::ToolCall(call) => Some(Part::ToolCall {
                            call_id: call.id.to_string(),
                            name: call.function.name.to_string(),
                            arguments_json: Value::Object(call.function.arguments).to_string(),
                            result: None,
                        }),
                        _ => None,
                    })
                    .collect();
                views.push(MessageView::Assistant {
                    id: row.id,
                    seq: row.seq,
                    parts,
                    stopped,
                });
            }
            MessageKind::Tool => {
                let Some(Message::User { content }) = row
                    .content
                    .and_then(|content| serde_json::from_value(content).ok())
                else {
                    continue;
                };
                let Some(MessageView::Assistant { parts, .. }) = views
                    .iter_mut()
                    .rev()
                    .find(|view| matches!(view, MessageView::Assistant { .. }))
                else {
                    continue;
                };
                for part in content {
                    let UserContent::ToolResult(result) = part else {
                        continue;
                    };
                    let id = result.call.to_string();
                    for part in parts.iter_mut() {
                        if let Part::ToolCall {
                            call_id,
                            result: slot,
                            ..
                        } = part
                            && *call_id == id
                        {
                            *slot = Some(ToolOutput {
                                output: tool_text(&result.content),
                                is_error: result.is_error,
                            });
                        }
                    }
                }
            }
            MessageKind::Notice => {
                let display = row.display.unwrap_or(Value::Null);
                let notice = match display.get("notice").and_then(Value::as_str) {
                    Some("cancelled") => Notice::Cancelled,
                    Some("interrupted") => Notice::Interrupted,
                    _ => Notice::Failed(
                        display
                            .get("reason")
                            .and_then(Value::as_str)
                            .and_then(TurnFailure::parse)
                            .unwrap_or(TurnFailure::Internal),
                    ),
                };
                let attempted = display
                    .get("attempted")
                    .and_then(Value::as_array)
                    .map(|ops| {
                        ops.iter()
                            .filter_map(Value::as_str)
                            .map(str::to_owned)
                            .collect()
                    })
                    .unwrap_or_default();
                views.push(MessageView::Notice {
                    id: row.id,
                    seq: row.seq,
                    notice,
                    attempted,
                });
            }
        }
    }
    views
}

/// A session with a page of its messages.
#[derive(Debug, Clone)]
pub struct SessionDetail {
    pub session: SessionEntity,
    /// Oldest first.
    pub messages: Vec<MessageView>,
    pub pending: Vec<ApprovalEntity>,
    /// The turn running now.
    pub live_turn: Option<Uuid>,
}

/// The guard's member's session `id` with the 300 messages before
/// `before_seq` (`None`: the newest). A turn found running that no process
/// runs any more is ended as interrupted first.
pub struct GetSession {
    pub guard: UseGuard,
    pub id: SessionId,
    pub before_seq: Option<i64>,
}

impl Processor<GetSession> for SessionService {
    type Output = SessionDetail;
    type Error = Error;

    #[tracing::instrument(skip_all, err)]
    async fn process(&self, input: GetSession) -> Result<SessionDetail, Error> {
        let member = member_of(&input.guard.subject().caller)?;
        let session = self
            .db
            .process(FindSession {
                id: input.id,
                member,
            })
            .await?
            .ok_or(base::Error::NotFound)?;
        let live_turn = self
            .redis
            .process(LIVE_TURN.get(session.id.0.as_bytes()))
            .await?
            .map(|live| live.turn_id);
        if live_turn.is_none() {
            self.interrupt_stale(session.id).await?;
        }
        let mut rows = self
            .db
            .process(ListPage {
                session: session.id,
                before_seq: input.before_seq.unwrap_or(i64::MAX),
                limit: PAGE_MESSAGES,
            })
            .await?;
        rows.reverse();
        let pending = self
            .db
            .process(ListPendingApprovals {
                session: session.id,
            })
            .await?;
        Ok(SessionDetail {
            session,
            messages: views(rows),
            pending,
            live_turn,
        })
    }
}

/// Replace the title, model, toolsets and internet access of the guard's
/// member's session. `InvalidInput` for a title over 120 characters, or a
/// model or toolset not among its options.
pub struct UpdateSession {
    pub guard: UseGuard,
    pub id: SessionId,
    pub title: String,
    pub model: Option<Uuid>,
    pub toolsets: Vec<String>,
    pub internet: bool,
}

impl Processor<UpdateSession> for SessionService {
    type Output = SessionEntity;
    type Error = Error;

    #[tracing::instrument(skip_all, err)]
    async fn process(&self, input: UpdateSession) -> Result<SessionEntity, Error> {
        let member = member_of(&input.guard.subject().caller)?;
        let title = input.title.trim().to_owned();
        if title.chars().count() > MAX_TITLE_CHARS {
            return Err(base::Error::InvalidInput.into());
        }
        let options = self.options(input.guard).await?;
        check_choice(&options, input.model, &input.toolsets)?;
        Ok(self
            .db
            .process(UpdateSessionRow {
                id: input.id,
                member,
                title,
                model: input.model,
                toolsets: input.toolsets,
                internet: input.internet,
                at: now_utc(),
            })
            .await?
            .ok_or(base::Error::NotFound)?)
    }
}

/// Delete the guard's member's session with its messages and files.
/// [`Error::Busy`] while a turn runs.
pub struct DeleteSession {
    pub guard: UseGuard,
    pub id: SessionId,
}

impl Processor<DeleteSession> for SessionService {
    type Output = ();
    type Error = Error;

    #[tracing::instrument(skip_all, err)]
    async fn process(&self, input: DeleteSession) -> Result<(), Error> {
        let member = member_of(&input.guard.subject().caller)?;
        self.db
            .process(FindSession {
                id: input.id,
                member,
            })
            .await?
            .ok_or(base::Error::NotFound)?;
        if self
            .redis
            .process(LIVE_TURN.get(input.id.0.as_bytes()))
            .await?
            .is_some()
        {
            return Err(Error::Busy);
        }
        self.files.purge_session(member, input.id).await?;
        self.db
            .process(DeleteSessionRow {
                id: input.id,
                member,
            })
            .await?;
        Ok(())
    }
}
