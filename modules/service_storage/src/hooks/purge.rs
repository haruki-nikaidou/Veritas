//! Deletes a purged member's objects from the bucket.
//!
//! Their rows are already gone with the member (`ON DELETE CASCADE`); this
//! deletes everything under `<member>/`. A redelivered event finds nothing
//! more to delete.

use crate::error::{self, Error};
use crate::services::bucket::{Bucket, member_prefix};
use membership::entities::db::member::MemberId;
use membership::events::member::MemberPurged;
use std::num::NonZeroUsize;
use tokio_stream::StreamExt;
use tracing::Instrument;
use wakuwaku::ServiceCreation;
use wakuwaku::iggy::EventHandler;
use wakuwaku::iggy::error::HandleError;

/// Consumer of `membership_member`'s [`MemberPurged`].
pub struct PurgeMemberObjects {
    bucket: Bucket,
}

impl ServiceCreation for PurgeMemberObjects {
    type Dep = Bucket;

    fn create_service(bucket: Bucket) -> Self {
        Self { bucket }
    }
}

impl PurgeMemberObjects {
    async fn purge(&self, member: MemberId) -> Result<(), Error> {
        let store = match self.bucket.store().await {
            Ok(store) => store,
            // No bucket: nothing was ever stored.
            Err(Error::NotConfigured) => return Ok(()),
            Err(other) => return Err(other),
        };
        let locations = store
            .list(Some(&member_prefix(member)))
            .map(|meta| meta.map(|meta| meta.location));
        let mut deleted = store.delete_stream(Box::pin(locations));
        async {
            while let Some(done) = deleted.next().await {
                done.map_err(error::backend)?;
            }
            Ok(())
        }
        .instrument(tracing::info_span!("Bucket:delete"))
        .await
    }
}

impl EventHandler<MemberPurged> for PurgeMemberObjects {
    const MAX_BATCH: NonZeroUsize = NonZeroUsize::MIN;

    #[tracing::instrument(name = "Hook:MemberPurged", skip_all, err, fields(identity = tracing::field::Empty))]
    async fn handle(&self, run: &[MemberPurged]) -> Result<(), HandleError> {
        for event in run {
            telemetry::record_identity(rebac::Subject::Member(event.member_id));
            self.purge(MemberId(event.member_id)).await?;
        }
        Ok(())
    }
}
