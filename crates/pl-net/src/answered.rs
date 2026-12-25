//! When each server last answered this process (NET-HEAL). A download or a request that fails on
//! the way (no connection, a timeout, a dropped transfer) when the same server answered a moment
//! before is a connection that broke: the launcher says so and a batch of downloads waits for that
//! server to come back. A server that never answered (a filtered address, a blocked host) is not
//! waited for, and its failure is not told as a dropped connection: the troubleshooter's way
//! ([`url_answered_within`]).

use std::collections::HashMap;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};

use parking_lot::Mutex;

/// How long ago a server's answer still says "this server is there".
pub const RECENT: Duration = Duration::from_secs(120);

/// Servers kept at most (the launcher talks to a handful; the oldest goes first).
const KEPT: usize = 64;

/// The process's own clock (monotonic: a changed system time moves nothing).
static START: OnceLock<Instant> = OnceLock::new();

/// Each server's last answer: milliseconds after [`START`], plus one.
static LAST: OnceLock<Mutex<HashMap<String, u64>>> = OnceLock::new();

/// When anything last came from any server, an answer or a download's bytes, counted as in
/// [`LAST`].
static HEARD: AtomicU64 = AtomicU64::new(0);

fn now_ms() -> u64 {
    let start = *START.get_or_init(Instant::now);
    u64::try_from(start.elapsed().as_millis()).unwrap_or(u64::MAX - 1) + 1
}

/// The server of `url` as answers are counted: its host and port
/// (`resources.download.minecraft.net:443`).
pub(crate) fn server_of(url: &str) -> Option<String> {
    let url = url::Url::parse(url).ok()?;
    let host = url.host_str()?.to_ascii_lowercase();
    Some(match url.port_or_known_default() {
        Some(port) => format!("{host}:{port}"),
        None => host,
    })
}

/// The server of `url` answered: any status (a 404 comes over a working connection too).
pub(crate) fn note(url: &str) {
    heard();
    let Some(server) = server_of(url) else {
        return;
    };
    let now = now_ms();
    let mut last = LAST.get_or_init(Default::default).lock();
    if last.len() >= KEPT
        && !last.contains_key(&server)
        && let Some(oldest) = last
            .iter()
            .min_by_key(|(_, at)| **at)
            .map(|(server, _)| server.clone())
    {
        last.remove(&oldest);
    }
    let at = last.entry(server).or_insert(0);
    *at = (*at).max(now);
}

/// Bytes came from a server: the line works, however slowly (one large file brings no new answer
/// for minutes).
pub(crate) fn heard() {
    HEARD.fetch_max(now_ms(), Ordering::Relaxed);
}

/// Whether anything came from any server within `window`.
pub(crate) fn heard_within(window: Duration) -> bool {
    since(HEARD.load(Ordering::Relaxed), now_ms(), window)
}

/// Whether the server of `url` answered this process within `window`.
pub fn url_answered_within(url: &str, window: Duration) -> bool {
    let Some(server) = server_of(url) else {
        return false;
    };
    let last = LAST
        .get()
        .and_then(|last| last.lock().get(&server).copied())
        .unwrap_or(0);
    since(last, now_ms(), window)
}

/// Whether any server answered this process within `window`: the network is there, so a batch
/// gives a server that has not answered yet (one first asked while the line hiccups) its time, and
/// a server that does not answer is out of reach on its own, not the internet gone (NET-OFFLINE).
pub fn any_answered_within(window: Duration) -> bool {
    let last = LAST
        .get()
        .and_then(|last| last.lock().values().copied().max())
        .unwrap_or(0);
    since(last, now_ms(), window)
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
    fn servers_are_host_and_port() {
        assert_eq!(
            server_of("https://Resources.Download.Minecraft.net/ab/abcdef").as_deref(),
            Some("resources.download.minecraft.net:443")
        );
        assert_eq!(
            server_of("http://127.0.0.1:8787/v1/").as_deref(),
            Some("127.0.0.1:8787")
        );
        assert_eq!(server_of("not an address"), None);
    }

    /// An answer counts for its own server only: another server (here another port) that never
    /// answered is not "reached".
    #[test]
    fn an_answer_counts_for_its_own_server_only() {
        let window = Duration::from_secs(5);
        note("http://127.0.0.1:1/answered");
        assert!(any_answered_within(window));
        assert!(url_answered_within("http://127.0.0.1:1/other-file", window));
        assert!(!url_answered_within("http://127.0.0.1:2/never", window));
        assert!(!url_answered_within("not an address", window));
    }
}
