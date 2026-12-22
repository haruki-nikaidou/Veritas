//! `app.home_agent.api.SessionService`.

use super::{session_id, use_guard};
use crate::entities::db::approval::ApprovalEntity;
use crate::entities::db::session::{ReasoningLevel, SessionEntity};
use crate::entities::redis::turn::TurnFailure;
use crate::services::session::{
    CreateSession, DeleteSession, GetActivity, GetOptions, GetSession, ListSessions, MessageView,
    Notice, Part, Preferences, RegenerateTitle, SessionService, UpdatePreferences, UpdateSession,
};
use app_protobuf::home_agent::api as pb;
use app_protobuf::home_agent::api::session_service_server::SessionService as SessionApi;
use base::rpc::convert::{timestamp, uuid};
use kanau::processor::Processor;
use membership::services::resolver::PermissionResolver;
use tonic::{Request, Response, Status};
use uuid::Uuid;

/// The sessions over gRPC.
#[derive(Clone)]
pub struct SessionRpc {
    sessions: SessionService,
    resolver: PermissionResolver,
}

impl SessionRpc {
    pub const fn new(sessions: SessionService, resolver: PermissionResolver) -> Self {
        Self { sessions, resolver }
    }
}

/// An optional model ID from the wire; empty is none.
fn model_id(text: Option<&str>) -> Result<Option<Uuid>, Status> {
    match text {
        Some(text) if !text.is_empty() => Ok(Some(uuid(text)?)),
        _ => Ok(None),
    }
}

/// An optional thinking level from the wire; empty is none.
fn reasoning(text: Option<&str>) -> Result<Option<ReasoningLevel>, Status> {
    match text {
        Some(text) if !text.is_empty() => ReasoningLevel::named(text)
            .map(Some)
            .ok_or_else(|| Status::invalid_argument("unknown thinking level")),
        _ => Ok(None),
    }
}

fn preferences(preferences: Preferences) -> pb::Preferences {
    pb::Preferences {
        model_id: preferences.model.map(|id| id.to_string()),
        reasoning: preferences.reasoning.map(|level| level.as_str().to_owned()),
    }
}

pub(super) fn session(row: SessionEntity) -> pb::Session {
    pb::Session {
        id: row.id.0.to_string(),
        title: row.title,
        model_id: row.model_id.map(|id| id.to_string()),
        toolsets: row.toolsets,
        internet: row.internet,
        context_tokens: row.context_tokens,
        created_at: Some(timestamp(row.created_at)),
        updated_at: Some(timestamp(row.updated_at)),
        summary_through_seq: row.summary_through_seq,
        reasoning: row.reasoning.map(|level| level.as_str().to_owned()),
    }
}

pub(super) const fn failure(reason: TurnFailure) -> pb::TurnFailure {
    match reason {
        TurnFailure::BudgetExhausted => pb::TurnFailure::BudgetExhausted,
        TurnFailure::NoModel => pb::TurnFailure::NoModel,
        TurnFailure::Provider => pb::TurnFailure::Provider,
        TurnFailure::MaxTurns => pb::TurnFailure::MaxTurns,
        TurnFailure::Internal => pb::TurnFailure::Internal,
    }
}

pub(super) fn approval(row: ApprovalEntity) -> pb::Approval {
    pb::Approval {
        id: row.id.to_string(),
        toolset: row.toolset,
        op: row.op,
        args_json: row.args.to_string(),
        created_at: Some(timestamp(row.created_at)),
    }
}

/// An approval announced as a turn asks for it; its time is not sent.
pub(super) fn approval_event(
    id: Uuid,
    toolset: String,
    op: String,
    args_json: String,
) -> pb::Approval {
    pb::Approval {
        id: id.to_string(),
        toolset,
        op,
        args_json,
        created_at: None,
    }
}

