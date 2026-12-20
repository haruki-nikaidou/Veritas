//! The services, and the rules their operations are guarded by: using the
//! agent takes `ai_agent.use`, its search backend `ai_agent.manage`.

pub mod approval;
pub mod builtin_skills;
pub mod files;
pub mod hosts;
pub mod memory;
pub mod mounts;
pub mod notice;
pub mod notice_kind;
pub mod prompt;
pub mod session;
pub mod skills;
pub mod turn;
pub mod web;

pub use ai_agent::services::{ManageGuard, ManageRule, UseGuard, UseRule};

use crate::error::Error;
use membership::entities::db::member::MemberId;
use std::time::SystemTime;
use time::{OffsetDateTime, PrimitiveDateTime};

/// Now, in UTC, as the tables store it.
fn now_utc() -> PrimitiveDateTime {
    let now = OffsetDateTime::from(SystemTime::now());
    PrimitiveDateTime::new(now.date(), now.time())
}

/// The member a caller is; `InvalidInput` for a service account.
fn member_of(caller: &rebac::Caller) -> Result<MemberId, Error> {
    match caller.subject() {
        rebac::Subject::Member(member) => Ok(MemberId(member)),
        _ => Err(base::Error::InvalidInput.into()),
    }
}
