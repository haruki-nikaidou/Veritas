//! The names and descriptions of each member's skills, cached so a turn
//! does not read every `SKILL.md`. Named by the member ID's bytes; a write
//! under `/skills` removes it.

use kanau::{RkyvMessageDe, RkyvMessageSer};
use std::time::Duration;
use wakuwaku::entity::redis::collection::cache::Cache;

/// Each member's skill index, for an hour.
pub const SKILL_INDEX: Cache<[u8], SkillIndex> =
    Cache::new("home_agent_skill_index", Duration::from_secs(3600));

/// A member's skills, by name.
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
pub struct SkillIndex {
    pub skills: Vec<IndexedSkill>,
}

/// One skill of a [`SkillIndex`].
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
pub struct IndexedSkill {
    pub name: String,
    pub description: String,
    /// `false`: the agent is not shown it.
    pub enabled: bool,
}
