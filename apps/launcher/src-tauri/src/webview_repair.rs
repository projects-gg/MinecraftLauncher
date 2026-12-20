//! WebView2 missing or damaged: the launcher installs it, asking first (WIN-SHELL).
//!
//! Tauri looks for WebView2 once, when the app is built, and without it shows an English box for
//! every window it makes and gives up (2.2.17: "Could not find the webview runtime"). So
//! [`preflight`] looks first, before Tauri starts: WebView2 there, or back within a few seconds
//! (an update of it swaps its folder), or the player is asked and the launcher installs it
//! (`pl_desktop::webview_repair`: Microsoft's bootstrapper, run only with Microsoft's signature on
//! it) and starts as usual. A window WebView2 still refuses later comes to [`after_refusal`]
//! (`main_window`); when Tauri itself found none at build time, only a new start can use one, so
//! the launcher starts again ([`restart`]). Everything here runs before tao's event loop: none of
//! its waits or dialogs can let a message re-enter it.

use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use pl_desktop::webview_error::{Trouble, found_none_at_build, trouble};
use pl_desktop::webview_repair::{self as repair, Failure, Ran};

use crate::native_dialog::{self, Worked, pages};

/// What happened before the window, counted once the recorder is open ([`report`]).
static NOTED: OnceLock<&'static str> = OnceLock::new();

/// A repair ran in this process: WebView2 refusing again after it is not offered the same repair.
static REPAIRED: AtomicBool = AtomicBool::new(false);

/// The bootstrapper ran in this process (test runs: WebView2 is "missing" only until then).
static INSTALL_RAN: AtomicBool = AtomicBool::new(false);

/// Set for a launcher [`restart`] starts: the process id of the one before it.
const RESTARTED_FROM: &str = "PROJECTS_RESTARTED_FROM";

/// WebView2's version, when it answers.
fn version() -> Option<String> {
    if missing_for_a_test() {
        return None;
    }
    tauri::webview_version().ok()
}

/// Whether WebView2 answers now.
fn present() -> bool {
    version().is_some()
}

/// Before Tauri starts. True: WebView2 is there. False: it is not and the player closed the
/// dialog; the launcher ends.
pub fn preflight() -> bool {
    wait_for_previous();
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
    match offer(None) {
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
        // Tauri decided at build time that there was none: a WebView2 there now (back after an
        // update, or installed below) serves a new start only.
        let decided = found_none_at_build(text);
        if decided && present() {
            restart();
        }
        let Some(_one) = OneDialog::take() else {
            return false;
        };
        // Damaged files answer with a version already: then the run has to tell (`repaired`).
        let before = if decided { None } else { version() };
        match offer(before) {
            Ok(()) if decided => restart(),
            Ok(()) => return true,
            Err(outcome) => {
                crate::telemetry::start_refused(outcome);
                return false;
            }
        }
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
/// `before`: WebView2's version when it answers but does not work; `None` when it is missing,
/// and then it answering is enough. Err: the player closed the dialog, with the outcome's name for
/// usage data.
fn offer(before: Option<String>) -> Result<(), &'static str> {
    if !native_dialog::ask(&pages::install()) {
        return Err("runtime_missing");
    }
    loop {
        if before.is_none() && present() {
            break;
        }
        let before = before.clone();
        let work = move || {
            std::panic::catch_unwind(move || install(before.as_deref()))
                .unwrap_or(Err(Failure::Failed))
        };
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

/// One repair: the bootstrapper into a new folder of its own, checked and held unchanged while it
/// runs, then WebView2 looked for. The folder goes afterwards.
fn install(before: Option<&str>) -> Result<(), Failure> {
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
        repair::open_if_microsofts,
        |file| {
            let ran = repair::run(file, &repair::BOOTSTRAPPER_ARGS, repair::INSTALL_TIMEOUT);
            tracing::info!(?ran, "WebView2's bootstrapper ran");
            INSTALL_RAN.store(true, Ordering::Relaxed);
            ran
        },
        |ran| repaired_soon(before, ran),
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
fn repaired_soon(before: Option<&str>, ran: Ran) -> bool {
    for _ in 0..6 {
        if repair::repaired(before, version().as_deref(), ran) {
            return true;
        }
        std::thread::sleep(Duration::from_millis(500));
    }
    false
}

/// Starts the launcher again and ends this one: Tauri looks for WebView2 only when it is built.
/// The new start waits for this one to be gone ([`wait_for_previous`]), or it would find this one
/// still running and hand itself over to it. Comes back only when Windows would not start it.
fn restart() {
    let started = std::env::current_exe().and_then(|exe| {
        std::process::Command::new(exe)
            .args(std::env::args_os().skip(1))
            .env(RESTARTED_FROM, std::process::id().to_string())
            .spawn()
    });
    match started {
        Ok(_) => {
            tracing::info!("the launcher starts again to use WebView2");
            std::process::exit(0);
        }
        Err(error) => tracing::warn!(%error, "the launcher could not start again"),
    }
}

/// A start [`restart`] made waits for the launcher before it to end, at most ten seconds.
fn wait_for_previous() {
    use windows::Win32::Foundation::CloseHandle;
    use windows::Win32::System::Threading::{
        OpenProcess, PROCESS_SYNCHRONIZE, WaitForSingleObject,
    };

    let Some(id) = std::env::var(RESTARTED_FROM)
        .ok()
        .and_then(|id| id.trim().parse::<u32>().ok())
    else {
        return;
    };
    // SAFETY: a handle of that process, only waited on, then closed.
    unsafe {
        if let Ok(process) = OpenProcess(PROCESS_SYNCHRONIZE, false, id) {
            WaitForSingleObject(process, 10_000);
            let _ = CloseHandle(process);
        }
    }
}

/// One repair dialog at a time for this launcher's identity: a second start while the first one
/// asks ends quietly (the first opens the launcher once done). When Windows makes no mutex, the
/// repair goes on unguarded.
struct OneDialog(Option<windows::Win32::Foundation::HANDLE>);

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
            let Ok(handle) = CreateMutexW(None, false, &name) else {
                return Some(Self(None));
            };
            let waited = WaitForSingleObject(handle, 0);
            if waited == WAIT_OBJECT_0 || waited == WAIT_ABANDONED {
                Some(Self(Some(handle)))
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

        let Some(handle) = self.0 else {
            return;
        };
        // SAFETY: the mutex this guard owns, released once and closed once.
        unsafe {
            let _ = ReleaseMutex(handle);
            let _ = CloseHandle(handle);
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
