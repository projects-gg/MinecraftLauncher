//! When a server last answered this process (NET-HEAL). A download or a request that fails on the
//! way (no connection, a timeout, a dropped transfer) a moment after some server answered is a
//! connection that broke or a server out of reach, not a computer without internet: the launcher
//! tells the player which ([`answered_within`]) and a batch of downloads waits for it to come back
//! instead of giving up at once.

use std::sync::OnceLock;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};

/// The process's own clock for [`LAST`] (monotonic: a changed system time moves nothing).
static START: OnceLock<Instant> = OnceLock::new();

/// Milliseconds after [`START`] at the last answer, plus one (0: no server answered yet).
static LAST: AtomicU64 = AtomicU64::new(0);

fn now_ms() -> u64 {
    let start = *START.get_or_init(Instant::now);
    u64::try_from(start.elapsed().as_millis()).unwrap_or(u64::MAX - 1) + 1
}

/// How long ago a server's answer still says "the network is there".
pub const RECENT: Duration = Duration::from_secs(120);

/// A server answered: any status (a 404 comes over a working connection too).
pub(crate) fn note() {
    LAST.fetch_max(now_ms(), Ordering::Relaxed);
}

/// Whether some server answered this process within `window`.
pub fn answered_within(window: Duration) -> bool {
    since(LAST.load(Ordering::Relaxed), now_ms(), window)
}

/// `last` (0: never) is within `window` of `now` (both [`now_ms`] values).
fn since(last: u64, now: u64, window: Duration) -> bool {
    last != 0 && now.saturating_sub(last) <= u64::try_from(window.as_millis()).unwrap_or(u64::MAX)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_answer_counts_for_its_window_only() {
        let minute = Duration::from_secs(60);
        assert!(!since(0, 5_000, minute), "no answer yet");
        assert!(since(1_000, 1_000, minute));
        assert!(since(1_000, 61_000, minute));
        assert!(!since(1_000, 61_001, minute));
        // A clock read before the answer was stored (another thread) is not "long ago".
        assert!(since(2_000, 1_500, minute));
    }

    #[test]
    fn noting_an_answer_is_seen_at_once() {
        note();
        assert!(answered_within(Duration::from_secs(5)));
    }
}
