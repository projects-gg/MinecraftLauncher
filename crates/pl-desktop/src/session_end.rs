//! The session ends (Windows shuts down, restarts or signs out) or Restart Manager closes the
//! launcher (WIN-SHELL): the launcher's own last steps run and the process ends before tao sees the
//! message.
//!
//! tao answers `WM_ENDSESSION` with its last event (`LoopDestroyed`, Tauri's `RunEvent::Exit`) and
//! `exit(0)`. When the message comes while tao's event handler is already running (Windows delivers
//! messages sent to the thread inside a modal dialog, while WebView2 makes a window, or during a
//! call to another process made from an event), tao has no handler to give that last event to and
//! panics: "either event handler is re-entrant (likely), or no event handler is registered"
//! (tao 0.37 and 0.38, tao#1180, no released fix). 2.2.16 sent two such crash reports, and the
//! launcher's exit steps did not run. The same panic waits for a shutdown before the event loop
//! runs at all.
//!
//! [`guard`] puts a window procedure in front of tao's hidden thread window. It takes only a
//! session's real end (`wParam` TRUE) and runs [`OnEnd`] in its place; a shutdown another program
//! cancelled and every other message go on to tao unchanged.

use std::sync::Arc;

/// The class of the hidden top-level window tao's event loop gets its thread messages with: the
/// window `WM_ENDSESSION` reaches.
pub const TAO_THREAD_TARGET: &str = "Tao Thread Event Target";

/// What runs when the session ends. It should end the process; if it comes back, the message is
/// still not handed on.
pub type OnEnd = Arc<dyn Fn() + Send + Sync>;

/// Puts `on_end` in front of every top-level window of class `class` the calling thread owns.
/// Returns how many windows it guards from now on (a window guarded before is not counted again).
/// Elsewhere than 64-bit Windows it guards nothing.
pub fn guard(class: &str, on_end: OnEnd) -> usize {
    #[cfg(all(windows, target_pointer_width = "64"))]
    {
        win::guard(class, on_end)
    }
    #[cfg(not(all(windows, target_pointer_width = "64")))]
    {
        let _ = (class, on_end);
        0
    }
}

#[cfg(all(windows, target_pointer_width = "64"))]
mod win {
    use std::sync::Mutex;

    use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
    use windows::Win32::System::Threading::GetCurrentThreadId;
    use windows::Win32::UI::WindowsAndMessaging::{
        CallWindowProcW, DefWindowProcW, EnumThreadWindows, GWLP_WNDPROC, GetClassNameW,
        GetWindowLongPtrW, SetWindowLongPtrW, WM_ENDSESSION, WNDPROC,
    };
    use windows::core::BOOL;

    use super::OnEnd;

    struct Guarded {
        hwnd: isize,
        /// The procedure this module's took the place of.
        next: isize,
        on_end: OnEnd,
    }

    static GUARDED: Mutex<Vec<Guarded>> = Mutex::new(Vec::new());

    fn guarded() -> std::sync::MutexGuard<'static, Vec<Guarded>> {
        GUARDED
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    pub fn guard(class: &str, on_end: OnEnd) -> usize {
        let mut windows: Vec<isize> = Vec::new();
        // SAFETY: `collect` only pushes into the Vec behind lParam, which outlives the
        // enumeration (EnumThreadWindows returns once every window was visited).
        let _ = unsafe {
            EnumThreadWindows(
                GetCurrentThreadId(),
                Some(collect),
                LPARAM(&raw mut windows as isize),
            )
        };
        let mut count = 0;
        for raw in windows {
            let hwnd = HWND(raw as *mut std::ffi::c_void);
            if class_of(hwnd) != class {
                continue;
            }
            // SAFETY: a window of this thread; reading its procedure sends no message.
            let next = unsafe { GetWindowLongPtrW(hwnd, GWLP_WNDPROC) };
            {
                let mut guarded = guarded();
                if next == 0 || guarded.iter().any(|g| g.hwnd == raw) {
                    continue;
                }
                guarded.push(Guarded {
                    hwnd: raw,
                    next,
                    on_end: on_end.clone(),
                });
            }
            let procedure: unsafe extern "system" fn(HWND, u32, WPARAM, LPARAM) -> LRESULT =
                procedure;
            // SAFETY: a window of this thread. `procedure` has the signature Windows calls and
            // hands every message it does not take to `next`, recorded above.
            unsafe { SetWindowLongPtrW(hwnd, GWLP_WNDPROC, procedure as usize as isize) };
            count += 1;
        }
        count
    }

    unsafe extern "system" fn collect(hwnd: HWND, windows: LPARAM) -> BOOL {
        // SAFETY: lParam is the Vec `guard` passed, alive for the whole enumeration.
        let windows = unsafe { &mut *(windows.0 as *mut Vec<isize>) };
        windows.push(hwnd.0 as isize);
        BOOL(1)
    }

