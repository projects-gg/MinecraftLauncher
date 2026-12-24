//! A request made ahead of who needs its answer (LAUNCH-2220): the launcher asks for a list just
//! before the player presses OYNA, and the launch takes the answer. One that failed is not made
//! again at once, and one that stalls never holds the launch up: it waits a moment for it, then
//! stops it, and whatever the request held is free for the launch's own.

use std::time::Duration;

use parking_lot::Mutex;
use tokio::time::Instant;

use crate::CancellationToken;

/// One such request: at most one is on its way.
#[derive(Default)]
pub struct Early {
    /// Held while the request is on its way.
    asking: tokio::sync::Mutex<()>,
    /// Stops the one on its way.
    stop: Mutex<CancellationToken>,
    /// When it was last made, whatever came of it.
    tried: Mutex<Option<Instant>>,
}

impl Early {
    /// Makes the request, unless one is on its way or was made less than `again` ago. `None` when
    /// it was not made or [`Self::join`] stopped it.
    pub async fn ask<T>(&self, again: Duration, request: impl Future<Output = T>) -> Option<T> {
        let _asking = self.asking.try_lock().ok()?;
        {
            let mut tried = self.tried.lock();
            if tried.is_some_and(|at| at.elapsed() < again) {
                return None;
            }
            *tried = Some(Instant::now());
        }
        let stop = CancellationToken::new();
        *self.stop.lock() = stop.clone();
        // The request is dropped, with all it holds, before `_asking` is.
        tokio::select! {
            biased;
            () = stop.cancelled() => None,
            answer = request => Some(answer),
        }
    }

    /// Waits up to `patience` for the request on its way, then stops it and waits until it let go
    /// of what it held. False when it had to be stopped.
    pub async fn join(&self, patience: Duration) -> bool {
        if tokio::time::timeout(patience, self.asking.lock())
            .await
            .is_ok()
        {
            return true;
        }
        self.stop.lock().cancel();
        drop(self.asking.lock().await);
        false
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use super::*;

    const AGAIN: Duration = Duration::from_secs(60);
    const PATIENCE: Duration = Duration::from_millis(500);

    #[tokio::test(start_paused = true)]
    async fn an_attempt_counts_whatever_came_of_it() {
        let early = Early::default();
        let failed: Option<Result<(), ()>> = early.ask(AGAIN, async { Err(()) }).await;
        assert_eq!(failed, Some(Err(())));
        tokio::time::advance(AGAIN - Duration::from_secs(1)).await;
        assert_eq!(early.ask(AGAIN, async { 1 }).await, None);
        tokio::time::advance(Duration::from_secs(1)).await;
        assert_eq!(early.ask(AGAIN, async { 2 }).await, Some(2));
    }

    #[tokio::test(start_paused = true)]
    async fn an_answer_on_its_way_is_waited_for_and_a_stalled_one_is_stopped() {
        let early = Arc::new(Early::default());
        // Nothing on its way: no wait.
        let start = Instant::now();
        assert!(early.join(PATIENCE).await);
        assert_eq!(start.elapsed(), Duration::ZERO);

        let ask = |takes: Duration| {
            let early = Arc::clone(&early);
            tokio::spawn(async move {
                early
                    .ask(Duration::ZERO, tokio::time::sleep(takes))
                    .await
                    .is_some()
            })
        };
        let quick = ask(Duration::from_millis(200));
        tokio::task::yield_now().await;
        let start = Instant::now();
        assert!(early.join(PATIENCE).await);
        assert_eq!(start.elapsed(), Duration::from_millis(200));
        assert!(quick.await.unwrap());

        let stalled = ask(Duration::from_secs(8));
        tokio::task::yield_now().await;
        // Another moment meanwhile does not line up behind it.
        assert_eq!(early.ask(Duration::ZERO, async {}).await, None);
        let start = Instant::now();
        assert!(!early.join(PATIENCE).await);
        assert_eq!(start.elapsed(), PATIENCE);
        assert!(!stalled.await.unwrap());
        // The next one runs as ever.
        assert!(ask(Duration::ZERO).await.unwrap());
    }
}
