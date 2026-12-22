//! Fails the copies the torrent agent stopped reporting on.

use crate::error::Error;
use crate::services::copy::{CopyService, EndLostCopies, LOST_AFTER};
use kanau::processor::Processor;
use std::time::Duration;
use wakuwaku::{CronJob, CronJobInterval, CronTick};

/// Ends a running copy silent for [`LOST_AFTER`] as failed, giving back what
/// it reserved. Every replica runs it; ending is conditional on the copy
/// still running, so a copy another replica ended is told once.
pub struct FailLostCopies {
    copies: CopyService,
}

impl FailLostCopies {
    pub const fn new(copies: CopyService) -> Self {
        Self { copies }
    }
}

impl Processor<CronTick> for FailLostCopies {
    type Output = ();
    type Error = Error;

    #[tracing::instrument(name = "Cron:FailLostCopies", skip_all, err)]
    async fn process(&self, tick: CronTick) -> Result<(), Error> {
        let Some(before) = tick.fired_at.checked_sub(LOST_AFTER) else {
            return Ok(());
        };
        self.copies.process(EndLostCopies { before }).await
    }
}

impl CronJob for FailLostCopies {
    const INTERVAL: CronJobInterval = CronJobInterval::AfterFinish(Duration::from_secs(60));
}
