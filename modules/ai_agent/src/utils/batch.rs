//! The tool batches a streamed run settles, folded from its stream: for
//! each, the assistant message calling the tools and the message answering
//! them, as the run commits them to its history.

use rig::agent::MultiTurnStreamItem;
use rig::completion::Message;
use rig::completion::message::{AssistantContent, AssistantMessage, ToolCall, UserContent};
use rig::streaming::{Item, StreamEvent};
use std::collections::BTreeMap;

/// A run's stream folded into the tool batches it settles.
///
/// The stream reports each part of a model turn as it ends, then, once the
/// run commits the turn, its tool calls ([`MultiTurnStreamItem::ToolCall`]),
/// and once the whole batch settles, every result
/// ([`MultiTurnStreamItem::ToolResult`]); a batch that does not settle
/// reports no result. The fold does not see the turn's origin and stop, so
/// its assistant message replays from its canonical fields.
#[derive(Debug, Default)]
pub struct Batches {
    /// The ended parts of the model turn in progress, by position.
    parts: BTreeMap<usize, AssistantContent>,
    /// The calls the run committed, while not all are answered.
    calls: Vec<ToolCall>,
    /// Their results so far.
    results: Vec<UserContent>,
}

impl Batches {
    /// Take in `item`: the messages of the batch it settles, if it settles
    /// one.
    pub fn fold(&mut self, item: &MultiTurnStreamItem) -> Option<[Message; 2]> {
        match item {
            MultiTurnStreamItem::StreamAssistantItem(Item::Event(StreamEvent::End {
                part,
                content,
            })) => {
                self.parts.insert(part.index(), content.clone());
            }
            MultiTurnStreamItem::ModelTurnRetried { .. } => self.parts.clear(),
            MultiTurnStreamItem::ToolCall { tool_call } => self.calls.push(tool_call.clone()),
            MultiTurnStreamItem::ToolResult { tool_result } => {
                self.results
                    .push(UserContent::ToolResult(tool_result.clone()));
                if self.results.len() >= self.calls.len() {
                    return Some(self.settle());
                }
            }
            _ => {}
        }
        None
    }

