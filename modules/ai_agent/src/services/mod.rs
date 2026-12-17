//! The services, and the rules their operations are guarded by.

pub mod gateway;
pub mod memory;
pub mod provider;
pub mod run;
pub mod seed;
pub mod settings;
pub mod skill;
pub mod spend;
pub mod tools;

use crate::permissions::{ControlSpend, ManageAi, UseAi};
use membership::services::access::{Allowed, Guard, MemberObject, SelfOr};
use membership::services::resolver::PermissionResolver;
use rebac::{IsSelf, Organization};
use std::time::SystemTime;
use time::{OffsetDateTime, PrimitiveDateTime};

/// The caller holds `ai_agent.use`.
pub type UseRule = Allowed<UseAi, Organization>;
pub type UseGuard = Guard<Organization, UseRule>;
/// The caller holds `ai_agent.manage`.
pub type ManageRule = Allowed<ManageAi, Organization>;
pub type ManageGuard = Guard<Organization, ManageRule>;
/// The caller holds `ai_agent.spend_control`.
pub type SpendRule = Allowed<ControlSpend, Organization>;
pub type SpendGuard = Guard<Organization, SpendRule>;
/// The member is the caller, or the caller holds `ai_agent.spend_control`.
pub type OwnUsageRule = SelfOr<ControlSpend, MemberObject>;
pub type OwnUsageGuard = Guard<MemberObject, OwnUsageRule>;
/// The member is the caller.
pub type OwnRunGuard = Guard<MemberObject, IsSelf<PermissionResolver>>;

/// Now.
fn now() -> OffsetDateTime {
    SystemTime::now().into()
}

/// Now, in UTC, as the tables store it.
fn now_utc() -> PrimitiveDateTime {
    crate::utils::period::utc(now())
}
