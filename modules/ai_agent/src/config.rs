//! Module configuration: how agents behave, and the default budget.

use base::ModuleConfig;
use base::services::config::ConfigEntry;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

/// Every setting of this module, seeded and edited by `manage-tool`.
pub const CONFIGS: &[ConfigEntry] = &[
    ConfigEntry::of::<AgentConfig>(),
    ConfigEntry::of::<BudgetConfig>(),
];

/// `@ai_agent/agent`: what every AI application's agent is given.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct AgentConfig {
    /// The operator's instructions, before each application's own. At most
    /// 16 000 characters; empty adds nothing.
    pub system_prompt: String,
    /// The model a run uses unless its application names one; `None`: runs
    /// fail with [`Error::NoModel`](crate::error::Error::NoModel).
    pub default_model: Option<Uuid>,
    /// The model calls one run may make, 1 to 32.
    pub max_turns: u32,
    /// The output tokens one model call may produce, 256 to 32 768.
    pub max_output_tokens: u32,
    /// The model AI applications embed text with; `None`: nothing is
    /// embedded.
    pub embedding: Option<EmbeddingConfig>,
}

/// An embedding model of a configured provider.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct EmbeddingConfig {
    /// The provider's ID; its vendor must offer embeddings (OpenAI or
    /// Gemini).
    pub provider: Uuid,
    /// The vendor's model ID, 1 to 256 characters.
    pub model: String,
    /// The width asked of the model; `None`: its own.
    pub dimensions: Option<u32>,
    /// Micro-USD per million input tokens.
    pub input_price: u64,
}

impl Default for AgentConfig {
    fn default() -> Self {
        Self {
            system_prompt: String::new(),
            default_model: None,
            max_turns: 8,
            max_output_tokens: 4096,
            embedding: None,
        }
    }
}

impl ModuleConfig for AgentConfig {
    const CONFIG_PREFIX: &'static str = "@ai_agent";
    const CONFIG_KEY: &'static str = "agent";
}

/// `@ai_agent/budget`: the budget of a member without one of its own.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct BudgetConfig {
    /// Micro-USD per calendar month (UTC). `0`, the default: holding
    /// `ai_agent.use` alone spends nothing.
    pub default_monthly_micro_usd: u64,
}

impl ModuleConfig for BudgetConfig {
    const CONFIG_PREFIX: &'static str = "@ai_agent";
    const CONFIG_KEY: &'static str = "budget";
}
