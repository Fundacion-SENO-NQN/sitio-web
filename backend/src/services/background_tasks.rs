use std::{
    future::Future,
    sync::{
        Arc,
        atomic::{AtomicUsize, Ordering},
    },
    time::Duration,
};
use tokio::sync::Notify;

/// Tracks detached background tasks (such as post-response SMTP deliveries) so
/// graceful shutdown on SIGTERM/SIGINT waits for in-flight work before exit.
#[derive(Clone, Default)]
pub struct BackgroundTaskTracker {
    active: Arc<AtomicUsize>,
    idle_notify: Arc<Notify>,
}

struct TaskGuard {
    active: Arc<AtomicUsize>,
    idle_notify: Arc<Notify>,
}

impl Drop for TaskGuard {
    fn drop(&mut self) {
        if self.active.fetch_sub(1, Ordering::AcqRel) == 1 {
            self.idle_notify.notify_waiters();
        }
    }
}

impl BackgroundTaskTracker {
    pub fn spawn<F>(&self, future: F)
    where
        F: Future<Output = ()> + Send + 'static,
    {
        self.active.fetch_add(1, Ordering::AcqRel);
        let guard = TaskGuard {
            active: self.active.clone(),
            idle_notify: self.idle_notify.clone(),
        };
        tokio::spawn(async move {
            let _guard = guard;
            future.await;
        });
    }

    pub fn active_count(&self) -> usize {
        self.active.load(Ordering::Acquire)
    }

    /// Waits until all spawned tasks complete or `timeout` elapses.
    /// Returns `true` if all tasks drained cleanly.
    pub async fn wait_for_idle(&self, timeout: Duration) -> bool {
        let wait = async {
            loop {
                let notified = self.idle_notify.notified();
                if self.active.load(Ordering::Acquire) == 0 {
                    return;
                }
                notified.await;
            }
        };

        tokio::time::timeout(timeout, wait).await.is_ok()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn waits_for_spawned_tasks_to_drain() {
        let tracker = BackgroundTaskTracker::default();
        assert_eq!(tracker.active_count(), 0);
        assert!(tracker.wait_for_idle(Duration::from_millis(50)).await);

        let done = Arc::new(AtomicUsize::new(0));
        let done_clone = done.clone();
        tracker.spawn(async move {
            tokio::time::sleep(Duration::from_millis(40)).await;
            done_clone.store(1, Ordering::Release);
        });

        assert_eq!(tracker.active_count(), 1);
        assert!(tracker.wait_for_idle(Duration::from_secs(1)).await);
        assert_eq!(done.load(Ordering::Acquire), 1);
        assert_eq!(tracker.active_count(), 0);
    }

    #[tokio::test]
    async fn times_out_if_task_exceeds_grace_window() {
        let tracker = BackgroundTaskTracker::default();
        tracker.spawn(async {
            tokio::time::sleep(Duration::from_secs(5)).await;
        });

        assert!(!tracker.wait_for_idle(Duration::from_millis(30)).await);
        assert_eq!(tracker.active_count(), 1);
    }
}
