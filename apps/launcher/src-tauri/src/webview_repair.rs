//! WebView2 missing or damaged: the launcher installs it, asking first (WIN-SHELL).
//!
//! Tauri looks for WebView2 once, when the app is built, and without it shows an English box for
//! every window it makes and gives up (2.2.17: "Could not find the webview runtime"). So
//! [`preflight`] looks first, before Tauri starts: WebView2 there, or back within a few seconds
//! (an update of it swaps its folder), or the player is asked and the launcher installs it
//! (`pl_desktop::webview_repair`: Microsoft's bootstrapper, run only with Microsoft's signature on
//! it) and starts as usual. A window WebView2 still refuses later comes to [`after_refusal`]
//! (`main_window`). Everything here runs before tao's event loop: none of its waits or dialogs can
//! let a message re-enter it.

use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use pl_desktop::webview_error::{Trouble, trouble};
use pl_desktop::webview_repair::{self as repair, Failure};

use crate::native_dialog::{self, Worked, pages};

/// What happened before the window, counted once the recorder is open ([`report`]).
static NOTED: OnceLock<&'static str> = OnceLock::new();

/// A repair ran in this process: WebView2 refusing again after it is not offered the same repair.
static REPAIRED: AtomicBool = AtomicBool::new(false);

/// The bootstrapper ran in this process (test runs: WebView2 is "missing" only until then).
static INSTALL_RAN: AtomicBool = AtomicBool::new(false);

/// Whether WebView2 answers now.
fn present() -> bool {
    !missing_for_a_test() && tauri::webview_version().is_ok()
}

/// Before Tauri starts. True: WebView2 is there. False: it is not and the player closed the
/// dialog; the launcher ends.
pub fn preflight() -> bool {
    if present() {
        return true;
    }
    for wait in [Duration::from_secs(1), Duration::from_secs(2)] {
        std::thread::sleep(wait);
        if present() {
            tracing::info!("WebView2 came back");
            let _ = NOTED.set("webview.late");
            return true;
        }
    }
    tracing::warn!("WebView2 is missing");
    let Some(_one) = OneDialog::take() else {
        // Another start of this launcher is asking already: it opens the launcher once done.
        return false;
    };
    match offer(true) {
        Ok(()) => true,
        Err(outcome) => {
            crate::telemetry::start_refused(outcome);
            false
        }
    }
}

/// The main window could not be made even after a few tries (`main_window`, the error's text).
/// WebView2 missing or damaged is installed again, once; otherwise the player is told why. True:
/// try again. False: the player closed the dialog (its reason went to usage data); the launcher
/// ends.
pub fn after_refusal(text: &str) -> bool {
    let trouble = trouble(text);
    if trouble == Trouble::Missing && !REPAIRED.load(Ordering::Relaxed) {
        let Some(_one) = OneDialog::take() else {
            return false;
        };
        return match offer(false) {
            Ok(()) => true,
            Err(outcome) => {
                crate::telemetry::start_refused(outcome);
                false
            }
        };
    }
    if native_dialog::ask(&pages::refused(trouble)) {
        return true;
    }
    crate::telemetry::start_refused(&crate::main_window::outcome(text));
    false
}

/// Counts what happened before the window once the recorder is open (TELEMETRY).
pub fn report() {
    if let Some(category) = NOTED.get() {
        crate::telemetry::failed(category);
    }
}

/// Asks, then installs, showing a moving bar, and after a failure says why with "Tekrar Deneyin".
/// `there_counts`: WebView2 answering already is enough (before the start); after a refusal it
/// answers but does not work, so the bootstrapper runs anyway. Err: the player closed the dialog,
/// with the outcome's name for usage data.
fn offer(there_counts: bool) -> Result<(), &'static str> {
    if !native_dialog::ask(&pages::install()) {
        return Err("runtime_missing");
    }
    loop {
        if there_counts && present() {
            break;
        }
        let work = || std::panic::catch_unwind(install).unwrap_or(Err(Failure::Failed));
        let failure = match native_dialog::working(&pages::installing(), work) {
            Worked::Done(Ok(())) => break,
            Worked::Done(Err(failure)) => failure,
            Worked::Closed => return Err("install_closed"),
        };
        tracing::warn!(failure = failure.name(), "WebView2 was not installed");
        if !native_dialog::ask(&pages::not_installed(failure)) {
            return Err(failure.name());
        }
    }
    tracing::info!("WebView2 is installed");
    REPAIRED.store(true, Ordering::Relaxed);
    let _ = NOTED.set("webview.installed");
    Ok(())
}

