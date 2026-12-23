use std::time::Duration;
use tokio::sync::Mutex;
use tokio::time::{Instant, sleep};

/// Runs requests one at a time, in the order they came, each at least
/// `interval` after the one before it ended.
pub struct Queue {
    interval: Duration,
    /// When a request was last on its way. Tokio's mutex is fair: who waits
    /// for it is the queue.
    last: Mutex<Option<Instant>>,
}

impl Queue {
    pub fn new(interval: Duration) -> Self {
        Self {
            interval,
            last: Mutex::new(None),
        }
    }

    /// Run `request` when its turn comes. Dropping the future leaves the
    /// queue; a request that was already sent still counts.
    pub async fn run<T>(&self, request: impl Future<Output = T>) -> T {
        let mut last = self.last.lock().await;
        if let Some(last) = *last {
            sleep(self.interval.saturating_sub(last.elapsed())).await;
        }
        // Also before it is sent: the caller may drop it midway.
        *last = Some(Instant::now());
        let output = request.await;
        *last = Some(Instant::now());
        output
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use std::sync::Arc;
    use tokio::time::timeout;

    const INTERVAL: Duration = Duration::from_secs(10);

    #[tokio::test(start_paused = true)]
    async fn requests_at_once_go_out_in_order_and_apart() {
        let queue = Arc::new(Queue::new(INTERVAL));
        let started = Instant::now();
        let mut requests = Vec::new();
        for _ in 0..3 {
            let queue = queue.clone();
            requests.push(tokio::spawn(async move {
                queue
                    .run(async {
                        let sent = started.elapsed().as_secs();
                        sleep(Duration::from_secs(2)).await;
                        sent
                    })
                    .await
            }));
            tokio::task::yield_now().await;
        }
        let mut sent = Vec::new();
        for request in requests {
            sent.push(request.await.unwrap());
        }
        // Each takes 2 seconds, and the next one waits 10 after that.
        assert_eq!(sent, [0, 12, 24]);
    }

    #[tokio::test(start_paused = true)]
    async fn an_idle_queue_sends_at_once() {
        let queue = Queue::new(INTERVAL);
        queue.run(async {}).await;
        sleep(INTERVAL).await;
        let asked = Instant::now();
        queue.run(async {}).await;
        assert_eq!(asked.elapsed(), Duration::ZERO);
    }

    #[tokio::test(start_paused = true)]
    async fn a_dropped_request_counts_only_once_sent() {
        let queue = Queue::new(INTERVAL);
        let started = Instant::now();
        // Sent, and given up 3 seconds in.
        let sent = timeout(Duration::from_secs(3), queue.run(sleep(INTERVAL))).await;
        assert!(sent.is_err());
        // Given up while waiting, at 5 seconds: never sent.
        let waiting = timeout(Duration::from_secs(2), queue.run(async {})).await;
        assert!(waiting.is_err());
        queue.run(async {}).await;
        assert_eq!(started.elapsed().as_secs(), 10);
    }
}
