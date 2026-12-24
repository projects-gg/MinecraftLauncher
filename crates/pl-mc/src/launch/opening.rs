//! The game goes first while it opens (`features.openFirst`, LAUNCH-2220): on a busy Windows machine
//! a game at normal priority shares the processor with everything else for the whole start. It is
//! started above normal and handed back to normal once it has opened. Nothing raised stays raised:
//! a time limit ends it when no window came, and a launcher that quits first hands it back as it
//! leaves ([`super::GameProcess::hand_back`]; its note says so when that failed, and the next
//! launcher does it). A class the player set is left alone: only a game this launcher raised, and
//! that is still above normal, is changed.
#![cfg_attr(not(windows), allow(dead_code, unused_imports))]

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

/// The title screen comes this long after the window at the latest on most machines: resources and
/// sounds are still being loaded behind the loading screen.
const AFTER_WINDOW: Duration = Duration::from_secs(20);
/// Without a window the game is handed back this long after its start.
const LIMIT: Duration = Duration::from_secs(180);

/// When the raised class ends, `elapsed` after the start with the window shown at `shown`.
fn over(elapsed: Duration, shown: Option<Duration>) -> bool {
    elapsed >= LIMIT || shown.is_some_and(|at| elapsed >= at + AFTER_WINDOW)
}

#[cfg(windows)]
mod class {
    use std::os::windows::io::{AsRawHandle, BorrowedHandle, OwnedHandle};

    use windows_sys::Win32::System::Threading::{
        ABOVE_NORMAL_PRIORITY_CLASS, GetPriorityClass, NORMAL_PRIORITY_CLASS, OpenProcess,
        PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_SET_INFORMATION, SetPriorityClass,
    };

    /// Added to the game's creation flags.
    pub const RAISED: u32 = ABOVE_NORMAL_PRIORITY_CLASS;

    /// The game's own handle: its process id cannot come to mean another process while it is held.
    pub struct Raised(OwnedHandle);

    impl Raised {
        pub fn of(child: &tokio::process::Child) -> Option<Self> {
            let raw = child.raw_handle()?;
            // SAFETY: the child is borrowed, so its handle stays open for this call, and what is
            // kept is a duplicate of its own.
            let handle = unsafe { BorrowedHandle::borrow_raw(raw) };
            handle.try_clone_to_owned().ok().map(Self)
        }

        pub fn open(pid: u32) -> Option<Self> {
            use std::os::windows::io::FromRawHandle;
            // SAFETY: plain call; a null answer is no handle, any other is owned from here on.
            let raw = unsafe {
                OpenProcess(
                    PROCESS_QUERY_LIMITED_INFORMATION | PROCESS_SET_INFORMATION,
                    0,
                    pid,
                )
            };
            // SAFETY: as above.
            (!raw.is_null()).then(|| Self(unsafe { OwnedHandle::from_raw_handle(raw) }))
        }

        /// Whether the class is the raised one.
        pub fn is_raised(&self) -> bool {
            // SAFETY: the handle is open while `self` lives; the call takes nothing else.
            unsafe { GetPriorityClass(self.0.as_raw_handle()) == ABOVE_NORMAL_PRIORITY_CLASS }
        }

        /// Back to normal when the class is still the raised one; whether it was.
        pub fn hand_back(&self) -> bool {
            // SAFETY: as above.
            self.is_raised()
                && unsafe { SetPriorityClass(self.0.as_raw_handle(), NORMAL_PRIORITY_CLASS) != 0 }
        }
    }
}

#[cfg(windows)]
pub(super) use class::RAISED;

/// Watches a game started with [`RAISED`] and hands it back; `raised` is true until then. `shown`
/// tells when the window came (since the start), `ended` when the game is gone.
#[cfg(windows)]
pub(super) fn watch(
    child: &tokio::process::Child,
    raised: Arc<AtomicBool>,
    shown: impl Fn() -> Option<Duration> + Send + 'static,
    ended: impl Fn() -> bool + Send + 'static,
) {
    raised.store(true, Ordering::SeqCst);
    let Some(game) = class::Raised::of(child) else {
        return;
    };
    let started = tokio::time::Instant::now();
    tokio::spawn(async move {
        while !over(started.elapsed(), shown()) {
            if ended() {
                return;
            }
            tokio::time::sleep(Duration::from_secs(1)).await;
        }
        if game.hand_back() {
            tracing::debug!(
                after_ms = started.elapsed().as_millis() as u64,
                "the game opened, back to normal priority"
            );
        }
        raised.store(false, Ordering::SeqCst);
    });
}

/// A raised game whose launcher leaves (or left) before it opened goes back to normal now. Whether
/// it is still raised after that.
#[cfg(windows)]
pub fn hand_back(pid: u32) -> bool {
    let Some(game) = class::Raised::open(pid) else {
        return true;
    };
    if game.hand_back() {
        tracing::info!(pid, "a game left while opening is back to normal priority");
        return false;
    }
    game.is_raised()
}

/// Nothing is raised on other systems.
#[cfg(not(windows))]
pub fn hand_back(_pid: u32) -> bool {
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_raised_game_is_always_handed_back() {
        let secs = Duration::from_secs;
        assert!(!over(secs(0), None));
        assert!(!over(secs(179), None));
        assert!(over(secs(180), None));
        assert!(!over(secs(39), Some(secs(20))));
        assert!(over(secs(40), Some(secs(20))));
        // A window that came late does not go past the limit.
        assert!(over(secs(180), Some(secs(175))));
    }

    #[cfg(windows)]
    #[tokio::test]
    async fn only_a_class_still_raised_is_put_back() {
        let start = |flags: u32| {
            tokio::process::Command::new("cmd")
                .args(["/c", "ping -n 30 127.0.0.1 >nul"])
                .creation_flags(crate::java::detect::CREATE_NO_WINDOW | flags)
                .kill_on_drop(true)
                .spawn()
                .unwrap()
        };
        let raised = start(RAISED);
        let handle = class::Raised::of(&raised).unwrap();
        assert!(handle.hand_back());
        assert!(!handle.hand_back());
        // One the player (or this machine) set otherwise stays as it is.
        const IDLE: u32 = 0x40;
        let idle = start(IDLE);
        assert!(!class::Raised::open(idle.id().unwrap()).unwrap().hand_back());
        assert!(!hand_back(idle.id().unwrap()));
        // What a launcher that leaves does, by the game's process id.
        let left = start(RAISED);
        let pid = left.id().unwrap();
        assert!(class::Raised::open(pid).unwrap().is_raised());
        assert!(!hand_back(pid));
        assert!(!class::Raised::open(pid).unwrap().is_raised());
    }
}
