//! Windows' own dialogs for what must be said without the launcher's page (WIN-SHELL): WebView2
//! missing or refusing the window, a start that cannot go on. Task dialogs with the launcher's
//! words on their buttons; elsewhere the text goes to the terminal and the log.
//!
//! Shown only outside tao's event handler where it can be helped (before the event loop runs): a
//! dialog's own message loop inside an event is how messages re-enter tao (`pl_desktop::session_end`).

/// One dialog's words.
#[cfg_attr(not(windows), allow(dead_code))]
pub struct Page {
    /// The heading, in Title Case.
    pub heading: &'static str,
    /// One or two short sentences.
    pub text: &'static str,
    /// The button that acts ("Kurun", "Tekrar Deneyin"). Without it the dialog only closes.
    pub action: Option<&'static str>,
    pub icon: Icon,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(not(windows), allow(dead_code))]
pub enum Icon {
    Warning,
    Error,
    None,
}

/// What came of work done behind a dialog.
#[cfg(windows)]
pub enum Worked<T> {
    Done(T),
    /// The player closed the dialog first. The work goes on unseen until the process ends.
    Closed,
}

/// Shows `page` and waits. True when the player chose its action.
pub fn ask(page: &Page) -> bool {
    #[cfg(windows)]
    {
        win::ask(page)
    }
    #[cfg(not(windows))]
    {
        eprintln!("Projects Launcher: {} {}", page.heading, page.text);
        false
    }
}

/// Shows `page` with a moving bar while `work` runs on a thread of its own. The dialog closes by
/// itself when the work is done.
#[cfg(windows)]
pub fn working<T: Send + 'static>(
    page: &Page,
    work: impl FnOnce() -> T + Send + 'static,
) -> Worked<T> {
    win::working(page, work)
}

/// The words of every native dialog, Turkish and English (`pl_lang::pick`). Short, in "siz", one
/// idea per sentence, titles and buttons in Title Case, no codes (`docs/design.md` §7).
pub mod pages {
    #[cfg(windows)]
    use pl_desktop::webview_error::Trouble;
    #[cfg(windows)]
    use pl_desktop::webview_repair::Failure;
    use pl_lang::pick;

    use super::{Icon, Page};

    #[cfg(windows)]
    fn try_again() -> Option<&'static str> {
        Some(pick("Tekrar Deneyin", "Try Again"))
    }

    fn restart() -> &'static str {
        pick(
            "Bilgisayarınızı yeniden başlatıp tekrar deneyin.",
            "Restart your computer and try again.",
        )
    }

    /// Under a "Tekrar Deneyin" button: that first, the restart if it does not help.
    #[cfg(windows)]
    fn again_then_restart() -> &'static str {
        pick(
            "Tekrar deneyin, olmazsa bilgisayarınızı yeniden başlatın.",
            "Try again. If that doesn't work, restart your computer.",
        )
    }

    fn disk_full(action: Option<&'static str>) -> Page {
        Page {
            heading: pick("Diskte Yer Kalmadı", "The Disk Is Full"),
            text: pick(
                "Biraz yer açıp tekrar deneyin.",
                "Free up some space and try again.",
            ),
            action,
            icon: Icon::Error,
        }
    }

    /// WebView2 is missing or damaged: the one button installs it.
    #[cfg(windows)]
    pub fn install() -> Page {
        Page {
            heading: pick("Launcher Açılamıyor", "The Launcher Can't Start"),
            text: pick(
                "Açılması için Microsoft Edge WebView2 gerekiyor.",
                "It needs Microsoft Edge WebView2.",
            ),
            action: Some(pick("WebView2'yi Kurun", "Install WebView2")),
            icon: Icon::Warning,
        }
    }

    /// While the bootstrapper downloads and installs.
    #[cfg(windows)]
    pub fn installing() -> Page {
        Page {
            heading: pick("WebView2 Kuruluyor", "Installing WebView2"),
            text: pick(
                "Bu birkaç dakika sürebilir.",
                "This can take a few minutes.",
            ),
            action: None,
            icon: Icon::None,
        }
    }

    /// The install did not bring WebView2.
    #[cfg(windows)]
    pub fn not_installed(failure: Failure) -> Page {
        match failure {
            Failure::Offline => Page {
                heading: pick("İnternet Bağlantısı Yok", "No Internet Connection"),
                text: pick(
                    "İnternete bağlanıp tekrar deneyin.",
                    "Connect to the internet and try again.",
                ),
                action: try_again(),
                icon: Icon::Error,
            },
            Failure::DiskFull => disk_full(try_again()),
            // Something other than Microsoft's file came back: mostly a network's sign-in page.
            Failure::Untrusted => Page {
                heading: pick("WebView2 Kurulamadı", "WebView2 Couldn't Be Installed"),
                text: pick(
                    "İnternet bağlantınızı kontrol edip tekrar deneyin.",
                    "Check your internet connection and try again.",
                ),
                action: try_again(),
                icon: Icon::Error,
            },
            Failure::Failed => Page {
                heading: pick("WebView2 Kurulamadı", "WebView2 Couldn't Be Installed"),
                text: again_then_restart(),
                action: try_again(),
                icon: Icon::Error,
            },
        }
    }

    /// The window could not be made, even after a few tries.
    #[cfg(windows)]
    pub fn refused(trouble: Trouble) -> Page {
        match trouble {
            Trouble::DiskFull => disk_full(try_again()),
            Trouble::Memory => Page {
                heading: pick("Launcher Açılamadı", "The Launcher Couldn't Start"),
                text: pick(
                    "Bilgisayarınızın belleği yetmedi. Açık programları kapatıp tekrar deneyin.",
                    "Your computer ran out of memory. Close some programs and try again.",
                ),
                action: try_again(),
                icon: Icon::Error,
            },
            Trouble::Missing | Trouble::Refused => Page {
                heading: pick("Launcher Açılamadı", "The Launcher Couldn't Start"),
                text: again_then_restart(),
                action: try_again(),
                icon: Icon::Error,
            },
        }
    }

    /// A step the launcher cannot start without failed (`lib.rs`). Only closes.
    pub fn start_failed(error: &str) -> Page {
        if pl_net::mentions_disk_full(error) {
            return disk_full(None);
        }
        Page {
            heading: pick("Launcher Açılamadı", "The Launcher Couldn't Start"),
            text: restart(),
            action: None,
            icon: Icon::Error,
        }
    }
}

