//! The services, and the rules their operations are guarded by.
//!
//! Every member-facing rule includes [`Base`]: `stream.base` is the door to
//! the whole platform. The agent's side takes an [`AgentGuard`].

pub mod bucket;
pub mod bucket_settings;
pub mod cover;
pub mod discovery;
mod granted;
pub mod library;
pub mod metadata;
pub mod packaging;
pub mod playback;
pub mod submission;
pub mod subtitle;
pub mod thumbnail;

use crate::error::Error;
use crate::permissions::{ActAsStreamAgent, ManageStream, WatchStream};
use membership::entities::db::member::MemberId;
use membership::services::access::{Allowed, Guard};
use rebac::Organization;
use std::time::SystemTime;
use time::{OffsetDateTime, PrimitiveDateTime};
use wakuwaku::proof::And;

/// The caller holds `stream.base`.
pub type Base = Allowed<WatchStream, Organization>;
/// [`Base`], and `stream.manage`.
pub type Manage = And<Base, Allowed<ManageStream, Organization>>;
/// The caller holds `stream.agent`.
pub type AgentRule = Allowed<ActAsStreamAgent, Organization>;

pub type BaseGuard = Guard<Organization, Base>;
pub type ManageGuard = Guard<Organization, Manage>;
pub type AgentGuard = Guard<Organization, AgentRule>;

/// `at`, in UTC, as the tables store it.
pub fn utc(at: SystemTime) -> PrimitiveDateTime {
    let at = OffsetDateTime::from(at);
    PrimitiveDateTime::new(at.date(), at.time())
}

/// Now, in UTC, as the tables store it.
pub(crate) fn now_utc() -> PrimitiveDateTime {
    utc(SystemTime::now())
}

/// The member a guard is for; `InvalidInput` for a service account.
pub(crate) fn member_of<P>(guard: &Guard<Organization, P>) -> Result<MemberId, Error> {
    match guard.subject().caller.subject() {
        rebac::Subject::Member(member) => Ok(MemberId(member)),
        _ => Err(base::Error::InvalidInput.into()),
    }
}
