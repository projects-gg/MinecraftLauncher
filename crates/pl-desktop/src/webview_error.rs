//! What Windows said when the launcher's window could not be made.
//!
//! WebView2 answers with an HRESULT, which Tauri hands on only inside its error's text
//! (`failed to create webview: WebView2 error: WindowsError(Error { code: HRESULT(0x8007139F),
//! message: "…" })`). The message is in the system's language; the code is what tells one cause
//! from another.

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
}
