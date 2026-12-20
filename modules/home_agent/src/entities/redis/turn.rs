//! A turn as it happens. The stream and the cancel signal are named by the
//! session ID's bytes followed by the turn ID's (32 bytes); the lock and
//! the live turn by the session ID's bytes.

use kanau::{RkyvMessageDe, RkyvMessageSer};
use std::time::Duration;
use uuid::Uuid;
use wakuwaku::entity::redis::collection::cache::Cache;
use wakuwaku::entity::redis::collection::lock::Lock;
use wakuwaku::entity::redis::dynamic::promise::Promise;
use wakuwaku::entity::redis::dynamic::stream_buffer::StreamBuffer;

/// Each turn's events, kept 10 minutes after the last.
pub const TURN_STREAM: StreamBuffer<[u8], TurnChunk> =
    StreamBuffer::new("home_agent_turn", Duration::from_secs(600));

/// One turn per session at a time. The driver extends it while it runs.
pub const TURN_LOCK: Lock<[u8]> = Lock::new("home_agent_turn_lock", Duration::from_secs(60));

/// The turn a session is running. The driver puts it again while it runs.
pub const LIVE_TURN: Cache<[u8], LiveTurn> =
    Cache::new("home_agent_live_turn", Duration::from_secs(60));

/// Completed to stop a turn.
pub const TURN_CANCEL: Promise<[u8], Cancelled> =
    Promise::new("home_agent_turn_cancel", Duration::from_secs(600));

/// The name of turn `turn` of session `session` in [`TURN_STREAM`] and
/// [`TURN_CANCEL`].
pub fn turn_key(session: Uuid, turn: Uuid) -> [u8; 32] {
    let mut key = [0; 32];
    let (first, second) = key.split_at_mut(16);
    first.copy_from_slice(session.as_bytes());
    second.copy_from_slice(turn.as_bytes());
    key
}

/// The turn a session is running.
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
pub struct LiveTurn {
    pub turn_id: Uuid,
}

/// The signal that stops a turn.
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
pub struct Cancelled;

/// Why a turn ended without a reply.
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
pub enum TurnFailure {
    /// The member's monthly budget is used up.
    BudgetExhausted,
    /// No usable model.
    NoModel,
    /// The AI provider failed.
    Provider,
    /// The agent took more model calls than allowed.
    MaxTurns,
    Internal,
}

impl TurnFailure {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::BudgetExhausted => "budget_exhausted",
            Self::NoModel => "no_model",
            Self::Provider => "provider",
            Self::MaxTurns => "max_turns",
            Self::Internal => "internal",
        }
    }

    /// The failure named `name`.
    pub fn parse(name: &str) -> Option<Self> {
        [
            Self::BudgetExhausted,
            Self::NoModel,
            Self::Provider,
            Self::MaxTurns,
            Self::Internal,
        ]
        .into_iter()
        .find(|failure| failure.as_str() == name)
    }
}

/// One event of a turn. A turn's stream starts with
/// [`Started`](Self::Started) and ends with exactly one of
/// [`Completed`](Self::Completed), [`Failed`](Self::Failed) and
/// [`Cancelled`](Self::Cancelled), unless the process running it stopped;
/// after a session's first reply, [`Titled`](Self::Titled) follows.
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
pub enum TurnChunk {
    Started,
    /// The earlier part of the session was summarized.
    Compacted,
    /// More of the reply.
    Text(String),
    /// More of the model's reasoning.
    Reasoning(String),
    /// The agent called a tool.
    ToolCall {
        call_id: String,
        name: String,
        arguments_json: String,
    },
    /// The tool call `call_id` answered; `output` is cut to 16 KiB.
    ToolResult {
        call_id: String,
        output: String,
        is_error: bool,
    },
    /// The text since the last tool result was discarded; the model tries
    /// the turn again.
    TurnRetried,
    /// The agent asked the member to allow a destructive operation.
    ApprovalRequested {
        approval_id: Uuid,
        toolset: String,
        op: String,
        args_json: String,
    },
    Completed,
    Failed(TurnFailure),
    Cancelled,
    /// The model titled the session after its first reply.
    Titled(String),
}
