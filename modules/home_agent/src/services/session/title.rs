//! A session's title written again by the model, from the whole
//! conversation.

use super::SessionService;
use crate::entities::db::message::ListHistory;
use crate::entities::db::session::{AddTokens, FindSession, SessionEntity, SessionId, SetTitle};
use crate::error::Error;
use crate::services::{UseGuard, member_of, now_utc};
use crate::utils::compaction::lines;
use crate::utils::title;
use ai_agent::services::run::Complete;
use kanau::processor::Processor;
use rig::completion::Message;
use serde::Deserialize;

/// How much of the conversation the titling model reads, in characters:
/// the newest lines, after the summary of the rest.
const CONVERSATION_CHARS: usize = 24_000;

/// Title the guard's member's session `id` anew from its summary and its
/// messages since, with the session's model on the member's budget.
/// `InvalidInput` for a session with nothing said yet.
pub struct RegenerateTitle {
    pub guard: UseGuard,
    pub id: SessionId,
}

impl Processor<RegenerateTitle> for SessionService {
    type Output = SessionEntity;
    type Error = Error;

    #[tracing::instrument(name = "Service:RegenerateTitle", skip_all, err, fields(identity = %input.guard.subject().caller.subject()))]
    async fn process(&self, input: RegenerateTitle) -> Result<SessionEntity, Error> {
        let member = member_of(&input.guard.subject().caller)?;
        let session = self
            .db
            .process(FindSession {
                id: input.id,
                member,
            })
            .await?
            .ok_or(base::Error::NotFound)?;
        let rows = self
            .db
            .process(ListHistory {
                session: session.id,
                after_seq: session.summary_through_seq,
            })
            .await?;
        let messages: Vec<(Message, Option<&serde_json::Value>)> = rows
            .iter()
            .filter_map(|row| {
                let message = Message::deserialize(row.content.as_ref()?).ok()?;
                Some((message, row.display.as_ref()))
            })
            .collect();
        if messages.is_empty() && session.summary.is_none() {
            return Err(base::Error::InvalidInput.into());
        }
        let conversation = lines(
            messages
                .iter()
                .map(|(message, display)| (message, *display)),
            CONVERSATION_CHARS,
        );
        let answer = self
            .agents
            .process(Complete {
                member,
                model: session.model_id,
                reasoning: None,
                instructions: title::INSTRUCTIONS.to_owned(),
                prompt: title::prompt(session.summary.as_deref(), &conversation),
            })
            .await?;
        self.db
            .process(AddTokens {
                id: session.id,
                tokens: i64::try_from(answer.tokens).unwrap_or(i64::MAX),
            })
            .await?;
        let title = title::from_answer(&answer.text)
            .ok_or_else(|| base::Error::Io(anyhow::anyhow!("the model answered no title")))?;
        Ok(self
            .db
            .process(SetTitle {
                id: session.id,
                member,
                title,
                at: now_utc(),
            })
            .await?
            .ok_or(base::Error::NotFound)?)
    }
}
