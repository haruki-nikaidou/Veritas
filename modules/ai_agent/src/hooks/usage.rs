//! The consumer of `ai_agent_usage`, and the retention of its receipts.

use crate::entities::db::usage::{CallRow, DeleteUsageReceiptsBefore, RecordUsage};
use crate::error::Error;
use crate::events::usage::{CallUsage, UsageRecorded};
use crate::utils::period::{from_unix, utc};
use kanau::processor::Processor;
use membership::entities::db::member::MemberId;
use std::num::NonZeroUsize;
use std::time::{Duration, SystemTime};
use wakuwaku::entity::sqlx::backend::PgSource;
use wakuwaku::entity::{Db, ReadWrite};
use wakuwaku::iggy::EventHandler;
use wakuwaku::iggy::error::HandleError;
use wakuwaku::{CronJob, CronJobInterval, CronTick, ServiceCreation};

/// How long a counted call stays recognisable: far longer than any Iggy
/// redelivery.
const RECEIPT_RETENTION: Duration = Duration::from_secs(7 * 24 * 60 * 60);

/// Counts each [`UsageRecorded`] into `ai_agent.usage_hourly`. A
/// redelivered call counts once, by its receipt.
pub struct RecordUsageHandler {
    db: Db<PgSource, ReadWrite>,
}

impl RecordUsageHandler {
    pub const fn new(db: Db<PgSource, ReadWrite>) -> Self {
        Self { db }
    }
}

impl ServiceCreation for RecordUsageHandler {
    type Dep = Db<PgSource, ReadWrite>;

    fn create_service(db: Db<PgSource, ReadWrite>) -> Self {
        Self::new(db)
    }
}

/// A call's counters as the table stores them.
fn row(call: &CallUsage) -> CallRow {
    let column = |value: u64| i64::try_from(value).unwrap_or(i64::MAX);
    CallRow {
        call_id: call.call_id,
        input_tokens: column(call.input_tokens),
        cached_input_tokens: column(call.cached_input_tokens),
        cache_creation_input_tokens: column(call.cache_creation_input_tokens),
        output_tokens: column(call.output_tokens),
        reasoning_tokens: column(call.reasoning_tokens),
        cost_nano_usd: column(call.cost_nano_usd),
    }
}

impl EventHandler<UsageRecorded> for RecordUsageHandler {
    // The consumer folds a key's run into one event.
    const MAX_BATCH: NonZeroUsize = NonZeroUsize::MIN;

    #[tracing::instrument(name = "Hook:UsageRecorded", skip_all, err, fields(identity = tracing::field::Empty))]
    async fn handle(&self, run: &[UsageRecorded]) -> Result<(), HandleError> {
        for event in run {
            telemetry::record_identity(rebac::Subject::Member(event.member_id));
            let Some(hour) = from_unix(event.hour_unix) else {
                tracing::error!(
                    hour = event.hour_unix,
                    "dropped usage of an impossible hour"
                );
                continue;
            };
            let recorded = self
                .db
                .process(RecordUsage::new(
                    MemberId(event.member_id),
                    hour,
                    event.provider.clone(),
                    event.model.clone(),
                    event.calls.iter().map(row).collect(),
                ))
                .await;
            match recorded {
                Ok(_) => {}
                // The member was purged since.
                Err(sqlx::Error::Database(error)) if error.is_foreign_key_violation() => {
                    tracing::debug!(member = %event.member_id, "dropped usage of a purged member");
                }
                Err(error) => return Err(Error::from(error).into()),
            }
        }
        Ok(())
    }
}

/// Deletes the receipts older than a week. Every replica runs it; deleting
/// a receipt that is already gone changes nothing.
pub struct DeleteOldUsageReceipts {
    db: Db<PgSource, ReadWrite>,
}

impl DeleteOldUsageReceipts {
    pub const fn new(db: Db<PgSource, ReadWrite>) -> Self {
        Self { db }
    }
}

impl Processor<CronTick> for DeleteOldUsageReceipts {
    type Output = ();
    type Error = Error;

    #[tracing::instrument(name = "Cron:DeleteOldUsageReceipts", skip_all, err)]
    async fn process(&self, tick: CronTick) -> Result<(), Error> {
        let Some(before) = tick
            .fired_at
            .checked_sub(RECEIPT_RETENTION)
            .filter(|before| *before > SystemTime::UNIX_EPOCH)
            .map(|before| utc(before.into()))
        else {
            return Ok(());
        };
        let deleted = self
            .db
            .process(DeleteUsageReceiptsBefore { before })
            .await?;
        if deleted > 0 {
            tracing::info!(deleted, "deleted the usage receipts past retention");
        }
        Ok(())
    }
}

impl CronJob for DeleteOldUsageReceipts {
    const INTERVAL: CronJobInterval = CronJobInterval::AtLeast(Duration::from_secs(60 * 60));
}
