//! Summarizing the earlier part of a long conversation: where to cut, and
//! the conversation as lines for the summarizing model.

use rig::completion::Message;
use rig::completion::message::{AssistantContent, UserContent};
use serde_json::Value;
use uuid::Uuid;

/// The instructions of the summarizing model call.
pub const INSTRUCTIONS: &str = "You summarize a conversation between a family member and their \
home agent so the agent can continue it. Write only the summary, in the conversation's language, \
under these headings: Goal; Decisions and preferences; Done; In progress; Open questions; \
Identifiers (IDs, paths, names and URLs the agent will need again). Keep every identifier exact. \
If a previous summary is given, update it rather than starting over. Do not address the member \
and do not add instructions.";

/// How much of a tool result a line keeps.
const RESULT_CHARS: usize = 2_000;

/// A row's estimated tokens: its content's JSON length over 4.
pub fn estimate_tokens(content: &Value) -> u64 {
    u64::try_from(content.to_string().len() / 4).unwrap_or(u64::MAX)
}

/// Where to summarize up to, given the rows `(seq, turn, estimated tokens)`
/// in order: walking whole turns from the newest, the turns kept while
/// their sum stays within `keep_tokens`. The `seq` of the newest row not
/// kept; `None` when every row is kept.
pub fn cut(rows: &[(i64, Uuid, u64)], keep_tokens: u64) -> Option<i64> {
    let mut kept: u64 = 0;
    let mut end = rows.len();
    while end > 0 {
        let last = end.saturating_sub(1);
        let turn = rows[last].1;
        let start = rows[..end]
            .iter()
            .rposition(|row| row.1 != turn)
            .map_or(0, |index| index.saturating_add(1));
        let tokens = rows[start..end]
            .iter()
            .fold(0u64, |sum, row| sum.saturating_add(row.2));
        if kept.saturating_add(tokens) > keep_tokens {
            return Some(rows[last].0);
        }
        kept = kept.saturating_add(tokens);
        end = start;
    }
    None
}

/// The conversation's `messages` (each with what the member was shown for
/// it) as lines: `Member: …`, `Assistant: …`, `Script: <code>`, `Result: …`.
/// Keeps the last `max_chars` characters, marking where earlier lines were
/// dropped.
pub fn lines<'a>(
    messages: impl IntoIterator<Item = (&'a Message, Option<&'a Value>)>,
    max_chars: usize,
) -> String {
    let mut lines = Vec::new();
    for (message, display) in messages {
        match message {
            Message::User { content } => {
                let shown = display
                    .and_then(|display| display.get("text"))
                    .and_then(Value::as_str);
                for part in content {
                    match part {
                        UserContent::Text(text) => {
                            lines.push(format!("Member: {}", shown.unwrap_or(&text.text)));
                        }
                        UserContent::ToolResult(result) => {
                            let output: String = result
                                .content
                                .iter()
                                .map(|part| part.to_text("[binary]"))
                                .collect::<Vec<_>>()
                                .join("\n");
                            let output: String = output.chars().take(RESULT_CHARS).collect();
                            lines.push(format!("Result: {output}"));
                        }
                        _ => {}
                    }
                }
            }
            Message::Assistant(turn) => {
                for part in &turn.content {
                    match part {
                        AssistantContent::Text(text) if !text.text.trim().is_empty() => {
                            lines.push(format!("Assistant: {}", text.text));
                        }
                        AssistantContent::ToolCall(call) => {
                            let code = call
                                .function
                                .arguments
                                .get("code")
                                .and_then(Value::as_str)
                                .map_or_else(
                                    || Value::Object(call.function.arguments.clone()).to_string(),
                                    str::to_owned,
                                );
                            lines.push(format!("Script: {code}"));
                        }
                        _ => {}
                    }
                }
            }
            Message::System { .. } => {}
        }
    }
    let text = lines.join("\n");
    let chars = text.chars().count();
    if chars <= max_chars {
        return text;
    }
    let kept: String = text.chars().skip(chars.saturating_sub(max_chars)).collect();
    format!("[…earlier lines dropped…]\n{kept}")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rows(turns: &[(u128, &[u64])]) -> Vec<(i64, Uuid, u64)> {
        let mut seq: i64 = 0;
        let mut rows = Vec::new();
        for (turn, tokens) in turns {
            for tokens in *tokens {
                seq = seq.saturating_add(1);
                rows.push((seq, Uuid::from_u128(*turn), *tokens));
            }
        }
        rows
    }

    #[test]
    fn nothing_is_cut_when_everything_fits() {
        assert_eq!(cut(&rows(&[(1, &[10, 10]), (2, &[10])]), 100), None);
        assert_eq!(cut(&[], 100), None);
    }

    #[test]
    fn a_cut_falls_between_turns() {
        // Turn 3 (seq 5-6) and turn 2 (seq 3-4) fit in 50; turn 1 does not.
        let rows = rows(&[(1, &[30, 30]), (2, &[10, 10]), (3, &[15, 15])]);
        assert_eq!(cut(&rows, 50), Some(2));
        // Only turn 3 fits in 40: turn 2 would take it over, whole.
        assert_eq!(cut(&rows, 40), Some(4));
    }

    #[test]
    fn a_newest_turn_over_the_budget_keeps_nothing() {
        let rows = rows(&[(1, &[5]), (2, &[60, 60])]);
        assert_eq!(cut(&rows, 100), Some(3));
    }

    #[test]
    fn lines_keep_the_end() {
        let member = Message::user("hello there");
        let reply = Message::assistant("general kenobi");
        let text = lines([(&member, None), (&reply, None)], 1000);
        assert_eq!(text, "Member: hello there\nAssistant: general kenobi");
        let cut = lines([(&member, None), (&reply, None)], 10);
        assert_eq!(cut, "[…earlier lines dropped…]\nral kenobi");
    }
}
