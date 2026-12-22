//! A turn's messages as they are kept, and the model's history read back
//! from them.

use crate::entities::db::message::{MessageEntity, MessageKind, NewMessage};
use rig::completion::Message;
use rig::completion::message::{
    AssistantContent, AssistantMessage, StopReason, ToolResult, ToolResultContent, UserContent,
};
use serde_json::Value;
use uuid::Uuid;

/// What the model is told in place of a reply that never came.
pub(super) const NO_REPLY: &str = "[No reply was produced for the previous message.]";

/// Whether `message` is a reply stopped before it said anything: the model
/// reads nothing of it, so it is no reply.
fn says_nothing(message: &Message) -> bool {
    matches!(
        message,
        Message::Assistant(turn)
            if matches!(turn.stop, Some(StopReason::Aborted(_))) && turn.text().trim().is_empty()
    )
}

/// The model's history from `rows`: each user, assistant and tool row's
/// content, with a placeholder reply after a member message that got none.
/// The ID of a row whose content no longer parses.
pub(super) fn history_of(rows: &[MessageEntity]) -> Result<Vec<Message>, Uuid> {
    let mut history = Vec::with_capacity(rows.len());
    let mut last_user = false;
    for row in rows {
        if row.kind == MessageKind::Notice {
            continue;
        }
        let content = row.content.clone().ok_or(row.id)?;
        let message: Message = serde_json::from_value(content).map_err(|_| row.id)?;
        if says_nothing(&message) {
            continue;
        }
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

/// What a kept message has in place of a picture the model was shown.
const PICTURE_GONE: &str = "[You no longer see this picture. show() it again if you need it.]";

/// `content` without its pictures, a note in place of each. The script's
/// answer beside them names their files.
///
/// The model saw them in the reply that showed them. Kept, each would be
/// sent again in every later turn, and its base64 would fill the messages
/// that summarizing keeps word for word.
fn without_pictures(content: &[UserContent]) -> Vec<UserContent> {
    content
        .iter()
        .map(|part| match part {
            UserContent::ToolResult(result) => UserContent::ToolResult(ToolResult {
                call: result.call.clone(),
                name: result.name.clone(),
                content: result
                    .content
                    .iter()
                    .map(|part| match part {
                        ToolResultContent::Image(_) => ToolResultContent::text(PICTURE_GONE),
                        part => part.clone(),
                    })
                    .collect(),
                is_error: result.is_error,
            }),
            part => part.clone(),
        })
        .collect()
}

/// The row a message of a run is kept as, [without the
/// pictures](without_pictures) its scripts showed; system messages are not
/// kept.
pub(super) fn row_of(message: &Message) -> Option<NewMessage> {
    let (kind, content) = match message {
        Message::Assistant(_) => (MessageKind::Assistant, serde_json::to_value(message)),
        Message::User { content } if message.images().next().is_some() => {
            let content = without_pictures(content);
            (
                MessageKind::Tool,
                serde_json::to_value(Message::User { content }),
            )
        }
        Message::User { .. } => (MessageKind::Tool, serde_json::to_value(message)),
        Message::System { .. } => return None,
    };
    Some(NewMessage {
        id: Uuid::now_v7(),
        kind,
        content: content.ok(),
        display: None,
    })
}

/// The notice row telling the member `display`.
pub(super) fn notice_row(display: Value) -> NewMessage {
    NewMessage {
        id: Uuid::now_v7(),
        kind: MessageKind::Notice,
        content: None,
        display: Some(display),
    }
}

/// The rows a turn that stopped for `reason` ends with: `segment` cut off,
/// then the notice telling the member `notice`.
pub(super) fn stopped_rows(segment: Segment, reason: &str, notice: Value) -> Vec<NewMessage> {
    segment
        .cut(reason)
        .as_ref()
        .and_then(row_of)
        .into_iter()
        .chain([notice_row(notice)])
        .collect()
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Kind {
    Text,
    Reasoning,
}

/// What a run streamed since it last committed a tool batch: its text and
/// reasoning, in the order they came.
#[derive(Debug, Default)]
pub(super) struct Segment {
    parts: Vec<(Kind, String)>,
}

impl Segment {
    pub(super) fn text(&mut self, delta: &str) {
        self.push(Kind::Text, delta);
    }

    pub(super) fn reasoning(&mut self, delta: &str) {
        self.push(Kind::Reasoning, delta);
    }

    /// Extend the last part when it is of `kind`, else start one.
    fn push(&mut self, kind: Kind, delta: &str) {
        match self.parts.last_mut() {
            Some((last, text)) if *last == kind => text.push_str(delta),
            _ => self.parts.push((kind, delta.to_owned())),
        }
    }

    pub(super) fn clear(&mut self) {
        self.parts.clear();
    }

    /// The segment cut off for `reason`: an assistant message without tool
    /// calls that the model reads back as its text alone (rig's aborted
    /// turn). `None` when it holds nothing but blanks.
    pub(super) fn cut(self, reason: &str) -> Option<Message> {
        let content: Vec<AssistantContent> = self
            .parts
            .into_iter()
            .map(|(kind, text)| match kind {
                Kind::Text => AssistantContent::text(text),
                Kind::Reasoning => AssistantContent::reasoning(text),
            })
            .filter(|part| !part.is_blank())
            .collect();
        (!content.is_empty())
            .then(|| Message::Assistant(AssistantMessage::aborted(None, content, reason)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::entities::db::session::SessionId;
    use rig::completion::message::{DocumentSourceKind, Image, ToolCall, ToolFunction, ToolName};
    use serde_json::json;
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
    fn a_cut_reply_is_read_back_as_far_as_it_went() {
        let mut segment = Segment::default();
        segment.reasoning("Let me");
        segment.reasoning(" think.");
        segment.text("Half an");
        segment.text(" answer");
        let cut = segment.cut("stopped").unwrap();
        assert_eq!(
            cut,
            Message::Assistant(AssistantMessage::aborted(
                None,
                vec![
                    AssistantContent::reasoning("Let me think."),
                    AssistantContent::text("Half an answer"),
                ],
                "stopped",
            ))
        );
        let rows = [
            row(1, MessageKind::User, Some(Message::user("one"))),
            row(2, MessageKind::Assistant, Some(cut.clone())),
            row(3, MessageKind::Notice, None),
        ];
        assert_eq!(history_of(&rows).unwrap(), [Message::user("one"), cut]);
    }

    #[test]
    fn a_reply_cut_before_any_text_is_no_reply() {
        let mut segment = Segment::default();
        segment.text("  ");
        assert_eq!(segment.cut("stopped"), None);

        let mut segment = Segment::default();
        segment.reasoning("Thinking");
        let thought = segment.cut("stopped").unwrap();
        let rows = [
            row(1, MessageKind::User, Some(Message::user("one"))),
            row(2, MessageKind::Assistant, Some(thought)),
            row(3, MessageKind::Notice, None),
        ];
        assert_eq!(
            history_of(&rows).unwrap(),
            [Message::user("one"), Message::assistant(NO_REPLY)]
        );
    }

    #[test]
    fn a_shown_picture_is_kept_as_a_note() {
        let answer = json!({ "pictures": [{ "name": "a", "path": "/session/a.jpg" }] });
        let call = ToolCall::from_wire(
            "call-1",
            ToolFunction::new(ToolName::new("run_script").unwrap(), json!({})),
        );
        let result = |shown: ToolResultContent| Message::User {
            content: vec![UserContent::ToolResult(
                call.result(vec![ToolResultContent::json(answer.clone()), shown]),
            )],
        };
        let kept = row_of(&result(ToolResultContent::Image(Image {
            data: DocumentSourceKind::base64("/9j/".repeat(1000)),
            ..Image::default()
        })))
        .unwrap();
        assert_eq!(kept.kind, MessageKind::Tool);
        let kept: Message = serde_json::from_value(kept.content.unwrap()).unwrap();
        assert_eq!(kept, result(ToolResultContent::text(PICTURE_GONE)));
    }
}
