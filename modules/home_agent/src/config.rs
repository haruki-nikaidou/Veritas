//! Module configuration: when a long conversation is summarized.

use base::ModuleConfig;
use base::services::config::ConfigEntry;
use serde::{Deserialize, Serialize};

/// Every setting of this module, seeded and edited by `manage-tool`.
pub const CONFIGS: &[ConfigEntry] = &[ConfigEntry::of::<HomeAgentConfig>()];

/// `@home_agent/agent`: how the home agent keeps a conversation within its
/// model's context.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct HomeAgentConfig {
    /// A session whose last model call read and wrote at least this many
    /// tokens is summarized before its next turn. 8 000 to 1 000 000.
    pub compact_at_tokens: u32,
    /// About how many tokens of the newest turns stay verbatim after a
    /// summary.
    pub keep_recent_tokens: u32,
}

impl Default for HomeAgentConfig {
    fn default() -> Self {
        Self {
            compact_at_tokens: 60_000,
            keep_recent_tokens: 8_000,
        }
    }
}

impl ModuleConfig for HomeAgentConfig {
    const CONFIG_PREFIX: &'static str = "@home_agent";
    const CONFIG_KEY: &'static str = "agent";
}
