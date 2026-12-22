//! `SessionService`: a member's conversations, and what the web app shows
//! of them. Every operation reaches only the guard's member's sessions:
//! another member's is `NotFound`.

mod activity;
mod title;

pub use activity::{Activity, GetActivity};
pub use title::RegenerateTitle;

use crate::entities::db::approval::{ApprovalEntity, ListPendingApprovals};
use crate::entities::db::message::{ListPage, MessageEntity, MessageKind};
use crate::entities::db::preference::{FindPreference, UpsertPreference};
use crate::entities::db::session::{
    DeleteSession as DeleteSessionRow, FindSession, InsertSession, ListSessions as ListSessionRows,
    ReasoningLevel, SessionEntity, SessionId, UpdateSession as UpdateSessionRow,
};
use crate::entities::db::turn::ListRunningTurns;
use crate::entities::db::work_notice::{ListWaitingNotices, WorkNoticeEntity};
use crate::entities::redis::turn::{LIVE_TURN, TURN_LOCK, TurnFailure};
use crate::error::Error;
use crate::services::files::FilesService;
use crate::services::turn::interrupt_stale;
use crate::services::web::WebService;
use crate::services::{UseGuard, member_of, now_utc};
use ai_agent::services::gateway::EnabledModel;
use ai_agent::services::run::{AgentService, UsableModels};
use ai_background_task::services::task::{CancelLabelled, TaskService};
use ai_toolset::Toolsets;
use base::entities::redis::RedisDb;
use kanau::processor::Processor;
use membership::entities::db::member::MemberId;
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
    tasks: TaskService,
}

impl SessionService {
    pub const fn new(
        db: Db<PgSource, ReadWrite>,
        redis: RedisDb<ReadWrite>,
        agents: AgentService,
        toolsets: Toolsets,
        files: FilesService,
        web: WebService,
        tasks: TaskService,
    ) -> Self {
        Self {
            db,
            redis,
            agents,
            toolsets,
            files,
            web,
            tasks,
        }
    }

    /// What the guard's member may choose for a session, and what they
    /// chose last.
    async fn options(&self, guard: UseGuard) -> Result<Options, Error> {
        let member = member_of(&guard.subject().caller)?;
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
        let preferences = self
            .db
            .process(FindPreference { member })
            .await?
            .map(|row| Preferences {
                model: row.model_id,
                reasoning: row.reasoning,
            })
            .unwrap_or_default();
        Ok(Options {
            models: models.models.into_iter().map(ModelChoice::from).collect(),
            default_model: models.default_model,
            toolsets,
            search: self.web.search_configured().await?,
            preferences,
        })
    }

    /// Keep `model` and `reasoning` as what `member` chose last.
    async fn remember(&self, member: MemberId, preferences: Preferences) -> Result<(), Error> {
        self.db
            .process(UpsertPreference {
                member,
                model: preferences.model,
                reasoning: preferences.reasoning,
                at: now_utc(),
            })
            .await?;
        Ok(())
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

/// `InvalidInput` unless `model` is among `options`, and `reasoning` is a
/// level of the model a session on `model` runs on (`None`: the default
/// model).
fn check_model(
    options: &Options,
    model: Option<Uuid>,
    reasoning: Option<ReasoningLevel>,
) -> Result<(), Error> {
    let find = |id: Uuid| options.models.iter().find(|choice| choice.id == id);
    let model_ok = model.is_none_or(|id| find(id).is_some());
    let reasoning_ok = reasoning.is_none_or(|level| {
        model
            .or(options.default_model)
            .and_then(find)
            .is_some_and(|choice| choice.levels.contains(&level))
    });
    if model_ok && reasoning_ok {
        Ok(())
    } else {
        Err(base::Error::InvalidInput.into())
    }
}

/// `InvalidInput` unless `model` and `reasoning` pass [`check_model`] and
/// every namespace of `toolsets` is among `options`.
fn check_choice(
    options: &Options,
    model: Option<Uuid>,
    reasoning: Option<ReasoningLevel>,
    toolsets: &[String],
) -> Result<(), Error> {
    check_model(options, model, reasoning)?;
    let toolsets_ok = toolsets.iter().all(|namespace| {
        options
            .toolsets
            .iter()
            .any(|choice| &choice.namespace == namespace)
    });
    if toolsets_ok {
        Ok(())
    } else {
        Err(base::Error::InvalidInput.into())
    }
}

/// A model a session may run on.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ModelChoice {
    pub id: Uuid,
    pub display_name: String,
    /// The thinking levels it takes, least first; empty: only its own.
    pub levels: Vec<ReasoningLevel>,
    /// The level it uses when none is set, if known; one of `levels`.
    pub default_level: Option<ReasoningLevel>,
}

impl From<EnabledModel> for ModelChoice {
    /// The levels Veritas knows of the model's.
    fn from(model: EnabledModel) -> Self {
        Self {
            id: model.id,
            display_name: model.display_name,
            levels: model
                .reasoning
                .levels
                .into_iter()
                .filter_map(ReasoningLevel::named)
                .collect(),
            default_level: model.reasoning.default.and_then(ReasoningLevel::named),
        }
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

/// What a member's new sessions start with: the model and thinking level
/// they last chose or used.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Preferences {
    /// `None`: the default model.
    pub model: Option<Uuid>,
    /// `None`: the model's own.
    pub reasoning: Option<ReasoningLevel>,
}

/// What a member may choose for a session.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Options {
    /// By display name.
    pub models: Vec<ModelChoice>,
    pub default_model: Option<Uuid>,
    /// The toolsets the member may use something of.
    pub toolsets: Vec<ToolsetChoice>,
    /// Whether a web search backend is configured.
    pub search: bool,
    pub preferences: Preferences,
}

/// What the guard's member may choose for a session.
pub struct GetOptions {
    pub guard: UseGuard,
}

impl Processor<GetOptions> for SessionService {
    type Output = Options;
    type Error = Error;

