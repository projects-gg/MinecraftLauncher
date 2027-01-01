//! The game's window on screen (PLAY1). `pl_mc::launch` asks [`probe`] while a game opens, so the
//! launcher says "Açılıyor" until the window is there and "Oyunda" from then on.
//!
//! Windows: a visible top-level window of the kind Minecraft draws in (GLFW for 1.13 and later and
//! for Forge's and NeoForge's loading window, SDL3 for 26.3, LWJGL 2 for 1.12 and older), owned by the game's
//! process or by one it started (the Java behind a wrapper command). Dialogs do not count (a driver
//! warning, the mod loader's error window): the game is not on screen until its own window is.
//! Nothing is sent to any window, so a window that hangs cannot hold the look. Elsewhere there is
//! no probe and the game's log tells instead.

/// The probe for this platform: whether a window of the game started as a process id is on
/// screen. `None` where windows cannot be looked at.
pub fn probe() -> Option<fn(u32) -> bool> {
    cfg!(windows).then_some(game_window_shown as fn(u32) -> bool)
}

/// The probe for a game that stands still: whether the system holds a window of the game started as
/// a process id for hung (it has not looked at its messages for five seconds). `None` where windows
/// cannot be asked.
pub fn hung_probe() -> Option<fn(u32) -> bool> {
    cfg!(windows).then_some(game_window_hung as fn(u32) -> bool)
}

/// Window classes Minecraft draws in. GLFW's own hidden helper window is not one.
pub fn is_game_window_class(class: &str) -> bool {
    let class = class.to_ascii_lowercase();
    (class.starts_with("glfw") && !class.contains("helper")) || class.starts_with("lwjgl")
        // Minecraft 26.3 draws with SDL3.
        || class == "sdl_app"
}

/// Whether `pid` is `root` or was started by it, directly or through others: a wrapper command
/// starts the Java that draws the window. `parent` gives the process that started one and when the
/// one asked about started. Windows reuses process ids, so a parent younger than its child is a
/// stale id and is not followed.
pub fn descends_from(pid: u32, root: u32, parent: impl Fn(u32) -> Option<(u32, u64)>) -> bool {
    if pid == root {
        return true;
    }
    let mut current = pid;
    let mut child_born = u64::MAX;
    // Wrappers are shallow; a loop of stale ids ends here too.
    for _ in 0..16 {
        let Some((up, born)) = parent(current) else {
            return false;
        };
        // A process cannot have been started by one younger than itself.
        if born > child_born {
            return false;
        }
        if current == root {
            return true;
        }
        if up == current {
            return false;
        }
        child_born = born;
        current = up;
    }
    false
}

/// Whether a window of the game started as `root` is on screen now.
pub fn game_window_shown(root: u32) -> bool {
    #[cfg(windows)]
    {
        let owners = win::game_window_owners();
        owners.contains(&root) || owners.iter().any(|&pid| win::started_by(pid, root))
    }
    #[cfg(not(windows))]
    {
        let _ = root;
        false
    }
}

/// Whether the system holds a window of the game started as `root` for hung now.
pub fn game_window_hung(root: u32) -> bool {
    #[cfg(windows)]
    {
        let owners = win::hung_window_owners();
        owners.contains(&root) || owners.iter().any(|&pid| win::started_by(pid, root))
    }
    #[cfg(not(windows))]
    {
        let _ = root;
        false
    }
}

#[cfg(windows)]
mod win {
    use std::collections::HashMap;
    use std::sync::Mutex;

    use windows::Win32::Foundation::{HWND, LPARAM, RECT};
    use windows::Win32::UI::WindowsAndMessaging::{
        EnumWindows, GetClassNameW, GetWindowRect, GetWindowThreadProcessId, IsHungAppWindow,
        IsWindowVisible,
    };
    use windows::core::BOOL;

    use super::is_game_window_class;

    /// What a process tree lookup found: whether each foreign window owner descends from the
    /// game being opened. Another program's GLFW window (a second Minecraft) is looked up once.
    type Verdicts = HashMap<u32, bool>;

    /// The smallest window side that counts: a minimized window is 28 px tall.
    const MIN_SIDE: i32 = 100;

    /// Which game-kind windows an enumeration looks for, and the process ids owning them.
    struct Look {
        /// Hung ones; else the ones on screen. A hung window the system put its own "not
        /// responding" copy over may not say it is visible.
        hung: bool,
        owners: Vec<u32>,
    }

    /// Process ids owning a visible, game-kind top-level window.
    pub fn game_window_owners() -> Vec<u32> {
        owners(false)
    }

    /// Process ids owning a game-kind top-level window the system holds for hung.
    pub fn hung_window_owners() -> Vec<u32> {
        owners(true)
    }

    fn owners(hung: bool) -> Vec<u32> {
        let mut look = Look {
            hung,
            owners: Vec::new(),
        };
        // SAFETY: `visit` only reads the windows it is given and writes into `look`, which
        // outlives the enumeration (EnumWindows returns once every window was visited).
        let _ = unsafe { EnumWindows(Some(visit), LPARAM(&raw mut look as isize)) };
        look.owners
    }

