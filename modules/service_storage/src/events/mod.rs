//! Apache Iggy events: what `service_storage` tells other modules.
//!
//! wakuwaku does not create the stream or the main topic: list every topic in
//! [`TOPICS`], and `manage-tool iggy provision` creates it.

pub mod work;

use base::events::TopicSpec;

/// Every topic of this module, provisioned by `manage-tool`.
pub const TOPICS: &[TopicSpec] = &[TopicSpec::of::<work::WorkKey>(3)];
