//! Files of a member's storage an operation is handed.

use crate::error::Error;
use kanau::processor::Processor;
use membership::entities::db::member::MemberId;
use service_storage::services::grant::{Grant, GrantAccess, GrantService, RedeemGrant, Redeemed};

/// Redeem `grant`, which must name one file of `member`'s, for reading:
/// `PermissionsDenied` for a directory or another member's file,
/// [`GrantInvalid`](service_storage::error::Error::GrantInvalid) for a grant
/// that is not good.
pub(super) async fn redeem_file(
    grants: &GrantService,
    grant: Grant,
    member: MemberId,
) -> Result<Redeemed, Error> {
    let redeemed = grants
        .process(RedeemGrant {
            grant,
            access: GrantAccess::Read,
        })
        .await?;
    if redeemed.location.directory || redeemed.location.member != member {
        return Err(base::Error::PermissionsDenied.into());
    }
    Ok(redeemed)
}