#[cfg(windows)]
mod win {
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::{Arc, Mutex, PoisonError};

    use windows::Win32::Foundation::{HWND, LPARAM, S_OK, WPARAM};
    use windows::Win32::UI::Controls::{
        TASKDIALOG_BUTTON, TASKDIALOG_NOTIFICATIONS, TASKDIALOGCONFIG, TASKDIALOGCONFIG_0,
        TD_ERROR_ICON, TD_WARNING_ICON, TDF_ALLOW_DIALOG_CANCELLATION, TDF_CALLBACK_TIMER,
        TDF_SHOW_MARQUEE_PROGRESS_BAR, TDM_CLICK_BUTTON, TDM_SET_PROGRESS_BAR_MARQUEE, TDN_CREATED,
        TDN_TIMER, TaskDialogIndirect,
    };
    use windows::Win32::UI::WindowsAndMessaging::{
        IDOK, MB_ICONERROR, MB_OK, MB_OKCANCEL, MessageBoxW, SendMessageW,
    };
    use windows::core::{HRESULT, HSTRING, PCWSTR};

    use super::{Icon, Page, Worked};

    const ACTION: i32 = 100;
    const CLOSE: i32 = 101;

    pub fn ask(page: &Page) -> bool {
        match show(page, None) {
            Some(pressed) => pressed == ACTION,
            None => message_box(page),
        }
    }

