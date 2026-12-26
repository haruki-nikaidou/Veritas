//! The engine's job queue: the reactions of settled Promises, which is how
//! an `await` goes on.
//!
//! boa's own executor runs until its queue is empty, which a script that
//! keeps queueing never lets happen. This one stops when the input's time
//! is over, and can be emptied when an input is stopped, so that nothing of
//! it runs in the next one.

use std::cell::RefCell;
use std::collections::VecDeque;
use std::rc::Rc;

use boa_engine::job::{GenericJob, Job, JobExecutor, PromiseJob};
use boa_engine::{Context, JsResult};

use crate::calls::out_of_time;

/// The jobs a script's Promises queue.
#[derive(Default)]
pub(crate) struct Jobs {
    promise: RefCell<VecDeque<PromiseJob>>,
    generic: RefCell<VecDeque<GenericJob>>,
}

impl Jobs {
    /// Forget the queued jobs.
    pub(crate) fn clear(&self) {
        self.promise.borrow_mut().clear();
        self.generic.borrow_mut().clear();
    }
}

impl JobExecutor for Jobs {
    fn enqueue_job(self: Rc<Self>, job: Job, _: &mut Context) {
        match job {
            Job::PromiseJob(job) => self.promise.borrow_mut().push_back(job),
            Job::GenericJob(job) => self.generic.borrow_mut().push_back(job),
            // Timers and native async functions, which no script has.
            _ => {}
        }
    }

    /// Runs the jobs, those they queue too, until none is left, one fails
    /// with what a script cannot catch, or the input's time is over.
    fn run_jobs(self: Rc<Self>, context: &mut Context) -> JsResult<()> {
        loop {
            if out_of_time() {
                self.clear();
                return Ok(());
            }
            // Popped before it runs: a job queues jobs.
            let promise = self.promise.borrow_mut().pop_front();
            if let Some(job) = promise {
                job.call(context)?;
                continue;
            }
            let generic = self.generic.borrow_mut().pop_front();
            match generic {
                Some(job) => job.call(context)?,
                None => return Ok(()),
            };
        }
    }
}
