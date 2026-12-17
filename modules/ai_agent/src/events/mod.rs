//! The events this module publishes.

pub mod usage;

use base::events::TopicSpec;

/// Every topic of this module; `manage-tool iggy provision` creates them.
pub const TOPICS: &[TopicSpec] = &[TopicSpec::of::<usage::UsageKey>(3)];