/// One repair: the bootstrapper into a new folder of its own, checked, run, then WebView2 looked
/// for. The folder goes afterwards.
fn install() -> Result<(), Failure> {
    let disk = |error: std::io::Error| {
        if pl_net::is_disk_full(&error) {
            Failure::DiskFull
        } else {
            Failure::Failed
        }
    };
    let dir = repair::work_dir(&std::env::temp_dir()).map_err(disk)?;
    let file = dir.join(repair::BOOTSTRAPPER_FILE);
    let result = repair::repair(
        &file,
        fetch,
        repair::signed_by_microsoft,
        |file| {
            let ran = repair::run(file, &repair::BOOTSTRAPPER_ARGS, repair::INSTALL_TIMEOUT);
            tracing::info!(?ran, "WebView2's bootstrapper ran");
            INSTALL_RAN.store(true, Ordering::Relaxed);
            ran
        },
        present_soon,
    );
    if let Err(error) = std::fs::remove_dir_all(&dir) {
        tracing::debug!(%error, "the bootstrapper's folder stays");
    }
    result
}

fn fetch(file: &std::path::Path) -> Result<(), Failure> {
    let agent = format!(
        "ProjectsLauncher/{} (+https://projects.gg)",
        env!("CARGO_PKG_VERSION")
    );
    let http = pl_net::Http::new(pl_net::HttpConfig::new(agent)).map_err(|_| Failure::Failed)?;
    let result = tauri::async_runtime::block_on(repair::fetch(&http, &bootstrapper_url(), file));
    if let Err(failure) = result {
        tracing::warn!(
            failure = failure.name(),
            "WebView2's bootstrapper did not download"
        );
    }
    result
}

/// WebView2 registers itself as its install ends: a few looks over a few seconds.
fn present_soon() -> bool {
    for _ in 0..6 {
        if present() {
            return true;
        }
        std::thread::sleep(Duration::from_millis(500));
    }
    false
}

/// One repair dialog at a time for this launcher's identity: a second start while the first one
/// asks ends quietly (the first opens the launcher once done).
struct OneDialog(windows::Win32::Foundation::HANDLE);

impl OneDialog {
    fn take() -> Option<Self> {
        use windows::Win32::Foundation::{CloseHandle, WAIT_ABANDONED, WAIT_OBJECT_0};
        use windows::Win32::System::Threading::{CreateMutexW, WaitForSingleObject};
        use windows::core::HSTRING;

        let name = HSTRING::from(format!(
            "Local\\{}.webview2-repair",
            crate::identity::current().identifier
        ));
        // SAFETY: a named mutex of this session; its handle is closed when the guard goes.
        unsafe {
            let handle = CreateMutexW(None, false, &name).ok()?;
            let waited = WaitForSingleObject(handle, 0);
            if waited == WAIT_OBJECT_0 || waited == WAIT_ABANDONED {
                Some(Self(handle))
            } else {
                let _ = CloseHandle(handle);
                None
            }
        }
    }
}

impl Drop for OneDialog {
    fn drop(&mut self) {
        use windows::Win32::Foundation::CloseHandle;
        use windows::Win32::System::Threading::ReleaseMutex;

        // SAFETY: the mutex this guard owns, released once and closed once.
        unsafe {
            let _ = ReleaseMutex(self.0);
            let _ = CloseHandle(self.0);
        }
    }
}

/// Test runs (debug builds only): `PROJECTS_WEBVIEW_MISSING=1` has WebView2 missing until a
/// bootstrapper ran.
fn missing_for_a_test() -> bool {
    cfg!(debug_assertions)
        && !INSTALL_RAN.load(Ordering::Relaxed)
        && std::env::var("PROJECTS_WEBVIEW_MISSING").is_ok_and(|value| value.trim() == "1")
}

/// Microsoft's bootstrapper. Test runs (debug builds only): `PROJECTS_WEBVIEW_BOOTSTRAPPER=<url>`
/// fetches a stand-in from a server on this computer (`docs/tasks/win-shell.md`).
fn bootstrapper_url() -> String {
    if cfg!(debug_assertions)
        && let Ok(url) = std::env::var("PROJECTS_WEBVIEW_BOOTSTRAPPER")
    {
        return url;
    }
    repair::BOOTSTRAPPER_URL.to_owned()
}
