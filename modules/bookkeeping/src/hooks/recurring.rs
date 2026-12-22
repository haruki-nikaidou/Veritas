//! Records the occurrences of recurring payments marked "record
//! automatically" once they are due.

use crate::error::Error;
use crate::services::recurring::{RecordDue, RecurringService};
use kanau::processor::Processor;
use std::time::Duration;
use time::OffsetDateTime;
use wakuwaku::{CronJob, CronJobInterval, CronTick};

/// Records what is due on the tick's UTC calendar day. Every replica runs
/// it; an occurrence is recorded by one statement that matches nothing once
/// another replica recorded it.
pub struct RecordDuePayments {
    recurring: RecurringService,
}

impl RecordDuePayments {
    pub const fn new(recurring: RecurringService) -> Self {
        Self { recurring }
    }
}

impl Processor<CronTick> for RecordDuePayments {
    type Output = ();
    type Error = Error;

    #[tracing::instrument(name = "Cron:RecordDuePayments", skip_all, err)]
    async fn process(&self, tick: CronTick) -> Result<(), Error> {
        let today = OffsetDateTime::from(tick.fired_at).date();
        let recorded = self.recurring.process(RecordDue { today }).await?;
        if recorded > 0 {
            tracing::info!(recorded, "recorded the recurring payments due");
        }
        Ok(())
    }
}

impl CronJob for RecordDuePayments {
    const INTERVAL: CronJobInterval = CronJobInterval::AtLeast(Duration::from_secs(60 * 60));
}
