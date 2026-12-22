//! Requeues the tasks whose runner stopped reporting.

use crate::entities::db::task::{ListExpiredTasks, RequeueTask, TaskState};
use crate::error::Error;
use crate::model::{Failure, MAX_ATTEMPTS};
use crate::services::task::TaskService;
use crate::services::utc;
use kanau::processor::Processor;
use std::time::Duration;
use wakuwaku::{CronJob, CronJobInterval, CronTick};

/// The tasks handled per tick.
const BATCH: i64 = 50;

/// Gives back the outputs a lost runner reserved, then queues its task
/// again, or fails it once it was claimed [`MAX_ATTEMPTS`] times. Every
/// replica runs it; each step is conditional on the lost lease, so a task
/// another replica handled is left alone.
pub struct RequeueExpiredTasks {
    tasks: TaskService,
}

impl RequeueExpiredTasks {
    pub const fn new(tasks: TaskService) -> Self {
        Self { tasks }
    }
}

impl Processor<CronTick> for RequeueExpiredTasks {
    type Output = ();
    type Error = Error;

    #[tracing::instrument(name = "Cron:RequeueExpiredTasks", skip_all, err)]
    async fn process(&self, tick: CronTick) -> Result<(), Error> {
        let expired = self
            .tasks
            .db()
            .process(ListExpiredTasks {
                before: utc(tick.fired_at),
                limit: BATCH,
            })
            .await?;
        for task in expired {
            let Some(lease) = task.lease_id else {
                continue;
            };
            self.tasks.release_outputs(&task).await;
            if task.attempts < MAX_ATTEMPTS {
                let requeued = self
                    .tasks
                    .db()
                    .process(RequeueTask { id: task.id, lease })
                    .await?;
                if requeued {
                    tracing::info!(task = %task.id, "requeued a task its runner lost");
                }
            } else {
                let ended = self
                    .tasks
                    .end(
                        task.id,
                        lease,
                        TaskState::Failed,
                        Some(Failure::RunnerLost),
                        None,
                        task.log_tail.clone(),
                        Vec::new(),
                    )
                    .await;
                match ended {
                    Ok(()) | Err(Error::LeaseLost) => {}
                    Err(error) => return Err(error),
                }
            }
        }
        Ok(())
    }
}

impl CronJob for RequeueExpiredTasks {
    const INTERVAL: CronJobInterval = CronJobInterval::AtLeast(Duration::from_secs(30));
}
