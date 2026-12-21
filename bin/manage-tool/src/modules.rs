//! The modules this tool manages. Each module lists its own settings
//! (`config::CONFIGS`), topics (`events::TOPICS`) and permissions
//! (`permissions::PERMISSIONS`); adding a module is one line in each list
//! below.

use base::events::TopicSpec;
use base::services::config::ConfigEntry;
use rebac::PermissionSpec;

const CONFIGS: &[&[ConfigEntry]] = &[
    ai_agent::config::CONFIGS,
    auth::config::CONFIGS,
    base::config::CONFIGS,
    connection::config::CONFIGS,
    home_agent::config::CONFIGS,
    mailer::config::CONFIGS,
    membership::config::CONFIGS,
    notification::config::CONFIGS,
    mcp::config::CONFIGS,
    service_storage::config::CONFIGS,
    torrent::config::CONFIGS,
];

const TOPICS: &[&[TopicSpec]] = &[
    ai_agent::events::TOPICS,
    auth::events::TOPICS,
    base::events::TOPICS,
    connection::events::TOPICS,
    home_agent::events::TOPICS,
    mailer::events::TOPICS,
    membership::events::TOPICS,
    notification::events::TOPICS,
    service_storage::events::TOPICS,
];

const PERMISSIONS: &[&[PermissionSpec]] = &[
    ai_agent::permissions::PERMISSIONS,
    ai_background_task::permissions::PERMISSIONS,
    auth::permissions::PERMISSIONS,
    bookkeeping::permissions::PERMISSIONS,
    connection::permissions::PERMISSIONS,
    membership::permissions::PERMISSIONS,
    notification::permissions::PERMISSIONS,
    service_storage::permissions::PERMISSIONS,
    stream::permissions::PERMISSIONS,
    torrent::permissions::PERMISSIONS,
];

/// Every setting of every module.
pub fn configs() -> impl Iterator<Item = &'static ConfigEntry> {
    CONFIGS.iter().copied().flatten()
}

/// Every topic of every module.
pub fn topics() -> impl Iterator<Item = &'static TopicSpec> {
    TOPICS.iter().copied().flatten()
}

/// Every permission every module checks.
pub fn permissions() -> impl Iterator<Item = &'static PermissionSpec> {
    PERMISSIONS.iter().copied().flatten()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    /// A key listed twice would make `config get` and `config set` pick one
    /// of two types at random.
    #[test]
    fn config_keys_are_unique() {
        let mut seen = HashSet::new();
        for key in configs().map(ConfigEntry::full_key) {
            assert!(seen.insert(key.clone()), "config key {key} is listed twice");
        }
    }

    /// A topic listed twice would be provisioned with whichever partition
    /// count comes first.
    #[test]
    fn topic_names_are_unique() {
        let mut seen = HashSet::new();
        for topic in topics() {
            assert!(
                seen.insert(topic.name),
                "topic {} is listed twice",
                topic.name
            );
        }
    }

    /// A permission listed twice would be synced with whichever scope and
    /// default roles come last.
    #[test]
    fn permission_names_are_unique() {
        let mut seen = HashSet::new();
        for permission in permissions() {
            assert!(
                seen.insert(permission.name),
                "permission {} is listed twice",
                permission.name
            );
        }
    }
}