    fn class_of(hwnd: HWND) -> String {
        let mut name = [0u16; 64];
        // SAFETY: Windows writes at most the buffer's length.
        let len = unsafe { GetClassNameW(hwnd, &mut name) };
        String::from_utf16_lossy(&name[..usize::try_from(len).unwrap_or(0)])
    }

    unsafe extern "system" fn procedure(
        hwnd: HWND,
        msg: u32,
        wparam: WPARAM,
        lparam: LPARAM,
    ) -> LRESULT {
        let ending = msg == WM_ENDSESSION && wparam.0 != 0;
        let found = guarded()
            .iter()
            .find(|g| g.hwnd == hwnd.0 as isize)
            .map(|g| (g.next, ending.then(|| g.on_end.clone())));
        let Some((next, on_end)) = found else {
            // SAFETY: the default handling of a message for a window of this thread.
            return unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) };
        };
        if let Some(on_end) = on_end {
            on_end();
            return LRESULT(0);
        }
        // SAFETY: `next` is the window procedure this one replaced on this window (a function
        // pointer read with GetWindowLongPtrW), called with the message unchanged.
        unsafe {
            let next = std::mem::transmute::<isize, WNDPROC>(next);
            CallWindowProcW(next, hwnd, msg, wparam, lparam)
        }
    }
}

#[cfg(all(test, windows, target_pointer_width = "64"))]
mod tests {
    use std::sync::Arc;
    use std::sync::atomic::{AtomicUsize, Ordering};

    use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
    use windows::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows::Win32::UI::WindowsAndMessaging::{
        CreateWindowExW, DefWindowProcW, DestroyWindow, RegisterClassW, SendMessageW, WM_APP,
        WM_ENDSESSION, WNDCLASSW, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_POPUP,
    };
    use windows::core::PCWSTR;

    static WINDOW_SAW_END: AtomicUsize = AtomicUsize::new(0);
    static WINDOW_SAW_APP: AtomicUsize = AtomicUsize::new(0);

    unsafe extern "system" fn procedure(
        hwnd: HWND,
        message: u32,
        wparam: WPARAM,
        lparam: LPARAM,
    ) -> LRESULT {
        match message {
            WM_ENDSESSION => WINDOW_SAW_END.fetch_add(1, Ordering::SeqCst),
            WM_APP => WINDOW_SAW_APP.fetch_add(1, Ordering::SeqCst),
            _ => 0,
        };
        // SAFETY: the default handling of a message for a window of this thread.
        unsafe { DefWindowProcW(hwnd, message, wparam, lparam) }
    }

    /// A hidden top-level window of this thread stands in for tao's: the real end of the session
    /// goes to `on_end` only, a cancelled one and other messages reach the window's own procedure.
    #[test]
    fn the_session_end_is_taken_before_the_window_sees_it() {
        const CLASS: &str = "pl-desktop session_end test";
        let name: Vec<u16> = CLASS.encode_utf16().chain([0]).collect();
        // SAFETY: plain window creation on this thread with a class registered here.
        let window = unsafe {
            let instance = GetModuleHandleW(PCWSTR::null()).unwrap();
            let class = WNDCLASSW {
                lpfnWndProc: Some(procedure),
                hInstance: instance.into(),
                lpszClassName: PCWSTR(name.as_ptr()),
                ..Default::default()
            };
            let _ = RegisterClassW(&class);
            CreateWindowExW(
                WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE,
                PCWSTR(name.as_ptr()),
                PCWSTR(name.as_ptr()),
                WS_POPUP,
                -30_000,
                -30_000,
                100,
                100,
                None,
                None,
                Some(instance.into()),
                None,
            )
            .unwrap()
        };
        let ended = Arc::new(AtomicUsize::new(0));
        let counter = ended.clone();
        let on_end: super::OnEnd = Arc::new(move || {
            counter.fetch_add(1, Ordering::SeqCst);
        });
        assert_eq!(super::guard(CLASS, on_end), 1);
        assert_eq!(super::guard(CLASS, Arc::new(|| {})), 0, "guarded once");
        assert_eq!(super::guard("no such class", Arc::new(|| {})), 0);
        // SAFETY: messages to a window of this thread, created above.
        unsafe {
            SendMessageW(window, WM_APP, None, None);
            // Another program cancelled the shutdown.
            SendMessageW(window, WM_ENDSESSION, Some(WPARAM(0)), Some(LPARAM(0)));
            // The session ends.
            SendMessageW(window, WM_ENDSESSION, Some(WPARAM(1)), Some(LPARAM(0)));
        }
        assert_eq!(WINDOW_SAW_APP.load(Ordering::SeqCst), 1);
        assert_eq!(
            WINDOW_SAW_END.load(Ordering::SeqCst),
            1,
            "only the cancelled end reaches the window"
        );
        assert_eq!(ended.load(Ordering::SeqCst), 1);
        // SAFETY: the window created above.
        unsafe {
            let _ = DestroyWindow(window);
        }
    }
}
