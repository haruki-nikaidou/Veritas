//! Whether the stream agent is connected: put by its calls, under the key
//! [`AGENT_KEY`]. The agent asks for a submission every few seconds, or
//! reports on the one it packages, so its absence for 30 seconds means none
//! is there.

use kanau::{RkyvMessageDe, RkyvMessageSer};
use std::time::Duration;
use wakuwaku::entity::redis::collection::cache::Cache;

/// The agent last seen, for 30 seconds.
pub const AGENT_SEEN: Cache<[u8], AgentSeen> =
    Cache::new("stream_agent_seen", Duration::from_secs(30));

/// The one key of [`AGENT_SEEN`].
pub const AGENT_KEY: &[u8] = b"agent";

/// The agent called.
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
pub struct AgentSeen;
