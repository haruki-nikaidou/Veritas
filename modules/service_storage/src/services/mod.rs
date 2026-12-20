//! The services, and the rules their operations are guarded by.

pub mod backend;
pub mod bucket;
pub mod grant;
pub mod quota;
pub mod storage;
pub mod transfer;

use crate::permissions::ManageStorage;
use membership::services::access::{Allowed, Guard, MemberObject};
use membership::services::resolver::PermissionResolver;
use rebac::{IsSelf, Organization};
use std::time::SystemTime;
use time::PrimitiveDateTime;

/// The caller holds `service_storage.manage`.
pub type ManageRule = Allowed<ManageStorage, Organization>;
pub type ManageGuard = Guard<Organization, ManageRule>;
/// The member is the caller.
pub type OwnUsageRule = IsSelf<PermissionResolver>;
pub type OwnUsageGuard = Guard<MemberObject, OwnUsageRule>;

/// Now, in UTC, as the tables store it.
fn now_utc() -> PrimitiveDateTime {
    crate::utils::time::utc(SystemTime::now().into())
}
