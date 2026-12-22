//! Fails the submissions whose receiving server went away.

use crate::error::Error;
use crate::services::submission::{EndLostReceives, LOST_AFTER, SubmissionService};
use kanau::processor::Processor;
use std::time::Duration;
use wakuwaku::{CronJob, CronJobInterval, CronTick};

/// Ends a submission being received that no server reported on for
/// [`LOST_AFTER`] as failed. Every replica runs it; ending is conditional on
/// the submission still being received, so one another replica ended is
/// told once.
pub struct FailLostReceives {
    submissions: SubmissionService,
}

impl FailLostReceives {
    pub const fn new(submissions: SubmissionService) -> Self {
        Self { submissions }
    }
}

impl Processor<CronTick> for FailLostReceives {
    type Output = ();
    type Error = Error;

    #[tracing::instrument(name = "Cron:FailLostReceives", skip_all, err)]
    async fn process(&self, tick: CronTick) -> Result<(), Error> {
        let Some(before) = tick.fired_at.checked_sub(LOST_AFTER) else {
            return Ok(());
        };
        self.submissions.process(EndLostReceives { before }).await
    }
}

impl CronJob for FailLostReceives {
    const INTERVAL: CronJobInterval = CronJobInterval::AfterFinish(Duration::from_secs(60));
}
