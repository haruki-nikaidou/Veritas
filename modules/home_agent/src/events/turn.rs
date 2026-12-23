//! Topic `home_agent_turn`: turns that ran without the member, of which the
//! agent wants them told.

use kanau::{RkyvMessageDe, RkyvMessageSer};
use std::hash::DefaultHasher;
use uuid::Uuid;
use wakuwaku::iggy::{
    Event, EventAtomicOrdering, EventBody, EventTypeTag, IggySuperPartitionName, NonAssociative,
    PartitionKey,
};

/// Routes events of one member (by its ID) to `home_agent_turn`.
/// `DefaultHasher` is stable while every publisher uses the pinned toolchain.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct TurnOwnerKey(pub Uuid);

impl PartitionKey for TurnOwnerKey {
    type PartitionMerge = DefaultHasher;
    const SUPER_PARTITION_NAME: IggySuperPartitionName = IggySuperPartitionName("home_agent_turn");
}

/// A turn Veritas started for work that ended, with nobody there, ended, and
/// the agent asked in it to notify the member (`turn.set({notifyUser: true})`).
///
/// Published by: `home_agent` (`TurnService`, when such a turn ends)
/// Consumed by: `home_agent` (`NotifyUnattendedTurn`: tells the member)
/// Route: topic `home_agent_turn`, type tag `1`, keyed by [`TurnOwnerKey`]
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
pub struct UnattendedTurnEnded {
    pub member_id: Uuid,
    pub session_id: Uuid,
    pub turn_id: Uuid,
    /// Empty for a session not titled yet.
    pub session_title: String,
    /// Whether the turn finished, rather than failed or was stopped.
    pub finished: bool,
    pub ended_at_unix_ms: i64,
}

impl EventBody for UnattendedTurnEnded {}

impl Event for UnattendedTurnEnded {
    const TYPE_TAG: EventTypeTag = EventTypeTag::new(1);
    type Key = TurnOwnerKey;
    type Algebra = NonAssociative;

    fn key(&self) -> TurnOwnerKey {
        TurnOwnerKey(self.member_id)
    }

    fn atomic_ordering(&self) -> EventAtomicOrdering {
        EventAtomicOrdering::Relaxed
    }
}
