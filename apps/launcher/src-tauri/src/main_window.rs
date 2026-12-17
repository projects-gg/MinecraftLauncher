//! The main window, made in `setup` instead of by Tauri from `tauri.conf.json` (WEBVIEW-RETRY).
//!
//! WebView2 can refuse a window for a moment: its processes from the launcher that just closed
//! (an update's restart, a quick second start) still hold the profile, or a slow computer is out
//! of memory while it starts. Tauri makes its configured windows itself and panics on the first
//! refusal: the launcher was gone without a word. Here it is asked again a few times, and when
//! the window still cannot be made the player is told. The failure's code goes with the usage
//! data either way ([`report`]).

use std::sync::OnceLock;
use std::time::Duration;

use pl_desktop::webview_error::{hresult, runtime_missing};

/// The waits before each new try: WebView2's old processes are mostly gone within a second.
const WAITS: [Duration; 4] = [
    Duration::from_millis(300),
    Duration::from_millis(700),
    Duration::from_millis(1500),
    Duration::from_millis(3000),
];

/// The code of a refusal a later try got past.
static REFUSED: OnceLock<String> = OnceLock::new();

/// Makes the main window as `tauri.conf.json` describes it. Comes back only with the window.
pub fn create(app: &tauri::App) -> tauri::Result<()> {
    let configs = app.config().app.windows.clone();
    for config in &configs {
        let mut waits = WAITS.iter();
        loop {
            let made = refused_for_a_test().map_or_else(
                || tauri::WebviewWindowBuilder::from_config(app.handle(), config)?.build(),
                Err,
            );
            let Err(error) = made else {
                break;
            };
            let code = hresult(&error.to_string());
            let name = code.map_or_else(|| "unknown".to_owned(), |code| format!("{code:08x}"));
            let wait = waits.next().filter(|_| !runtime_missing(code));
            tracing::warn!(%error, code = name, retry = wait.is_some(), "the window was refused");
            let Some(wait) = wait else {
                if cfg!(windows) {
                    give_up(code, &name);
                }
                return Err(error);
            };
            let _ = REFUSED.set(name);
            std::thread::sleep(*wait);
        }
    }
    Ok(())
}

/// Counts a refusal a later try got past, once the recorder is open (TELEMETRY).
pub fn report() {
    if let Some(code) = REFUSED.get() {
        crate::telemetry::failed(&format!("window.{code}"));
    }
}

/// Tells the player and ends the launcher: without its window there is nothing to go on with.
fn give_up(code: Option<u32>, name: &str) -> ! {
    crate::telemetry::window_failed(name);
    let text = if runtime_missing(code) {
        pl_lang::pick(
            "Microsoft Edge WebView2 bu bilgisayarda bulunamadı. Launcher'ı yeniden kurun, kurulum onu da yükler.",
            "Microsoft Edge WebView2 was not found on this computer. Install the launcher again: its setup brings it along.",
        )
    } else {
        pl_lang::pick(
            "Launcher penceresi açılamadı. Bilgisayarınızı yeniden başlatıp tekrar deneyin.",
            "The launcher's window could not be opened. Restart your computer and try again.",
        )
    };
    show(text);
    std::process::exit(1);
}

#[cfg(windows)]
fn show(text: &str) {
    use windows::Win32::UI::WindowsAndMessaging::{MB_ICONERROR, MB_OK, MessageBoxW};
    use windows::core::HSTRING;

    // SAFETY: both strings live through the call, and the box has no owner window.
    unsafe {
        MessageBoxW(
            None,
            &HSTRING::from(text),
            &HSTRING::from("Projects Launcher"),
            MB_OK | MB_ICONERROR,
        );
    }
}

#[cfg(not(windows))]
fn show(text: &str) {
    eprintln!("Projects Launcher: {text}");
}

/// Test runs (debug builds only): `PROJECTS_WINDOW_REFUSALS=<n>` refuses the first n tries with
/// the code WebView2 gives while an old process holds the profile.
fn refused_for_a_test() -> Option<tauri::Error> {
    use std::sync::atomic::{AtomicU32, Ordering};
    static DONE: AtomicU32 = AtomicU32::new(0);
    if !cfg!(debug_assertions) {
        return None;
    }
    let wanted: u32 = std::env::var("PROJECTS_WINDOW_REFUSALS")
        .ok()?
        .parse()
        .ok()?;
    (DONE.fetch_add(1, Ordering::Relaxed) < wanted).then(|| {
        tauri::Error::Io(std::io::Error::other(
            "failed to create webview: WebView2 error: WindowsError(Error { code: HRESULT(0x8007139F), message: \"test\" })",
        ))
    })
}
