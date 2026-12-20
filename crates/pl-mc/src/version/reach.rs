//! Reaching the servers a launch cannot do without (NET-OFFLINE): Mojang's official twin hosts, and
//! asking again, a bounded few times, a request that failed the network's way when nothing cached
//! can stand in for it.
//!
//! `piston-meta.mojang.com` and `launchermeta.mojang.com` serve the same metadata,
//! `piston-data.mojang.com` and `launcher.mojang.com` the same files, under the same paths
//! (checked 20 Dec 2026). A name that does not resolve or answer on a computer (a resolver that
//! fails for it, a filter, a hosts file) may still have its twin, and what comes is checked by the
//! hash Mojang's list gives, as always.

use std::future::Future;
use std::time::{Duration, Instant};

use crate::error::{Error, Result};

/// Mojang's hosts that serve the same paths.
const TWINS: [(&str, &str); 2] = [
    ("piston-meta.mojang.com", "launchermeta.mojang.com"),
    ("piston-data.mojang.com", "launcher.mojang.com"),
];

/// `url`, then the same address on its official twin host when it is on one of Mojang's.
pub(crate) fn mojang_urls(url: &str) -> Vec<String> {
    let mut urls = vec![url.to_owned()];
    for (one, other) in TWINS {
        for (from, to) in [(one, other), (other, one)] {
            if let Some(path) = url.strip_prefix(&format!("https://{from}/")) {
                urls.push(format!("https://{to}/{path}"));
                return urls;
            }
        }
    }
    urls
}

/// The waits before a request that matters is made again: a line that broke for a moment, a
/// resolver that missed once (NET-HEAL's manifest waits, for every such request since NET-OFFLINE).
/// Two more asks, seven seconds of waiting at most.
pub(crate) const PATIENT_WAITS: [Duration; 2] = [Duration::from_secs(2), Duration::from_secs(5)];

/// An ask that took this long to fail already waited (time-outs): it is not made again.
const SLOW_FAILURE: Duration = Duration::from_secs(20);

/// `ask`, made again after each of `waits` while it fails the network's way, fast.
pub(crate) async fn patiently<T, F, Fut>(waits: &[Duration], mut ask: F) -> Result<T>
where
    F: FnMut() -> Fut,
    Fut: Future<Output = Result<T>>,
{
    let started = Instant::now();
    match ask().await {
        Ok(value) => Ok(value),
        Err(error) => again(error, started.elapsed(), waits, ask).await,
    }
}

/// [`patiently`] after a first ask that failed with `error`, `took` long.
pub(crate) async fn again<T, F, Fut>(
    mut error: Error,
    mut took: Duration,
    waits: &[Duration],
    mut ask: F,
) -> Result<T>
where
    F: FnMut() -> Fut,
    Fut: Future<Output = Result<T>>,
{
    for wait in waits {
        if !worth_asking_again(&error, took) {
            break;
        }
        tracing::warn!(
            %error,
            wait_ms = wait.as_millis() as u64,
            "a request the launch needs failed; asking again"
        );
        tokio::time::sleep(*wait).await;
        let started = Instant::now();
        match ask().await {
            Ok(value) => return Ok(value),
            Err(next) => {
                error = next;
                took = started.elapsed();
            }
        }
    }
    Err(error)
}

/// A failure of the line itself (no connection, no answer, a broken transfer) that came quickly:
/// asking again may get through. An answer (a 404), a cancel or a long wait would not change.
fn worth_asking_again(error: &Error, took: Duration) -> bool {
    matches!(error, Error::Net(net) if net.is_network() && !net.is_cancelled())
        && took < SLOW_FAILURE
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicUsize, Ordering};

    use super::*;

    #[test]
    fn mojang_hosts_have_their_official_twins() {
        let twin = |url: &str| mojang_urls(url).get(1).cloned();
        assert_eq!(
            twin("https://piston-meta.mojang.com/mc/game/version_manifest_v2.json").as_deref(),
            Some("https://launchermeta.mojang.com/mc/game/version_manifest_v2.json")
        );
        assert_eq!(
            twin("https://launchermeta.mojang.com/v1/packages/2e78/26.4.1.json").as_deref(),
            Some("https://piston-meta.mojang.com/v1/packages/2e78/26.4.1.json")
        );
        assert_eq!(
            twin("https://piston-data.mojang.com/v1/objects/c51e/client.jar").as_deref(),
            Some("https://launcher.mojang.com/v1/objects/c51e/client.jar")
        );
        assert_eq!(
            mojang_urls("https://piston-meta.mojang.com/x")[0],
            "https://piston-meta.mojang.com/x",
            "the address given comes first"
        );
        for alone in [
            "https://libraries.minecraft.net/org/lwjgl/lwjgl/3.3.3/lwjgl-3.3.3.jar",
            "https://resources.download.minecraft.net/ab/abcdef",
            "http://piston-meta.mojang.com/mc/game/version_manifest_v2.json",
            "https://piston-meta.mojang.com.example.org/x",
            "https://meta.fabricmc.net/v2/versions/loader",
            "not an address",
        ] {
            assert_eq!(mojang_urls(alone), vec![alone.to_owned()], "{alone}");
        }
    }

    fn line_broke() -> Error {
        Error::Net(pl_net::NetError::Batch {
            failed: 1,
            total: 1,
            first: "connection closed".into(),
            offline: true,
            cause: "connect",
            origin: "mojang",
            reached: false,
        })
    }

    /// A request the launch cannot do without is asked again while the line fails fast, at most
    /// once per wait; an answer of the server's own (or anything else) is not.
    #[tokio::test]
    async fn asks_again_only_when_the_line_failed_fast() {
        let waits = [Duration::from_millis(5), Duration::from_millis(5)];
        let asked = AtomicUsize::new(0);
        let broken = patiently(&waits, || async {
            asked.fetch_add(1, Ordering::SeqCst);
            Err::<(), _>(line_broke())
        })
        .await;
        assert!(broken.unwrap_err().is_offline());
        assert_eq!(
            asked.load(Ordering::SeqCst),
            3,
            "the first ask and one per wait"
        );

        let asked = AtomicUsize::new(0);
        let second = patiently(&waits, || async {
            match asked.fetch_add(1, Ordering::SeqCst) {
                0 => Err(line_broke()),
                n => Ok(n),
            }
        })
        .await;
        assert_eq!(second.unwrap(), 1);

        let asked = AtomicUsize::new(0);
        let invalid = patiently(&waits, || async {
            asked.fetch_add(1, Ordering::SeqCst);
            Err::<(), _>(Error::Invalid("bad".into()))
        })
        .await;
        assert!(matches!(invalid, Err(Error::Invalid(_))));
        assert_eq!(asked.load(Ordering::SeqCst), 1);

        // A failure that already waited out its time-outs is not asked again.
        let asked = AtomicUsize::new(0);
        let slow = again(line_broke(), Duration::from_secs(40), &waits, || async {
            asked.fetch_add(1, Ordering::SeqCst);
            Ok(())
        })
        .await;
        assert!(slow.is_err());
        assert_eq!(asked.load(Ordering::SeqCst), 0);
    }
}