    /// Called by the system for every top-level window. Nothing in it may panic: a panic cannot
    /// leave a function the system calls, so it would end the process.
    unsafe extern "system" fn visit(hwnd: HWND, look: LPARAM) -> BOOL {
        // SAFETY: `look` is the one `owners` passed for this enumeration.
        let Look { hung, owners } = unsafe { &mut *(look.0 as *mut Look) };
        // SAFETY: plain reads of a window handle EnumWindows handed out; none sends a message.
        unsafe {
            if !*hung && !IsWindowVisible(hwnd).as_bool() {
                return BOOL(1);
            }
            let mut pid = 0u32;
            GetWindowThreadProcessId(hwnd, Some(&raw mut pid));
            if pid == 0 || owners.contains(&pid) {
                return BOOL(1);
            }
            let mut class = [0u16; 64];
            let len = GetClassNameW(hwnd, &mut class);
            let Some(class) = usize::try_from(len).ok().and_then(|len| class.get(..len)) else {
                return BOOL(1);
            };
            if class.is_empty() || !is_game_window_class(&String::from_utf16_lossy(class)) {
                return BOOL(1);
            }
            if *hung {
                // Only reads what the system knows: no message goes to the window.
                if IsHungAppWindow(hwnd).as_bool() {
                    owners.push(pid);
                }
                return BOOL(1);
            }
            let mut rect = RECT::default();
            if GetWindowRect(hwnd, &raw mut rect).is_ok()
                && rect.right - rect.left >= MIN_SIDE
                && rect.bottom - rect.top >= MIN_SIDE
            {
                owners.push(pid);
            }
        }
        BOOL(1)
    }

    /// The answers for the game being opened (`root`), kept until another game opens.
    static VERDICTS: Mutex<Option<(u32, Verdicts)>> = Mutex::new(None);