    #[tracing::instrument(name = "Service:GetOptions", skip_all, err, fields(identity = %input.guard.subject().caller.subject()))]
    async fn process(&self, input: GetOptions) -> Result<Options, Error> {
        self.options(input.guard).await
    }
}

/// Start a session of the guard's member, and keep its model and thinking
/// level as the member's preferences. `InvalidInput` for a model, a level
/// or a toolset not among its options.
pub struct CreateSession {
    pub guard: UseGuard,
    pub model: Option<Uuid>,
    pub reasoning: Option<ReasoningLevel>,
    pub toolsets: Vec<String>,
    pub internet: bool,
}

impl Processor<CreateSession> for SessionService {
    type Output = SessionEntity;
    type Error = Error;

    #[tracing::instrument(name = "Service:CreateSession", skip_all, err, fields(identity = %input.guard.subject().caller.subject()))]
    async fn process(&self, input: CreateSession) -> Result<SessionEntity, Error> {
        let member = member_of(&input.guard.subject().caller)?;
        let options = self.options(input.guard).await?;
        check_choice(&options, input.model, input.reasoning, &input.toolsets)?;
        let session = self
            .db
            .process(InsertSession {
                id: SessionId::generate(),
                member,
                model: input.model,
                reasoning: input.reasoning,
                toolsets: input.toolsets,
                internet: input.internet,
            })
            .await?;
        self.remember(
            member,
            Preferences {
                model: session.model_id,
                reasoning: session.reasoning,
            },
        )
        .await?;
        Ok(session)
    }
}

/// Set the guard's member's preferences. `InvalidInput` for a model or a
/// level not among their options.
pub struct UpdatePreferences {
    pub guard: UseGuard,
    pub preferences: Preferences,
}

impl Processor<UpdatePreferences> for SessionService {
    type Output = Preferences;
    type Error = Error;

    #[tracing::instrument(name = "Service:UpdatePreferences", skip_all, err, fields(identity = %input.guard.subject().caller.subject()))]
    async fn process(&self, input: UpdatePreferences) -> Result<Preferences, Error> {
        let member = member_of(&input.guard.subject().caller)?;
        let options = self.options(input.guard).await?;
        let Preferences { model, reasoning } = input.preferences;
        check_model(&options, model, reasoning)?;
        self.remember(member, input.preferences).await?;
        Ok(input.preferences)
    }
}

/// The guard's member's 200 most recently updated sessions.
pub struct ListSessions {
    pub guard: UseGuard,
}

impl Processor<ListSessions> for SessionService {
    type Output = Vec<SessionEntity>;
    type Error = Error;