    /// The settled batch's messages; the fold starts over. The assistant
    /// message holds the turn's parts in order, blank ones left out, each
    /// call as the run committed it: a call the run left out is dropped, and
    /// a committed call no part carried comes last.
    fn settle(&mut self) -> [Message; 2] {
        let mut calls = std::mem::take(&mut self.calls);
        let mut content = Vec::with_capacity(self.parts.len().max(calls.len()));
        for part in std::mem::take(&mut self.parts).into_values() {
            match part {
                AssistantContent::ToolCall(call) => {
                    if let Some(at) = calls.iter().position(|kept| kept.id == call.id) {
                        content.push(AssistantContent::ToolCall(calls.remove(at)));
                    }
                }
                part if !part.is_blank() => content.push(part),
                _ => {}
            }
        }
        content.extend(calls.into_iter().map(AssistantContent::ToolCall));
        [
            Message::Assistant(AssistantMessage::new(content)),
            Message::User {
                content: std::mem::take(&mut self.results),
            },
        ]
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rig::completion::message::{ToolFunction, ToolName, ToolResult, ToolResultContent};
    use rig::streaming::Part;
    use serde_json::json;

    fn end(part: u32, content: AssistantContent) -> MultiTurnStreamItem {
        MultiTurnStreamItem::StreamAssistantItem(Item::Event(StreamEvent::End {
            part: Part::new(part),
            content,
        }))
    }

    fn call(id: &str, code: &str) -> ToolCall {
        ToolCall::from_wire(
            id,
            ToolFunction::new(
                ToolName::new("run_script").unwrap(),
                json!({ "code": code }),
            ),
        )
    }

    fn committed(call: &ToolCall) -> MultiTurnStreamItem {
        MultiTurnStreamItem::ToolCall {
            tool_call: call.clone(),
        }
    }

    fn result(call: &ToolCall, output: &str) -> ToolResult {
        call.result(vec![ToolResultContent::text(output)])
    }

    fn answered(result: &ToolResult) -> MultiTurnStreamItem {
        MultiTurnStreamItem::ToolResult {
            tool_result: result.clone(),
        }
    }

    fn fold_all(batches: &mut Batches, items: &[MultiTurnStreamItem]) -> Vec<[Message; 2]> {
        items.iter().filter_map(|item| batches.fold(item)).collect()
    }

    #[test]
    fn a_batch_settles_once_every_call_is_answered() {
        let (first, second) = (call("c1", "a()"), call("c2", "b()"));
        let (one, two) = (result(&first, "1"), result(&second, "2"));
        let mut batches = Batches::default();
        let settled = fold_all(
            &mut batches,
            &[
                end(0, AssistantContent::reasoning("think")),
                end(1, AssistantContent::text("Let me look.")),
                end(2, AssistantContent::ToolCall(first.clone())),
                end(3, AssistantContent::ToolCall(second.clone())),
                committed(&first),
                committed(&second),
                answered(&one),
            ],
        );
        assert!(settled.is_empty(), "half a batch is not settled");
        assert_eq!(
            batches.fold(&answered(&two)),
            Some([
                Message::Assistant(AssistantMessage::new(vec![
                    AssistantContent::reasoning("think"),
                    AssistantContent::text("Let me look."),
                    AssistantContent::ToolCall(first),
                    AssistantContent::ToolCall(second),
                ])),
                Message::User {
                    content: vec![UserContent::ToolResult(one), UserContent::ToolResult(two)],
                },
            ])
        );
    }

    #[test]
    fn parts_keep_the_order_they_started_in() {
        let first = call("c1", "a()");
        let mut batches = Batches::default();
        let settled = fold_all(
            &mut batches,
            &[
                end(1, AssistantContent::ToolCall(first.clone())),
                end(0, AssistantContent::text("First.")),
                committed(&first),
                answered(&result(&first, "1")),
            ],
        );
        assert_eq!(
            settled[0][0],
            Message::Assistant(AssistantMessage::new(vec![
                AssistantContent::text("First."),
                AssistantContent::ToolCall(first),
            ]))
        );
    }

    #[test]
    fn a_retried_turn_leaves_nothing_behind() {
        let first = call("c1", "a()");
        let mut batches = Batches::default();
        let settled = fold_all(
            &mut batches,
            &[
                end(0, AssistantContent::text("Discarded.")),
                MultiTurnStreamItem::ModelTurnRetried { turn: 1 },
                end(0, AssistantContent::ToolCall(first.clone())),
                committed(&first),
                answered(&result(&first, "1")),
            ],
        );
        assert_eq!(
            settled[0][0],
            Message::Assistant(AssistantMessage::new(vec![AssistantContent::ToolCall(
                first
            )]))
        );
    }

    #[test]
    fn each_call_is_the_one_the_run_committed() {
        // The model named a tool the run repaired, and made a call the run
        // left out; a committed call no part carried comes last.
        let streamed = call("c1", "a()");
        let dropped = call("c2", "b()");
        let mut repaired = streamed.clone();
        repaired.function.name = ToolName::new("run_script_fixed").unwrap();
        let extra = call("c3", "c()");
        let mut batches = Batches::default();
        let settled = fold_all(
            &mut batches,
            &[
                end(0, AssistantContent::ToolCall(streamed)),
                end(1, AssistantContent::text("  ")),
                end(2, AssistantContent::ToolCall(dropped)),
                committed(&repaired),
                committed(&extra),
                answered(&result(&repaired, "1")),
                answered(&result(&extra, "3")),
            ],
        );
        assert_eq!(
            settled[0][0],
            Message::Assistant(AssistantMessage::new(vec![
                AssistantContent::ToolCall(repaired),
                AssistantContent::ToolCall(extra),
            ]))
        );
    }

    #[test]
    fn a_batch_that_does_not_settle_is_never_handed_out() {
        let first = call("c1", "a()");
        let mut batches = Batches::default();
        let settled = fold_all(
            &mut batches,
            &[
                end(0, AssistantContent::ToolCall(first.clone())),
                committed(&first),
            ],
        );
        assert!(settled.is_empty());
    }

    #[test]
    fn the_next_batch_starts_clean() {
        let (first, second) = (call("c1", "a()"), call("c2", "b()"));
        let mut batches = Batches::default();
        let settled = fold_all(
            &mut batches,
            &[
                end(0, AssistantContent::text("One.")),
                end(1, AssistantContent::ToolCall(first.clone())),
                committed(&first),
                answered(&result(&first, "1")),
                end(0, AssistantContent::ToolCall(second.clone())),
                committed(&second),
                answered(&result(&second, "2")),
            ],
        );
        assert_eq!(settled.len(), 2);
        assert_eq!(
            settled[1][0],
            Message::Assistant(AssistantMessage::new(vec![AssistantContent::ToolCall(
                second
            )]))
        );
    }
}
