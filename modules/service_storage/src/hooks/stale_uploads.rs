//! Releases the uploads that never finished.

use crate::entities::db::object::{ListStaleUploads, ReleaseObject};
use crate::error::{self, Error};
use crate::services::bucket::{Bucket, object_path};
use crate::utils::key::ObjectKey;
use crate::utils::time::utc;
use kanau::processor::Processor;
use object_store::ObjectStoreExt;
use std::time::{Duration, SystemTime};
use tracing::Instrument;
use wakuwaku::entity::sqlx::backend::PgSource;
use wakuwaku::entity::{Db, ReadWrite};
use wakuwaku::{CronJob, CronJobInterval, CronTick};

/// How long an upload may stay in flight before it counts as dead.
const STALE_AFTER: Duration = Duration::from_secs(60 * 60);
/// The uploads released per tick.
const BATCH: i64 = 100;

/// Deletes what an upload begun over an hour ago and never finished left
/// in the bucket, and gives its bytes back. Every replica runs it;
/// releasing a row that is gone changes nothing.
pub struct ReleaseStaleUploads {
    db: Db<PgSource, ReadWrite>,
    bucket: Bucket,
}

impl ReleaseStaleUploads {
    pub const fn new(db: Db<PgSource, ReadWrite>, bucket: Bucket) -> Self {
        Self { db, bucket }
    }
}

impl Processor<CronTick> for ReleaseStaleUploads {
    type Output = ();
    type Error = Error;

    #[tracing::instrument(name = "Cron:ReleaseStaleUploads", skip_all, err)]
    async fn process(&self, tick: CronTick) -> Result<(), Error> {
        let Some(before) = tick
            .fired_at
            .checked_sub(STALE_AFTER)
            .filter(|before| *before > SystemTime::UNIX_EPOCH)
            .map(|before| utc(before.into()))
        else {
            return Ok(());
        };
        let store = match self.bucket.store().await {
            Ok(store) => store,
            // No bucket: nothing can be in flight.
            Err(Error::NotConfigured) => return Ok(()),
            Err(other) => return Err(other),
        };
        let rows = self
            .db
            .process(ListStaleUploads {
                before,
                limit: BATCH,
            })
            .await?;
        let mut released = 0_usize;
        for row in rows {
            let key = ObjectKey::trusted(row.key);
            match store
                .delete(&object_path(row.member_id, &row.scope, &key))
                .instrument(tracing::info_span!("Bucket:delete"))
                .await
            {
                Ok(()) | Err(object_store::Error::NotFound { .. }) => {}
                Err(other) => return Err(error::backend(other)),
            }
            let gone = self
                .db
                .process(ReleaseObject {
                    member: row.member_id,
                    scope: row.scope,
                    key: key.as_str().to_owned(),
                })
                .await?;
            if gone {
                released = released.saturating_add(1);
            }
        }
        if released > 0 {
            tracing::info!(released, "released the uploads that never finished");
        }
        Ok(())
    }
}

impl CronJob for ReleaseStaleUploads {
    const INTERVAL: CronJobInterval = CronJobInterval::AtLeast(Duration::from_secs(60 * 60));
}