    /// Whether `pid` (owning a game-kind window) was started by `root`, through a wrapper.
    pub fn started_by(pid: u32, root: u32) -> bool {
        let mut verdicts = VERDICTS.lock().unwrap_or_else(|e| e.into_inner());
        if verdicts.as_ref().is_none_or(|(game, _)| *game != root) {
            *verdicts = Some((root, Verdicts::new()));
        }
        let Some((_, known)) = verdicts.as_mut() else {
            return false;
        };
        if let Some(&answer) = known.get(&pid) {
            return answer;
        }
        let answer = crate::process::started_by(pid, root);
        known.insert(pid, answer);
        answer
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;

    use super::*;

    #[test]
    fn minecraft_draws_in_glfw_lwjgl_or_sdl_windows() {
        for class in ["GLFW30", "glfw30", "LWJGL", "LWJGLWindow", "SDL_app"] {
            assert!(is_game_window_class(class), "{class}");
        }
        for class in [
            "GLFW3 Helper",
            "SunAwtFrame",
            "SunAwtDialog",
            "#32770",
            "ConsoleWindowClass",
            "",
        ] {
            assert!(!is_game_window_class(class), "{class}");
        }
    }

    /// A wrapper (10) starts Java (11): its window belongs to the game started as 10.
    #[test]
    fn windows_of_processes_the_game_started_count() {
        let tree: HashMap<u32, (u32, u64)> = [
            (10, (4, 100)),
            (11, (10, 101)),
            (12, (11, 102)),
            // An unrelated program.
            (20, (4, 50)),
            // Its parent id 10 is stale: process 21 is older than the game now using id 10.
            (21, (10, 90)),
        ]
        .into();
        let parent = |id: u32| tree.get(&id).copied();
        assert!(descends_from(10, 10, parent));
        assert!(descends_from(11, 10, parent));
        assert!(descends_from(12, 10, parent));
        assert!(!descends_from(20, 10, parent));
        assert!(!descends_from(21, 10, parent));
        // Unknown processes and loops end without an answer.
        assert!(!descends_from(99, 10, parent));
        let looped: HashMap<u32, (u32, u64)> = [(30, (31, 5)), (31, (30, 5))].into();
        assert!(!descends_from(30, 10, |id| looped.get(&id).copied()));
    }

    #[test]
    fn only_windows_has_a_probe() {
        assert_eq!(probe().is_some(), cfg!(windows));
        assert_eq!(hung_probe().is_some(), cfg!(windows));
    }

    /// A window of this process that does not look at its messages is hung to the system after five
    /// seconds, and no longer once it does. Far off screen and never focused.
    #[cfg(windows)]
    #[test]
    #[ignore = "waits for the system to give a window up"]
    fn a_window_that_does_not_answer_is_hung() {
        use windows::Win32::System::LibraryLoader::GetModuleHandleW;
        use windows::Win32::UI::WindowsAndMessaging::{
            CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW, MSG, PM_REMOVE,
            PeekMessageW, RegisterClassW, SW_SHOWNOACTIVATE, ShowWindow, WNDCLASSW,
            WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_POPUP,
        };
        use windows::core::w;

        unsafe extern "system" fn procedure(
            hwnd: windows::Win32::Foundation::HWND,
            message: u32,
            wparam: windows::Win32::Foundation::WPARAM,
            lparam: windows::Win32::Foundation::LPARAM,
        ) -> windows::Win32::Foundation::LRESULT {
            // SAFETY: the default handling of a message for a window of this thread.
            unsafe { DefWindowProcW(hwnd, message, wparam, lparam) }
        }
        // SAFETY: plain window creation and message handling on this thread.
        let pump = || unsafe {
            let mut message = MSG::default();
            while PeekMessageW(&raw mut message, None, 0, 0, PM_REMOVE).as_bool() {
                DispatchMessageW(&raw const message);
            }
        };
        let window = unsafe {
            let instance = GetModuleHandleW(None).unwrap();
            let class = WNDCLASSW {
                lpfnWndProc: Some(procedure),
                hInstance: instance.into(),
                lpszClassName: w!("SDL_app"),
                ..Default::default()
            };
            let _ = RegisterClassW(&raw const class);
            let window = CreateWindowExW(
                WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE,
                w!("SDL_app"),
                w!("hang"),
                WS_POPUP,
                -30_000,
                -30_000,
                320,
                200,
                None,
                None,
                Some(instance.into()),
                None,
            )
            .unwrap();
            let _ = ShowWindow(window, SW_SHOWNOACTIVATE);
            window
        };
        let me = std::process::id();
        pump();
        assert!(!game_window_hung(me));
        std::thread::sleep(std::time::Duration::from_secs(8));
        assert!(game_window_hung(me), "eight seconds without a look");
        pump();
        std::thread::sleep(std::time::Duration::from_millis(200));
        pump();
        assert!(!game_window_hung(me), "it answers again");
        // SAFETY: the window of this thread, created above.
        unsafe {
            let _ = DestroyWindow(window);
        }
    }

    /// Real windows of this test process: a visible GLFW-class window counts, a hidden one and a
    /// dialog-kind one do not. The windows sit far off screen, have no taskbar button and never
    /// take the focus, so nothing shows on the desktop.
    #[cfg(windows)]
    #[test]
    fn a_visible_glfw_window_is_the_game_window() {
        use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
        use windows::Win32::System::LibraryLoader::GetModuleHandleW;
        use windows::Win32::UI::WindowsAndMessaging::{
            CreateWindowExW, DefWindowProcW, DestroyWindow, RegisterClassW, SW_HIDE,
            SW_SHOWNOACTIVATE, ShowWindow, WNDCLASSW, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_POPUP,
        };
        use windows::core::PCWSTR;

        unsafe extern "system" fn procedure(
            hwnd: HWND,
            message: u32,
            wparam: WPARAM,
            lparam: LPARAM,
        ) -> LRESULT {
            // SAFETY: the default handling of a message for a window of this thread.
            unsafe { DefWindowProcW(hwnd, message, wparam, lparam) }
        }
        fn wide(text: &str) -> Vec<u16> {
            text.encode_utf16().chain([0]).collect()
        }
        // SAFETY: plain window creation on this thread with a class registered here.
        let window = |class: &str| -> HWND {
            let name = wide(class);
            unsafe {
                let instance = GetModuleHandleW(PCWSTR::null()).unwrap();
                let class = WNDCLASSW {
                    lpfnWndProc: Some(procedure),
                    hInstance: instance.into(),
                    lpszClassName: PCWSTR(name.as_ptr()),
                    ..Default::default()
                };
                // Already registered by an earlier run in this process: fine.
                let _ = RegisterClassW(&class);
                CreateWindowExW(
                    WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE,
                    PCWSTR(name.as_ptr()),
                    PCWSTR(name.as_ptr()),
                    WS_POPUP,
                    -30_000,
                    -30_000,
                    320,
                    200,
                    None,
                    None,
                    Some(instance.into()),
                    None,
                )
                .unwrap()
            }
        };
        let me = std::process::id();
        let game = window("GLFW30");
        assert!(!game_window_shown(me), "a hidden window is not on screen");
        let dialog = window("SunAwtDialog");
        // SAFETY: windows of this thread, created above.
        unsafe {
            let _ = ShowWindow(dialog, SW_SHOWNOACTIVATE);
        }
        assert!(!game_window_shown(me), "a dialog is not the game");
        unsafe {
            let _ = ShowWindow(game, SW_SHOWNOACTIVATE);
        }
        assert!(game_window_shown(me));
        assert!(!game_window_hung(me), "a window just shown is not hung");
        // No process has this id, so this window is not its game's.
        assert!(!game_window_shown(u32::MAX - 15), "another game's window");
        unsafe {
            let _ = ShowWindow(game, SW_HIDE);
        }
        assert!(!game_window_shown(me));
        unsafe {
            let _ = DestroyWindow(game);
            let _ = DestroyWindow(dialog);
        }
    }
}
