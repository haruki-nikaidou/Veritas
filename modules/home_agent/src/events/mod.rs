//! Apache Iggy events: what `home_agent` tells its own hooks.
//!
//! wakuwaku does not create the stream or the main topic: list every topic in
//! [`TOPICS`], and `manage-tool iggy provision` creates it.

pub mod turn;

use base::events::TopicSpec;

/// Every topic of this module, provisioned by `manage-tool`.
pub const TOPICS: &[TopicSpec] = &[TopicSpec::of::<turn::TurnOwnerKey>(3)];
