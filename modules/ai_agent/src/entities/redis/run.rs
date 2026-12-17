//! A run's output as it happens, and who may follow it. Both are keyed by
//! the run ID's bytes.

use kanau::{RkyvMessageDe, RkyvMessageSer};
use std::time::Duration;
use uuid::Uuid;
use wakuwaku::entity::redis::collection::cache::Cache;
use wakuwaku::entity::redis::dynamic::stream_buffer::StreamBuffer;

/// Why a run ended without an answer.
#[derive(
    Debug,
    Clone,
    Copy,
    PartialEq,
    Eq,
    rkyv::Archive,
    rkyv::Serialize,
    rkyv::Deserialize,
    RkyvMessageSer,
    RkyvMessageDe,
)]
pub enum FailureReason {
    /// The member's monthly budget is used up.
    BudgetExhausted,
    /// The AI provider failed.
    Provider,
    /// The agent took more model calls than `max_turns`.
    MaxTurns,
    Internal,
}

/// One piece of a run's output. A run's buffer ends with exactly one
/// [`Completed`](Self::Completed) or [`Failed`](Self::Failed), unless the
/// process running it stopped.
#[derive(
    Debug,
    Clone,
    PartialEq,
    Eq,
    rkyv::Archive,
    rkyv::Serialize,
    rkyv::Deserialize,
    RkyvMessageSer,
    RkyvMessageDe,
)]
pub enum RunChunk {
    /// More of the answer.
    Text(String),
    /// More of the model's reasoning.
    Reasoning(String),
    /// The agent called a tool.
    ToolCall {
        call_id: String,
        name: String,
        arguments_json: String,
    },
    /// The tool call `call_id` answered.
    ToolResult {
        call_id: String,
    },
    /// The text since the last tool result was discarded; the model tries
    /// the turn again.
    TurnRetried,
    /// The run's answer, whole.
    Completed {
        output: String,
    },
    Failed(FailureReason),
}

/// Who a run belongs to.
#[derive(
    Debug,
    Clone,
    Copy,
    PartialEq,
    Eq,
    rkyv::Archive,
    rkyv::Serialize,
    rkyv::Deserialize,
    RkyvMessageSer,
    RkyvMessageDe,
)]
pub struct RunOwner {
    pub member_id: Uuid,
}

/// Each run's output, kept 10 minutes after its last chunk.
pub const RUN_STREAM: StreamBuffer<[u8], RunChunk> =
    StreamBuffer::new("ai_agent_run", Duration::from_secs(600));

/// Each run's member, for an hour from its start.
pub const RUN_OWNER: Cache<[u8], RunOwner> =
    Cache::new("ai_agent_run_owner", Duration::from_secs(3600));
