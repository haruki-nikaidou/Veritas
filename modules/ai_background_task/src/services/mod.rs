//! The services, and the rules their operations are guarded by.
//!
//! The member side of [`task::TaskService`] is unguarded: it is called
//! module to module, by an AI application that already proved the member
//! may use AI. The runner side takes a [`RunnerGuard`].

pub mod runner;
pub mod task;

use crate::permissions::RunTasks;
use membership::services::access::{Allowed, Guard};
use rebac::Organization;
use std::time::SystemTime;
use time::{OffsetDateTime, PrimitiveDateTime};

/// The caller holds `ai_background_task.runner`.
pub type RunnerRule = Allowed<RunTasks, Organization>;
pub type RunnerGuard = Guard<Organization, RunnerRule>;

/// `at`, in UTC, as the tables store it.
pub fn utc(at: SystemTime) -> PrimitiveDateTime {
    let at = OffsetDateTime::from(at);
    PrimitiveDateTime::new(at.date(), at.time())
}

/// Now, in UTC, as the tables store it.
fn now_utc() -> PrimitiveDateTime {
    utc(SystemTime::now())
}
