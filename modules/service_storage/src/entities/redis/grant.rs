//! Grants: what a token lets another module's operation reach. Named by
//! the BLAKE3 hash of the token, so Redis never holds a usable token.

use kanau::{RkyvMessageDe, RkyvMessageSer};
use std::time::Duration;
use wakuwaku::entity::redis::collection::cache::Cache;

/// How long a grant can be redeemed.
pub const GRANT_TTL: Duration = Duration::from_secs(900);

/// Each grant, for [`GRANT_TTL`].
pub const GRANT: Cache<[u8], GrantBody> = Cache::new("service_storage_grant", GRANT_TTL);

/// One file or directory of one member in one scope, for reading or
/// writing.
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
pub struct GrantBody {
    /// The member's ID bytes.
    pub member: [u8; 16],
    pub scope: String,
    /// The file's key, or the directory's key prefix: empty or ending in
    /// `/`.
    pub base: String,
    pub directory: bool,
    /// `false`: read only.
    pub write: bool,
    /// What the issuer chose to recognize the work by.
    pub label: String,
}
