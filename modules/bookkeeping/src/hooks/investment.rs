//! Records the payouts of the investments marked "record automatically"
//! once they are due.

use crate::error::Error;
use crate::services::investment::{InvestmentService, RecordDue};
use kanau::processor::Processor;
use std::time::Duration;
use time::OffsetDateTime;
use wakuwaku::{CronJob, CronJobInterval, CronTick};

/// Records what is due on the tick's UTC calendar day. Every replica runs
/// it; a payout is recorded under a lock on its investment, so the replica
/// that comes second finds nothing due.
pub struct RecordDuePayouts {
    investments: InvestmentService,
}

impl RecordDuePayouts {
    pub const fn new(investments: InvestmentService) -> Self {
        Self { investments }
    }
}

impl Processor<CronTick> for RecordDuePayouts {
    type Output = ();
    type Error = Error;

    #[tracing::instrument(name = "Cron:RecordDuePayouts", skip_all, err)]
    async fn process(&self, tick: CronTick) -> Result<(), Error> {
        let today = OffsetDateTime::from(tick.fired_at).date();
        let recorded = self.investments.process(RecordDue { today }).await?;
        if recorded > 0 {
            tracing::info!(recorded, "recorded the investment payouts due");
        }
        Ok(())
    }
}

impl CronJob for RecordDuePayouts {
    const INTERVAL: CronJobInterval = CronJobInterval::AtLeast(Duration::from_secs(60 * 60));
}
