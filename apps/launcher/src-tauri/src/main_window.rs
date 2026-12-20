//! The main window, made by the launcher instead of by Tauri from `tauri.conf.json`
//! (WEBVIEW-RETRY, WIN-SHELL).
//!
//! WebView2 can refuse a window for a moment: its processes from the launcher that just closed
//! (an update's restart, a quick second start) still hold the profile, or a slow computer is out
//! of memory while it starts. Tauri makes its configured windows itself and panics on the first
//! refusal: the launcher was gone without a word. Here it is asked again a few times; when the
//! window still cannot be made, Windows tells the player why and offers to try again, and installs
//! WebView2 again when it is missing or damaged (`webview_repair`). The refusal's code goes with
//! the usage data either way ([`report`]).
//!
//! On Windows the window is made before the event loop runs (`lib.rs`), so these waits and
//! dialogs never run inside one of tao's events. Elsewhere it is made first thing in `setup`.

use std::sync::OnceLock;
use std::time::Duration;

use pl_desktop::webview_error::{Trouble, hresult, trouble};

/// The waits before each new try: WebView2's old processes are mostly gone within a second.
const WAITS: [Duration; 4] = [
    Duration::from_millis(300),
    Duration::from_millis(700),
    Duration::from_millis(1500),
    Duration::from_millis(3000),
];

/// The code of the first refusal, counted when the window was made after all.
static REFUSED: OnceLock<String> = OnceLock::new();

/// Makes the main window as `tauri.conf.json` describes it. On Windows it comes back only with
/// the window: when the player gives up, the launcher ends.
pub fn create(app: &tauri::App) -> tauri::Result<()> {
    let configs = app.config().app.windows.clone();
    for config in &configs {
        #[cfg(windows)]
        while let Err(error) = make(app, config) {
            if !crate::webview_repair::after_refusal(&error.to_string()) {
                std::process::exit(1);
            }
        }
        #[cfg(not(windows))]
        make(app, config)?;
    }
    Ok(())
}

/// One window, asked again a few times while WebView2 refuses it for a moment (about five
/// seconds in all).
fn make(app: &tauri::App, config: &tauri::utils::config::WindowConfig) -> tauri::Result<()> {
    let mut waits = WAITS.iter();
    loop {
        let made = refused_for_a_test().map_or_else(
            || {
                tauri::WebviewWindowBuilder::from_config(app.handle(), config)?
                    .build()
                    .map(drop)
            },
            Err,
        );
        let Err(error) = made else {
            return Ok(());
        };
        let text = error.to_string();
        let name = code_name(&text);
        let trouble = trouble(&text);
        let wait = waits.next().filter(|_| trouble.passes());
        tracing::warn!(%error, code = name, ?trouble, retry = wait.is_some(), "the window was refused");
        let _ = REFUSED.set(name);
        let Some(wait) = wait else {
            return Err(error);
        };
        std::thread::sleep(*wait);
    }
}

/// A refusal's name in usage data: WebView2's code (`8007139f`), `runtime_missing` for Tauri's
/// own check, or `unknown`.
fn code_name(text: &str) -> String {
    match hresult(text) {
        Some(code) => format!("{code:08x}"),
        None if trouble(text) == Trouble::Missing => "runtime_missing".to_owned(),
        None => "unknown".to_owned(),
    }
}

/// The crash note's word for a window the player gave up on (`webview2::<outcome>`).
#[cfg_attr(not(windows), allow(dead_code))]
pub fn outcome(text: &str) -> String {
    match code_name(text) {
        name if name == "runtime_missing" => name,
        name => format!("hresult_{name}"),
    }
}

/// Counts a refusal the window got past after all, once the recorder is open (TELEMETRY).
pub fn report() {
    if let Some(code) = REFUSED.get() {
        crate::telemetry::failed(&format!("window.{code}"));
    }
}

/// Test runs (debug builds only): `PROJECTS_WINDOW_REFUSALS=<n>` refuses the first n tries with
/// the code WebView2 gives while an old process holds the profile; `=decided` refuses the first
/// start's windows the way Tauri does when it found no WebView2 at build time (a start the
/// launcher made itself, `PROJECTS_RESTARTED_FROM`, gets its window).
fn refused_for_a_test() -> Option<tauri::Error> {
    use std::sync::atomic::{AtomicU32, Ordering};
    static DONE: AtomicU32 = AtomicU32::new(0);
    if !cfg!(debug_assertions) {
        return None;
    }
    let wanted = std::env::var("PROJECTS_WINDOW_REFUSALS").ok()?;
    if wanted.trim() == "decided" {
        return std::env::var_os("PROJECTS_RESTARTED_FROM")
            .is_none()
            .then(|| {
                tauri::Error::Io(std::io::Error::other(
                    "Could not find the webview runtime, make sure it is installed",
                ))
            });
    }
    let wanted: u32 = wanted.trim().parse().ok()?;
    (DONE.fetch_add(1, Ordering::Relaxed) < wanted).then(|| {
        tauri::Error::Io(std::io::Error::other(
            "failed to create webview: WebView2 error: WindowsError(Error { code: HRESULT(0x8007139F), message: \"test\" })",
        ))
    })
}
