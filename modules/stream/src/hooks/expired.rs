//! Requeues the submissions whose agent stopped reporting.

use crate::error::Error;
use crate::services::packaging::RequeueExpired;
use crate::services::submission::SubmissionService;
use kanau::processor::Processor;
use std::time::Duration;
use wakuwaku::{CronJob, CronJobInterval, CronTick};

/// Queues a submission whose lease expired again, or fails it once it was
/// claimed [`MAX_ATTEMPTS`](crate::model::MAX_ATTEMPTS) times. Every replica
/// runs it; each step is conditional on the lost lease, so a submission
/// another replica handled is left alone.
pub struct RequeueExpiredSubmissions {
    submissions: SubmissionService,
}

impl RequeueExpiredSubmissions {
    pub const fn new(submissions: SubmissionService) -> Self {
        Self { submissions }
    }
}

impl Processor<CronTick> for RequeueExpiredSubmissions {
    type Output = ();
    type Error = Error;

    #[tracing::instrument(name = "Cron:RequeueExpiredSubmissions", skip_all, err)]
    async fn process(&self, tick: CronTick) -> Result<(), Error> {
        self.submissions
            .process(RequeueExpired {
                before: tick.fired_at,
            })
            .await
    }
}

impl CronJob for RequeueExpiredSubmissions {
    const INTERVAL: CronJobInterval = CronJobInterval::AtLeast(Duration::from_secs(30));
}
