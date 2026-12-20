//! Whether a runner is connected: put by every claim, under the key
//! [`RUNNER_KEY`]. A runner asks every few seconds, so its absence for 30
//! seconds means none is there.

use kanau::{RkyvMessageDe, RkyvMessageSer};
use std::time::Duration;
use wakuwaku::entity::redis::collection::cache::Cache;

/// The runner last seen, for 30 seconds.
pub const RUNNER_SEEN: Cache<[u8], RunnerSeen> =
    Cache::new("ai_background_task_runner_seen", Duration::from_secs(30));

/// The one key of [`RUNNER_SEEN`].
pub const RUNNER_KEY: &[u8] = b"runner";

/// A runner that asked for a task.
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
pub struct RunnerSeen {
    pub version: String,
}
