//! What Windows said when the launcher's window could not be made.
//!
//! WebView2 answers with an HRESULT, which Tauri hands on only inside its error's text
//! (`failed to create webview: WebView2 error: WindowsError(Error { code: HRESULT(0x8007139F),
//! message: "…" })`). The message is in the system's language; the code is what tells one cause
//! from another. Tauri's own check for the runtime has no code, only its sentence.

/// The first HRESULT in an error's text.
pub fn hresult(text: &str) -> Option<u32> {
    let at = text.find("HRESULT(0x")? + "HRESULT(0x".len();
    let digits: String = text[at..]
        .chars()
        .take_while(char::is_ascii_hexdigit)
        .collect();
    u32::from_str_radix(&digits, 16).ok()
}

/// The WebView2 runtime is not on the computer (`ERROR_FILE_NOT_FOUND`,
/// `ERROR_PATH_NOT_FOUND`): trying again changes nothing.
pub fn runtime_missing(code: Option<u32>) -> bool {
    matches!(code, Some(0x8007_0002 | 0x8007_0003))
}

/// What stands between the launcher and its window (WIN-SHELL), read from the error.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Trouble {
    /// WebView2 is not installed, or files of it are gone: installing it again is the repair.
    Missing,
    /// The disk is full: WebView2 cannot write its profile.
    DiskFull,
    /// The computer ran out of memory (or its page file is too small) while WebView2 started.
    Memory,
    /// Anything else, mostly a moment's refusal: WebView2's processes from a launcher that just
    /// closed still hold the profile. Trying again a little later is the way.
    Refused,
}

/// Tauri's sentence when it found no WebView2 at all (`tauri_runtime::Error::WebviewRuntimeNotInstalled`,
/// decided once when the app is built).
const RUNTIME_NOT_INSTALLED: &str = "could not find the webview runtime";

/// A program file of WebView2 could not be loaded (`ERROR_MOD_NOT_FOUND`, `ERROR_BAD_EXE_FORMAT`,
/// `ERROR_DLL_INIT_FAILED`): its files are damaged.
const DAMAGED: [u32; 3] = [0x8007_007E, 0x8007_00C1, 0x8007_045A];

/// `ERROR_DISK_FULL`, `ERROR_HANDLE_DISK_FULL`.
const DISK_FULL: [u32; 2] = [0x8007_0070, 0x8007_0027];

/// `E_OUTOFMEMORY`, `ERROR_NOT_ENOUGH_MEMORY`, `ERROR_COMMITMENT_LIMIT` (the page file is full),
/// `ERROR_NO_SYSTEM_RESOURCES`.
const MEMORY: [u32; 4] = [0x8007_000E, 0x8007_0008, 0x8007_05AF, 0x8007_05AA];

/// What an error of making the window means for the player.
pub fn trouble(text: &str) -> Trouble {
    if text.to_ascii_lowercase().contains(RUNTIME_NOT_INSTALLED) {
        return Trouble::Missing;
    }
    let code = hresult(text);
    match code {
        _ if runtime_missing(code) => Trouble::Missing,
        Some(code) if DAMAGED.contains(&code) => Trouble::Missing,
        Some(code) if DISK_FULL.contains(&code) => Trouble::DiskFull,
        Some(code) if MEMORY.contains(&code) => Trouble::Memory,
        _ => Trouble::Refused,
    }
}

impl Trouble {
    /// Trying again by itself, a moment later, can help (the others need the player or a repair).
    pub fn passes(self) -> bool {
        matches!(self, Self::Refused | Self::Memory)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_code_is_read_out_of_the_error_text() {
        let text = "failed to create webview: WebView2 error: WindowsError(Error { code: HRESULT(0x8007139F), message: \"Grup veya kaynak doğru durumda değil.\" })";
        assert_eq!(hresult(text), Some(0x8007_139F));
        assert_eq!(hresult("failed to create webview: no code"), None);
        assert_eq!(hresult("HRESULT(0x)"), None);
        assert!(!runtime_missing(hresult(text)));
        assert!(runtime_missing(hresult("code: HRESULT(0x80070002)")));
        assert!(!runtime_missing(None));
    }

    /// The texts as `tauri::Error`'s `to_string()` gives them (2.2.17's crash reports had both
    /// kinds; the system's sentence after the code is in the player's language).
    #[test]
    fn errors_of_making_the_window_are_told_apart() {
        let webview = |code: &str, message: &str| {
            format!(
                "runtime error: failed to create webview: WebView2 error: WindowsError(Error {{ code: HRESULT({code}), message: \"{message}\" }})"
            )
        };
        assert_eq!(
            trouble("runtime error: Could not find the webview runtime, make sure it is installed"),
            Trouble::Missing
        );
        assert_eq!(
            trouble(&webview(
                "0x80070002",
                "Sistem belirtilen dosyayı bulamıyor."
            )),
            Trouble::Missing
        );
        assert_eq!(
            trouble(&webview(
                "0x8007007E",
                "The specified module could not be found."
            )),
            Trouble::Missing
        );
        assert_eq!(
            trouble(&webview(
                "0x80070070",
                "There is not enough space on the disk."
            )),
            Trouble::DiskFull
        );
        assert_eq!(
            trouble(&webview(
                "0x8007000E",
                "Not enough memory resources are available to complete this operation."
            )),
            Trouble::Memory
        );
        assert_eq!(
            trouble(&webview(
                "0x800705AF",
                "The paging file is too small for this operation to complete."
            )),
            Trouble::Memory
        );
        assert_eq!(
            trouble(&webview(
                "0x8007139F",
                "The group or resource is not in the correct state to perform the requested operation."
            )),
            Trouble::Refused
        );
        assert_eq!(
            trouble(&webview("0x80070005", "Erişim engellendi.")),
            Trouble::Refused
        );
        // The scrubbed form usage data kept, and an error without a code.
        assert_eq!(
            trouble("failed to create webview: … WindowsError"),
            Trouble::Refused
        );
        assert!(Trouble::Refused.passes() && Trouble::Memory.passes());
        assert!(!Trouble::Missing.passes() && !Trouble::DiskFull.passes());
    }
}
