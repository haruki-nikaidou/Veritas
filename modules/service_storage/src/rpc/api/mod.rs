//! The `api` gRPC services: any authenticated caller, each call guarded by
//! the permission proof.

mod backend;
mod quota;

pub use backend::BackendRpc;
pub use quota::QuotaRpc;

use base::Error;

/// A wire byte count, which is never negative.
fn amount(value: i64) -> Result<u64, Error> {
    u64::try_from(value).map_err(|_| Error::InvalidInput)
}

/// A byte count as the wire carries it.
fn wire(value: u64) -> i64 {
    i64::try_from(value).unwrap_or(i64::MAX)
}
