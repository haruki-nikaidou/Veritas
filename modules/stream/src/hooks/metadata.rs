//! Keeps the library's metadata: matches new titles, and loads AniDB's
//! title list once a day.

use crate::entities::redis::metadata::{ANIDB_TITLES_LOCK_NAME, MATCH_LOCK_NAME, METADATA_LOCK};
use crate::error::Error;
use crate::services::metadata::automation::MatchPending;
use crate::services::metadata::{MetadataService, RefreshAnidbTitles};
use crate::services::utc;
use base::entities::redis::RedisDb;
use kanau::processor::Processor;
use std::time::Duration;
use wakuwaku::entity::ReadWrite;
use wakuwaku::{CronJob, CronJobInterval, CronTick};

/// How many titles a run looks for.
const TITLES_PER_RUN: i64 = 5;

/// Matches the titles waiting for it. Every replica runs it;
/// [`METADATA_LOCK`] lets one at a time through, and a replica that finds it
/// taken skips the tick.
pub struct MatchPendingTitles {
    metadata: MetadataService,
    redis: RedisDb<ReadWrite>,
}

impl MatchPendingTitles {
    pub const fn new(metadata: MetadataService, redis: RedisDb<ReadWrite>) -> Self {
        Self { metadata, redis }
    }
}

impl Processor<CronTick> for MatchPendingTitles {
    type Output = ();
    type Error = Error;

    #[tracing::instrument(name = "Cron:MatchPendingTitles", skip_all, err)]
    async fn process(&self, _: CronTick) -> Result<(), Error> {
        let Some(token) = self
            .redis
            .process(METADATA_LOCK.try_lock(MATCH_LOCK_NAME))
            .await?
        else {
            return Ok(());
        };
        let matched = self
            .metadata
            .process(MatchPending {
                limit: TITLES_PER_RUN,
            })
            .await;
        // Release even after a failure, so the next tick need not wait for
        // the TTL.
        let released = self.redis.process(token.release()).await;
        let matched = matched?;
        if matched > 0 {
            tracing::info!(titles = matched, "matched titles with their metadata");
        }
        released?;
        Ok(())
    }
}

impl CronJob for MatchPendingTitles {
    const INTERVAL: CronJobInterval = CronJobInterval::AfterFinish(Duration::from_secs(30));
}

/// Loads AniDB's title list when a day has passed since the last attempt,
/// or a client was just set. Locked as [`MatchPendingTitles`].
pub struct RefreshAnidbTitlesJob {
    metadata: MetadataService,
    redis: RedisDb<ReadWrite>,
}

impl RefreshAnidbTitlesJob {
    pub const fn new(metadata: MetadataService, redis: RedisDb<ReadWrite>) -> Self {
        Self { metadata, redis }
    }
}

impl Processor<CronTick> for RefreshAnidbTitlesJob {
    type Output = ();
    type Error = Error;

    #[tracing::instrument(name = "Cron:RefreshAnidbTitlesJob", skip_all, err)]
    async fn process(&self, tick: CronTick) -> Result<(), Error> {
        let Some(token) = self
            .redis
            .process(METADATA_LOCK.try_lock(ANIDB_TITLES_LOCK_NAME))
            .await?
        else {
            return Ok(());
        };
        let refreshed = self
            .metadata
            .process(RefreshAnidbTitles {
                now: utc(tick.fired_at),
            })
            .await;
        let released = self.redis.process(token.release()).await;
        refreshed?;
        released?;
        Ok(())
    }
}

impl CronJob for RefreshAnidbTitlesJob {
    const INTERVAL: CronJobInterval = CronJobInterval::AtLeast(Duration::from_secs(300));
}
