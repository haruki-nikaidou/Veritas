//! A session's title, written by the model after its first reply.

use super::TurnService;
use crate::entities::db::session::{RetitleSession, SessionEntity};
use crate::utils::title;
use ai_agent::services::run::Complete;
use kanau::processor::Processor;
use membership::entities::db::member::MemberId;

impl TurnService {
    /// Title `session` from its first exchange, the member's `text` and the
    /// agent's `reply`, unless it was renamed since its first message
    /// named it. The title, once kept; failures are logged.
    pub(super) async fn title(
        &self,
        member: MemberId,
        session: &SessionEntity,
        text: &str,
        reply: &str,
    ) -> Option<String> {
        let answer = self
            .agents
            .process(Complete {
                member,
                model: session.model_id,
                reasoning: None,
                instructions: title::INSTRUCTIONS.to_owned(),
                prompt: title::prompt(None, &title::first_exchange(text, reply)),
            })
            .await;
        let answer = match answer {
            Ok(answer) => answer,
            Err(error) => {
                tracing::warn!(%error, "a session was not titled");
                return None;
            }
        };
        self.count(session.id, answer.tokens).await;
        let written = title::from_answer(&answer.text)?;
        let kept = self
            .db
            .process(RetitleSession {
                id: session.id,
                from: title::from_text(text),
                title: written.clone(),
            })
            .await;
        match kept {
            Ok(true) => Some(written),
            Ok(false) => None,
            Err(error) => {
                tracing::warn!(%error, "a session's title was not kept");
                None
            }
        }
    }
}
