//! Topic `service_storage_work`: the end of work whose destination a write
//! grant named.

use kanau::{RkyvMessageDe, RkyvMessageSer};
use std::hash::DefaultHasher;
use uuid::Uuid;
use wakuwaku::iggy::{
    Event, EventAtomicOrdering, EventBody, EventTypeTag, IggySuperPartitionName, NonAssociative,
    PartitionKey,
};

/// Routes events of one member (by its ID) to `service_storage_work`.
/// `DefaultHasher` is stable while every publisher uses the pinned toolchain.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct WorkKey(pub Uuid);

impl PartitionKey for WorkKey {
    type PartitionMerge = DefaultHasher;
    const SUPER_PARTITION_NAME: IggySuperPartitionName =
        IggySuperPartitionName("service_storage_work");
}

/// **Public event**: work that wrote where a write grant named ended, well
/// or not. `label` is the grant's label, so the module that issued the
/// grant recognizes its own work; `text` says what happened in fixed
/// sentences with IDs, tool names and counts only, never a file name.
///
/// Published by: `service_storage` (`GrantService`, for the module that did
/// the work)
/// Consumed by: `home_agent` (`QueueWorkNotice`)
/// Route: topic `service_storage_work`, type tag `1`, keyed by [`WorkKey`]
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
pub struct WorkEnded {
    pub member_id: Uuid,
    pub label: String,
    /// The work's own ID: the same end told twice has the same one.
    pub work_id: Uuid,
    /// The module that did the work.
    pub source: String,
    pub succeeded: bool,
    pub text: String,
    pub ended_at_unix_ms: i64,
}

impl EventBody for WorkEnded {}

impl Event for WorkEnded {
    const TYPE_TAG: EventTypeTag = EventTypeTag::new(1);
    type Key = WorkKey;
    type Algebra = NonAssociative;

    fn key(&self) -> WorkKey {
        WorkKey(self.member_id)
    }

    fn atomic_ordering(&self) -> EventAtomicOrdering {
        EventAtomicOrdering::Relaxed
    }
}