    pub fn working<T: Send + 'static>(
        page: &Page,
        work: impl FnOnce() -> T + Send + 'static,
    ) -> Worked<T> {
        /// Marks the work done however its thread ends, so the dialog never waits forever.
        struct Finish(Arc<AtomicBool>);
        impl Drop for Finish {
            fn drop(&mut self) {
                self.0.store(true, Ordering::Release);
            }
        }

        let done = Arc::new(AtomicBool::new(false));
        let result = Arc::new(Mutex::new(None));
        let worker = {
            let finish = Finish(done.clone());
            let result = result.clone();
            std::thread::Builder::new()
                .name("native dialog work".to_owned())
                .spawn(move || {
                    let value = work();
                    *result.lock().unwrap_or_else(PoisonError::into_inner) = Some(value);
                    drop(finish);
                })
        };
        let Ok(worker) = worker else {
            return Worked::Closed;
        };
        if show(page, Some(&done)).is_none() {
            // No dialog could be shown: the work is waited for without one.
            let _ = worker.join();
        }
        if !done.load(Ordering::Acquire) {
            return Worked::Closed;
        }
        let value = result.lock().unwrap_or_else(PoisonError::into_inner).take();
        value.map_or(Worked::Closed, Worked::Done)
    }

    /// The task dialog. `done`: a page with a moving bar that closes itself once it is true. None
    /// when Windows could not show one.
    fn show(page: &Page, done: Option<&Arc<AtomicBool>>) -> Option<i32> {
        let title = HSTRING::from("Projects Launcher");
        let heading = HSTRING::from(page.heading);
        let text = HSTRING::from(page.text);
        let close = HSTRING::from(pl_lang::pick("Kapatın", "Close"));
        let action = page.action.map(HSTRING::from);
        let mut buttons = Vec::with_capacity(2);
        if let Some(action) = &action {
            buttons.push(TASKDIALOG_BUTTON {
                nButtonID: ACTION,
                pszButtonText: PCWSTR(action.as_ptr()),
            });
        }
        buttons.push(TASKDIALOG_BUTTON {
            nButtonID: CLOSE,
            pszButtonText: PCWSTR(close.as_ptr()),
        });
        let mut flags = TDF_ALLOW_DIALOG_CANCELLATION;
        if done.is_some() {
            flags |= TDF_SHOW_MARQUEE_PROGRESS_BAR | TDF_CALLBACK_TIMER;
        }
        let icon = match page.icon {
            Icon::Warning => TD_WARNING_ICON,
            Icon::Error => TD_ERROR_ICON,
            Icon::None => PCWSTR::null(),
        };
        let config = TASKDIALOGCONFIG {
            cbSize: size_of::<TASKDIALOGCONFIG>() as u32,
            dwFlags: flags,
            pszWindowTitle: PCWSTR(title.as_ptr()),
            Anonymous1: TASKDIALOGCONFIG_0 { pszMainIcon: icon },
            pszMainInstruction: PCWSTR(heading.as_ptr()),
            pszContent: PCWSTR(text.as_ptr()),
            cButtons: buttons.len() as u32,
            pButtons: buttons.as_ptr(),
            nDefaultButton: if action.is_some() { ACTION } else { CLOSE },
            pfCallback: Some(callback),
            lpCallbackData: done.map_or(0, |done| Arc::as_ptr(done) as isize),
            ..Default::default()
        };
        let mut pressed = 0;
        // SAFETY: the strings, the buttons and the flag `lpCallbackData` points to live through
        // the call, which returns only once the dialog has closed.
        match unsafe { TaskDialogIndirect(&raw const config, Some(&raw mut pressed), None, None) } {
            Ok(()) => Some(pressed),
            Err(error) => {
                tracing::warn!(%error, "no task dialog");
                None
            }
        }
    }

    unsafe extern "system" fn callback(
        hwnd: HWND,
        msg: TASKDIALOG_NOTIFICATIONS,
        _wparam: WPARAM,
        _lparam: LPARAM,
        data: isize,
    ) -> HRESULT {
        if data == 0 {
            return S_OK;
        }
        // SAFETY: `data` is the work's flag, kept alive by `working` until the dialog closed.
        let done = unsafe { &*(data as *const AtomicBool) };
        if msg == TDN_CREATED {
            // SAFETY: a message to the dialog being shown, from its own thread.
            unsafe {
                SendMessageW(
                    hwnd,
                    TDM_SET_PROGRESS_BAR_MARQUEE.0 as u32,
                    Some(WPARAM(1)),
                    Some(LPARAM(30)),
                );
            }
        } else if msg == TDN_TIMER && done.load(Ordering::Acquire) {
            // SAFETY: as above; the dialog closes as if its button was pressed.
            unsafe {
                SendMessageW(
                    hwnd,
                    TDM_CLICK_BUTTON.0 as u32,
                    Some(WPARAM(CLOSE as usize)),
                    None,
                );
            }
        }
        S_OK
    }

    /// Windows' simplest box, when no task dialog could be shown.
    fn message_box(page: &Page) -> bool {
        let body = HSTRING::from(format!("{}\n\n{}", page.heading, page.text));
        let title = HSTRING::from("Projects Launcher");
        let style = if page.action.is_some() {
            MB_OKCANCEL | MB_ICONERROR
        } else {
            MB_OK | MB_ICONERROR
        };
        // SAFETY: both strings live through the call, and the box has no owner window.
        let pressed = unsafe { MessageBoxW(None, &body, &title, style) };
        page.action.is_some() && pressed == IDOK
    }
}