    #[tracing::instrument(name = "Service:ListSessions", skip_all, err, fields(identity = %input.guard.subject().caller.subject()))]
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
        /// What Veritas told the agent with this message: ends of work
        /// that waited for it.
        notices: Vec<String>,
        /// Written by Veritas (an approval decision, the end of work), not
        /// the member.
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

/// The strings of a JSON array; nothing for anything else.
fn strings(value: Option<&Value>) -> Vec<String> {
    value
        .and_then(Value::as_array)
        .map(|items| {
            items
                .iter()
                .filter_map(Value::as_str)
                .map(str::to_owned)
                .collect()
        })
        .unwrap_or_default()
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
                    attachments: strings(display.get("attachments")),
                    notices: strings(display.get("notices")),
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
    /// Ends of work waiting for the member's next message, oldest first.
    pub notices: Vec<WorkNoticeEntity>,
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

    #[tracing::instrument(name = "Service:GetSession", skip_all, err, fields(identity = %input.guard.subject().caller.subject()))]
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
        let notices = self
            .db
            .process(ListWaitingNotices {
                session: session.id,
            })
            .await?;
        Ok(SessionDetail {
            session,
            messages: views(rows),
            pending,
            live_turn,
            notices,
        })
    }
}

/// Replace the title, model, thinking level, toolsets and internet access
/// of the guard's member's session; a changed model or level becomes the
/// member's preferences. `InvalidInput` for a title over 120 characters,
/// or a model, level or toolset not among its options.
pub struct UpdateSession {
    pub guard: UseGuard,
    pub id: SessionId,
    pub title: String,
    pub model: Option<Uuid>,
    pub reasoning: Option<ReasoningLevel>,
    pub toolsets: Vec<String>,
    pub internet: bool,
}

impl Processor<UpdateSession> for SessionService {
    type Output = SessionEntity;
    type Error = Error;

    #[tracing::instrument(name = "Service:UpdateSession", skip_all, err, fields(identity = %input.guard.subject().caller.subject()))]
    async fn process(&self, input: UpdateSession) -> Result<SessionEntity, Error> {
        let member = member_of(&input.guard.subject().caller)?;
        let title = input.title.trim().to_owned();
        if title.chars().count() > MAX_TITLE_CHARS {
            return Err(base::Error::InvalidInput.into());
        }
        let options = self.options(input.guard).await?;
        check_choice(&options, input.model, input.reasoning, &input.toolsets)?;
        let before = self
            .db
            .process(FindSession {
                id: input.id,
                member,
            })
            .await?
            .ok_or(base::Error::NotFound)?;
        let updated = self
            .db
            .process(UpdateSessionRow {
                id: input.id,
                member,
                title,
                model: input.model,
                reasoning: input.reasoning,
                toolsets: input.toolsets,
                internet: input.internet,
                at: now_utc(),
            })
            .await?
            .ok_or(base::Error::NotFound)?;
        if (before.model_id, before.reasoning) != (updated.model_id, updated.reasoning) {
            self.remember(
                member,
                Preferences {
                    model: updated.model_id,
                    reasoning: updated.reasoning,
                },
            )
            .await?;
        }
        Ok(updated)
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

    #[tracing::instrument(name = "Service:DeleteSession", skip_all, err, fields(identity = %input.guard.subject().caller.subject()))]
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
        // What the session's turns started stops, and what it stored goes.
        self.tasks
            .process(CancelLabelled {
                member,
                prefix: format!("home_agent:{}:", input.id.0),
            })
            .await?;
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

#[cfg(test)]
mod tests {
    use super::*;

    fn options(default_model: Option<Uuid>, models: Vec<(Uuid, Vec<ReasoningLevel>)>) -> Options {
        Options {
            models: models
                .into_iter()
                .map(|(id, levels)| ModelChoice {
                    id,
                    display_name: String::new(),
                    levels,
                    default_level: None,
                })
                .collect(),
            default_model,
            toolsets: vec![],
            search: false,
            preferences: Preferences::default(),
        }
    }

    #[test]
    fn a_level_must_be_one_the_sessions_model_takes() {
        use ReasoningLevel::{High, Low, Max};
        let (thinker, plain) = (Uuid::now_v7(), Uuid::now_v7());
        let options = options(
            Some(plain),
            vec![(thinker, vec![Low, High]), (plain, vec![])],
        );
        let ok = |model, level| check_model(&options, model, level).is_ok();
        assert!(ok(Some(thinker), Some(High)));
        assert!(!ok(Some(thinker), Some(Max)));
        assert!(ok(Some(thinker), None));
        // No model: the default one, which takes no level.
        assert!(!ok(None, Some(Low)));
        assert!(ok(None, None));
        assert!(!ok(Some(Uuid::now_v7()), None));
    }

    #[test]
    fn without_a_default_model_no_level_is_taken() {
        let options = options(None, vec![]);
        assert!(check_model(&options, None, Some(ReasoningLevel::Low)).is_err());
        assert!(check_model(&options, None, None).is_ok());
    }
}
