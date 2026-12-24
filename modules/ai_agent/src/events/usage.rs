//! Topic `ai_agent_usage`: what the model calls of runs used.
//!
//! [`AgentService`](crate::services::run::AgentService) publishes a
//! [`UsageRecorded`] after each model call with usage;
//! [`RecordUsageHandler`](crate::hooks::usage::RecordUsageHandler) counts it
//! into `ai_agent.usage_hourly`, off the request path.

use kanau::{RkyvMessageDe, RkyvMessageSer};
use std::hash::DefaultHasher;
use uuid::Uuid;
use wakuwaku::iggy::{
    Associative, Event, EventAtomicOrdering, EventBody, EventSemigroup, EventTypeTag,
    IggySuperPartitionName, PartitionKey,
};

/// Routes usage to `ai_agent_usage` by the row it counts into: member,
/// hour, provider and model. `DefaultHasher` is stable while every
/// publisher uses the pinned toolchain.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct UsageKey {
    pub member_id: Uuid,
    pub hour_unix: i64,
    pub provider: String,
    pub model: String,
}

impl PartitionKey for UsageKey {
    type PartitionMerge = DefaultHasher;
    const SUPER_PARTITION_NAME: IggySuperPartitionName = IggySuperPartitionName("ai_agent_usage");
}

/// One model call's usage. No token is in two counters.
#[derive(
    Debug,
    Clone,
    Copy,
    PartialEq,
    Eq,
    rkyv::Archive,
    rkyv::Serialize,
    rkyv::Deserialize,
    RkyvMessageSer,
    RkyvMessageDe,
)]
pub struct CallUsage {
    /// UUID v7, drawn when the call finished: a redelivered call counts
    /// once.
    pub call_id: Uuid,
    /// Input read from the provider's cache.
    pub cached_input_tokens: u64,
    /// Input written to the provider's cache.
    pub cache_write_tokens: u64,
    /// The rest of the input.
    pub input_tokens: u64,
    /// Includes reasoning.
    pub output_tokens: u64,
    /// Priced at the model's prices when the call was made.
    pub cost_nano_usd: u64,
}

/// A member's model calls of one model of one provider in one hour.
///
/// Published by: `ai_agent` ([`AgentService`](crate::services::run::AgentService),
/// one per model call with usage, as it finishes)
/// Consumed by: `ai_agent`
/// ([`RecordUsageHandler`](crate::hooks::usage::RecordUsageHandler): counts
/// it into `ai_agent.usage_hourly`)
/// Route: topic `ai_agent_usage`, type tag `2`, keyed by [`UsageKey`]. Tag
/// `1` was this event with cached input counted in `input_tokens` too.
///
/// [`Associative`]: the events of one key differ only in their calls, so
/// the consumer folds a run of them into one by concatenating the calls.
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
pub struct UsageRecorded {
    pub member_id: Uuid,
    /// The start of the hour, Unix seconds.
    pub hour_unix: i64,
    /// The provider's vendor.
    pub provider: String,
    /// The vendor's model ID.
    pub model: String,
    pub calls: Vec<CallUsage>,
}

impl EventBody for UsageRecorded {}

impl EventSemigroup for UsageRecorded {
    fn combine(mut self, other: Self) -> Self {
        self.calls.extend(other.calls);
        self
    }
}

impl Event for UsageRecorded {
    const TYPE_TAG: EventTypeTag = EventTypeTag::new(2);
    type Key = UsageKey;
    type Algebra = Associative;

    fn key(&self) -> UsageKey {
        UsageKey {
            member_id: self.member_id,
            hour_unix: self.hour_unix,
            provider: self.provider.clone(),
            model: self.model.clone(),
        }
    }

    fn atomic_ordering(&self) -> EventAtomicOrdering {
        EventAtomicOrdering::Relaxed
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn call(id: u128) -> CallUsage {
        CallUsage {
            call_id: Uuid::from_u128(id),
            cached_input_tokens: 0,
            cache_write_tokens: 0,
            input_tokens: 1,
            output_tokens: 1,
            cost_nano_usd: 1,
        }
    }

    fn usage(calls: Vec<CallUsage>) -> UsageRecorded {
        UsageRecorded {
            member_id: Uuid::from_u128(7),
            hour_unix: 3600,
            provider: "anthropic".into(),
            model: "claude".into(),
            calls,
        }
    }

    #[test]
    fn combine_keeps_every_call() {
        let folded = usage(vec![call(1)]).combine(usage(vec![call(2), call(3)]));
        assert_eq!(folded, usage(vec![call(1), call(2), call(3)]));
        assert_eq!(folded.key(), usage(vec![]).key());
    }
}