fn message(view: MessageView) -> pb::Message {
    use pb::message::Body;
    let (id, seq, body) = match view {
        MessageView::User {
            id,
            seq,
            text,
            attachments,
            notices,
            internal,
        } => (
            id,
            seq,
            Body::User(pb::UserMessage {
                text,
                attachments,
                internal,
                notices,
            }),
        ),
        MessageView::Assistant {
            id,
            seq,
            parts,
            stopped,
        } => (
            id,
            seq,
            Body::Assistant(pb::AssistantMessage {
                parts: parts.into_iter().map(part).collect(),
                stopped,
            }),
        ),
        MessageView::Notice {
            id,
            seq,
            notice,
            attempted,
        } => {
            let notice = match notice {
                Notice::Failed(reason) => pb::notice::Notice::Failed(failure(reason).into()),
                Notice::Cancelled => pb::notice::Notice::Cancelled(pb::Cancelled {}),
                Notice::Interrupted => pb::notice::Notice::Interrupted(pb::Interrupted {}),
            };
            (
                id,
                seq,
                Body::Notice(pb::Notice {
                    notice: Some(notice),
                    attempted,
                }),
            )
        }
    };
    pb::Message {
        id: id.to_string(),
        seq,
        body: Some(body),
    }
}

fn part(part: Part) -> pb::Part {
    let part = match part {
        Part::Text(text) => pb::part::Part::Text(text),
        Part::Reasoning(text) => pb::part::Part::Reasoning(text),
        Part::ToolCall {
            call_id,
            name,
            arguments_json,
            result,
        } => pb::part::Part::ToolCall(pb::ToolCall {
            call_id,
            name,
            arguments_json,
            result: result.map(|result| pb::ToolOutput {
                output: result.output,
                is_error: result.is_error,
            }),
        }),
    };
    pb::Part { part: Some(part) }
}

#[tonic::async_trait]
impl SessionApi for SessionRpc {
    #[tracing::instrument(name = "grpc:SessionService.GetOptions", skip_all, err, fields(identity = tracing::field::Empty))]
    async fn get_options(
        &self,
        request: Request<pb::GetOptionsRequest>,
    ) -> Result<Response<pb::Options>, Status> {
        let guard = use_guard(&self.resolver, &request).await?;
        let options = self.sessions.process(GetOptions { guard }).await?;
        Ok(Response::new(pb::Options {
            models: options
                .models
                .into_iter()
                .map(|choice| pb::Model {
                    id: choice.id.to_string(),
                    display_name: choice.display_name,
                    reasoning_levels: choice
                        .levels
                        .into_iter()
                        .map(|level| level.as_str().to_owned())
                        .collect(),
                    default_reasoning: choice.default_level.map(|level| level.as_str().to_owned()),
                })
                .collect(),
            default_model_id: options.default_model.map(|id| id.to_string()),
            toolsets: options
                .toolsets
                .into_iter()
                .map(|choice| pb::ToolsetChoice {
                    namespace: choice.namespace,
                    description: choice.description,
                    default_on: choice.default_on,
                })
                .collect(),
            search: options.search,
            preferences: Some(preferences(options.preferences)),
        }))
    }

    #[tracing::instrument(name = "grpc:SessionService.UpdatePreferences", skip_all, err, fields(identity = tracing::field::Empty))]
    async fn update_preferences(
        &self,
        request: Request<pb::Preferences>,
    ) -> Result<Response<pb::Preferences>, Status> {
        let guard = use_guard(&self.resolver, &request).await?;
        let body = request.into_inner();
        let updated = self
            .sessions
            .process(UpdatePreferences {
                guard,
                preferences: Preferences {
                    model: model_id(body.model_id.as_deref())?,
                    reasoning: reasoning(body.reasoning.as_deref())?,
                },
            })
            .await?;
        Ok(Response::new(preferences(updated)))
    }

    #[tracing::instrument(name = "grpc:SessionService.ListSessions", skip_all, err, fields(identity = tracing::field::Empty))]
    async fn list_sessions(
        &self,
        request: Request<pb::ListSessionsRequest>,
    ) -> Result<Response<pb::ListSessionsResponse>, Status> {
        let guard = use_guard(&self.resolver, &request).await?;
        let sessions = self.sessions.process(ListSessions { guard }).await?;
        Ok(Response::new(pb::ListSessionsResponse {
            sessions: sessions.into_iter().map(session).collect(),
        }))
    }

