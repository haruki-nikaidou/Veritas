//! Module configuration: the default storage limit.

use base::ModuleConfig;
use base::services::config::ConfigEntry;
use serde::{Deserialize, Serialize};

/// Every setting of this module, seeded and edited by `manage-tool`.
pub const CONFIGS: &[ConfigEntry] = &[ConfigEntry::of::<QuotaConfig>()];

/// `@service_storage/quota`: the limit of a member without one of its own.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct QuotaConfig {
    /// Bytes over every scope together. `0`, the default: no service can
    /// keep files for a member without a limit of its own.
    pub default_limit_bytes: u64,
}

impl ModuleConfig for QuotaConfig {
    const CONFIG_PREFIX: &'static str = "@service_storage";
    const CONFIG_KEY: &'static str = "quota";
}
