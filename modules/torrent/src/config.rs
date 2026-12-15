//! Module configuration: the known sources.

use base::ModuleConfig;
use base::services::config::ConfigEntry;
use serde::{Deserialize, Serialize};

/// Every setting of this module, seeded and edited by `manage-tool`.
pub const CONFIGS: &[ConfigEntry] = &[ConfigEntry::of::<SourcesConfig>()];

/// `@torrent/sources`: the hosts a member holding only `torrents.add` may
/// add `.torrent` URLs from.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct SourcesConfig {
    /// Lowercase host names such as `nyaa.si`. A host also covers its
    /// subdomains.
    pub hosts: Vec<String>,
}

impl ModuleConfig for SourcesConfig {
    const CONFIG_PREFIX: &'static str = "@torrent";
    const CONFIG_KEY: &'static str = "sources";
}
