//! The `api` gRPC services: any authenticated caller, each call guarded by
//! the permission proof.

mod bug_report;
mod provider;
mod settings;
mod spend;

pub use bug_report::BugReportRpc;
pub use provider::ProviderRpc;
pub use settings::SettingsRpc;
pub use spend::SpendRpc;

use base::Error;

/// A wire amount or price, which is never negative.
fn amount(value: i64) -> Result<u64, Error> {
    u64::try_from(value).map_err(|_| Error::InvalidInput)
}

/// An amount as the wire carries it.
fn wire(value: u64) -> i64 {
    i64::try_from(value).unwrap_or(i64::MAX)
}
