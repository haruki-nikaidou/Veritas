//! Whether the stream agent is connected: put by every claim, under the key
//! [`AGENT_KEY`]. The agent asks every few seconds, so its absence for 30
//! seconds means none is there.

use kanau::{RkyvMessageDe, RkyvMessageSer};
use std::time::Duration;
use wakuwaku::entity::redis::collection::cache::Cache;

/// The agent last seen, for 30 seconds.
pub const AGENT_SEEN: Cache<[u8], AgentSeen> =
    Cache::new("stream_agent_seen", Duration::from_secs(30));

/// The one key of [`AGENT_SEEN`].
pub const AGENT_KEY: &[u8] = b"agent";

/// An agent that asked for a submission.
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
pub struct AgentSeen {
    pub version: String,
}