    #[tracing::instrument(name = "grpc:SessionService.CreateSession", skip_all, err, fields(identity = tracing::field::Empty))]
    async fn create_session(
        &self,
        request: Request<pb::CreateSessionRequest>,
    ) -> Result<Response<pb::Session>, Status> {
        let guard = use_guard(&self.resolver, &request).await?;
        let body = request.into_inner();
        let created = self
            .sessions
            .process(CreateSession {
                guard,
                model: model_id(body.model_id.as_deref())?,
                reasoning: reasoning(body.reasoning.as_deref())?,
                toolsets: body.toolsets,
                internet: body.internet,
            })
            .await?;
        Ok(Response::new(session(created)))
    }

    #[tracing::instrument(name = "grpc:SessionService.GetSession", skip_all, err, fields(identity = tracing::field::Empty))]
    async fn get_session(
        &self,
        request: Request<pb::GetSessionRequest>,
    ) -> Result<Response<pb::SessionDetail>, Status> {
        let guard = use_guard(&self.resolver, &request).await?;
        let body = request.into_inner();
        let detail = self
            .sessions
            .process(GetSession {
                guard,
                id: session_id(&body.id)?,
                before_seq: body.before_seq,
            })
            .await?;
        Ok(Response::new(pb::SessionDetail {
            session: Some(session(detail.session)),
            messages: detail.messages.into_iter().map(message).collect(),
            pending_approvals: detail.pending.into_iter().map(approval).collect(),
            live_turn_id: detail.live_turn.map(|id| id.to_string()),
            waiting_notices: detail
                .notices
                .into_iter()
                .map(|notice| pb::WaitingNotice {
                    id: notice.id.to_string(),
                    text: notice.text,
                })
                .collect(),
        }))
    }

    #[tracing::instrument(name = "grpc:SessionService.UpdateSession", skip_all, err, fields(identity = tracing::field::Empty))]
    async fn update_session(
        &self,
        request: Request<pb::UpdateSessionRequest>,
    ) -> Result<Response<pb::Session>, Status> {
        let guard = use_guard(&self.resolver, &request).await?;
        let body = request.into_inner();
        let updated = self
            .sessions
            .process(UpdateSession {
                guard,
                id: session_id(&body.id)?,
                title: body.title,
                model: model_id(body.model_id.as_deref())?,
                reasoning: reasoning(body.reasoning.as_deref())?,
                toolsets: body.toolsets,
                internet: body.internet,
            })
            .await?;
        Ok(Response::new(session(updated)))
    }

    #[tracing::instrument(name = "grpc:SessionService.RegenerateTitle", skip_all, err, fields(identity = tracing::field::Empty))]
    async fn regenerate_title(
        &self,
        request: Request<pb::RegenerateTitleRequest>,
    ) -> Result<Response<pb::Session>, Status> {
        let guard = use_guard(&self.resolver, &request).await?;
        let id = session_id(&request.get_ref().id)?;
        let titled = self.sessions.process(RegenerateTitle { guard, id }).await?;
        Ok(Response::new(session(titled)))
    }

    #[tracing::instrument(name = "grpc:SessionService.DeleteSession", skip_all, err, fields(identity = tracing::field::Empty))]
    async fn delete_session(
        &self,
        request: Request<pb::DeleteSessionRequest>,
    ) -> Result<Response<pb::DeleteSessionResponse>, Status> {
        let guard = use_guard(&self.resolver, &request).await?;
        let id = session_id(&request.get_ref().id)?;
        self.sessions.process(DeleteSession { guard, id }).await?;
        Ok(Response::new(pb::DeleteSessionResponse {}))
    }

    #[tracing::instrument(name = "grpc:SessionService.GetSessionActivity", skip_all, err, fields(identity = tracing::field::Empty))]
    async fn get_session_activity(
        &self,
        request: Request<pb::GetSessionActivityRequest>,
    ) -> Result<Response<pb::SessionActivity>, Status> {
        let guard = use_guard(&self.resolver, &request).await?;
        let id = session_id(&request.get_ref().id)?;
        let activity = self.sessions.process(GetActivity { guard, id }).await?;
        Ok(Response::new(pb::SessionActivity {
            live_turn_id: activity.live_turn.map(|id| id.to_string()),
            last_seq: activity.last_seq,
            waiting_notices: i32::try_from(activity.waiting_notices).unwrap_or(i32::MAX),
        }))
    }
}
