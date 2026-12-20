//! Installing Microsoft Edge WebView2 when the launcher cannot run without it (WIN-SHELL).
//!
//! The launcher's page runs in WebView2. Windows 11 has it built in; on Windows 10 it comes with
//! Edge's updates or with the launcher's installer, which downloads Microsoft's bootstrapper while
//! it installs (an installer that is offline goes on without it). It can also be removed or
//! damaged later. Then the launcher installs it the way Microsoft documents for apps: the Evergreen
//! bootstrapper, downloaded over HTTPS into a new empty folder and started only when Microsoft's
//! Authenticode signature on it holds, with `/silent /install` (for this Windows user, no
//! administrator needed). [`repair`] takes its steps as functions, so their order and outcomes are
//! tested without installing anything.

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

/// Microsoft's address of the Evergreen bootstrapper (the one Tauri's installer uses too).
pub const BOOTSTRAPPER_URL: &str = "https://go.microsoft.com/fwlink/p/?LinkId=2124703";

/// Install silently; for this Windows user when not run as administrator.
pub const BOOTSTRAPPER_ARGS: [&str; 2] = ["/silent", "/install"];

/// The bootstrapper's file name.
pub const BOOTSTRAPPER_FILE: &str = "MicrosoftEdgeWebview2Setup.exe";

/// The bootstrapper is about 2 MB: an answer far smaller (a sign-in page of a hotel network) or
/// larger is not it.
pub const BOOTSTRAPPER_BYTES: std::ops::RangeInclusive<usize> = (64 << 10)..=(16 << 20);

/// How long the install may take before the launcher stops waiting: the bootstrapper downloads
/// WebView2 itself (about 150 MB), slow on a weak connection.
pub const INSTALL_TIMEOUT: Duration = Duration::from_secs(15 * 60);

/// Why a repair did not bring WebView2.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Failure {
    /// No connection to Microsoft (or it broke during the download).
    Offline,
    /// The disk is full.
    DiskFull,
    /// The download was not Microsoft's signed bootstrapper: it is never started.
    Untrusted,
    /// The bootstrapper ran (or could not start, or did not end in time) and WebView2 is still
    /// missing.
    Failed,
}

impl Failure {
    /// The failure's name in usage data (`webview2::<name>` in a crash note).
    pub fn name(self) -> &'static str {
        match self {
            Self::Offline => "offline",
            Self::DiskFull => "disk_full",
            Self::Untrusted => "untrusted",
            Self::Failed => "install_failed",
        }
    }
}

/// How the bootstrapper's run ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Ran {
    Exited(i32),
    /// Still running when the wait ended; it goes on by itself.
    TimedOut,
    /// Windows would not start it (a security program, a broken file).
    NotStarted,
}

/// One repair, step by step: download the bootstrapper into `file`, check its signature, run it,
/// then look whether WebView2 is there. The bootstrapper's exit code is not the last word: another
/// installer can put WebView2 in place while it fails, and an install can end after its own exit.
pub fn repair(
    file: &Path,
    fetch: impl FnOnce(&Path) -> Result<(), Failure>,
    trusted: impl FnOnce(&Path) -> bool,
    install: impl FnOnce(&Path) -> Ran,
    present: impl FnOnce() -> bool,
) -> Result<(), Failure> {
    fetch(file)?;
    if !trusted(file) {
        return Err(Failure::Untrusted);
    }
    install(file);
    if present() {
        Ok(())
    } else {
        Err(Failure::Failed)
    }
}

/// A new, empty folder inside `base` for the download: nothing else lies next to the program that
/// runs (a program started in a shared folder can load a library planted beside it).
pub fn work_dir(base: &Path) -> std::io::Result<PathBuf> {
    for n in 0..100u32 {
        let dir = base.join(format!("projects-webview2-{}-{n}", std::process::id()));
        match std::fs::create_dir(&dir) {
            Ok(()) => return Ok(dir),
            Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => {}
            Err(error) => return Err(error),
        }
    }
    Err(std::io::Error::other("no free folder name"))
}

/// Downloads the bootstrapper from `url` into `file`. An answer of the wrong size is not kept.
pub async fn fetch(http: &pl_net::Http, url: &str, file: &Path) -> Result<(), Failure> {
    let mut response = http
        .get(url)
        .await
        .map_err(|error| download_failure(&error))?;
    if response
        .content_length()
        .is_some_and(|length| length > *BOOTSTRAPPER_BYTES.end() as u64)
    {
        return Err(Failure::Untrusted);
    }
    let mut bytes = Vec::new();
    loop {
        let chunk = response.chunk().await.map_err(|error| {
            if error.is_timeout() || error.is_connect() || error.is_body() || error.is_request() {
                Failure::Offline
            } else {
                Failure::Failed
            }
        })?;
        let Some(chunk) = chunk else {
            break;
        };
        bytes.extend_from_slice(&chunk);
        if bytes.len() > *BOOTSTRAPPER_BYTES.end() {
            return Err(Failure::Untrusted);
        }
    }
    if !BOOTSTRAPPER_BYTES.contains(&bytes.len()) {
        return Err(Failure::Untrusted);
    }
    std::fs::write(file, &bytes).map_err(|error| {
        if pl_net::is_disk_full(&error) {
            Failure::DiskFull
        } else {
            Failure::Failed
        }
    })
}

/// What a failed download means for the player.
pub fn download_failure(error: &pl_net::NetError) -> Failure {
    if error.is_disk_full() {
        Failure::DiskFull
    } else if error.is_network() {
        Failure::Offline
    } else {
        Failure::Failed
    }
}

/// Runs `program` with `args` and waits for it at most `timeout`. A silent installer reads and
/// writes nothing on a console.
pub fn run(program: &Path, args: &[&str], timeout: Duration) -> Ran {
    use std::process::{Command, Stdio};

    let started = Command::new(program)
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn();
    let Ok(mut child) = started else {
        return Ran::NotStarted;
    };
    let deadline = Instant::now() + timeout;
    loop {
        match child.try_wait() {
            Ok(Some(status)) => return Ran::Exited(status.code().unwrap_or(-1)),
            Ok(None) if Instant::now() < deadline => std::thread::sleep(Duration::from_millis(200)),
            _ => return Ran::TimedOut,
        }
    }
}

/// The names on a valid signature's certificates that make it Microsoft's: the signer's
/// organization is Microsoft Corporation (the bootstrapper's certificate is named so; .NET's, for
/// one, is "CN=.NET, O=Microsoft Corporation") and the chain ends in one of Microsoft's roots.
pub fn microsoft_names(signer_organization: &str, root: &str) -> bool {
    signer_organization == "Microsoft Corporation"
        && root.starts_with("Microsoft ")
        && root.contains(" Root ")
}

/// Whether `file` carries a valid Authenticode signature by Microsoft: the signature matches the
/// file, its chain ends in a root Windows trusts, and the names are Microsoft's
/// ([`microsoft_names`]). Revocation is not asked for (no further download). Never true
/// elsewhere than Windows.
pub fn signed_by_microsoft(file: &Path) -> bool {
    #[cfg(windows)]
    {
        win::signer_and_root(file).is_some_and(|(signer, root)| microsoft_names(&signer, &root))
    }
    #[cfg(not(windows))]
    {
        let _ = file;
        false
    }
}

#[cfg(windows)]
mod win {
    use std::os::windows::ffi::OsStrExt;
    use std::path::Path;

    use windows::Win32::Foundation::{HANDLE, HWND};
    use windows::Win32::Security::Cryptography::{
        CERT_CONTEXT, CERT_NAME_ATTR_TYPE, CERT_NAME_SIMPLE_DISPLAY_TYPE, CertGetNameStringW,
        szOID_ORGANIZATION_NAME,
    };
    use windows::Win32::Security::WinTrust::{
        WINTRUST_ACTION_GENERIC_VERIFY_V2, WINTRUST_DATA, WINTRUST_DATA_0, WINTRUST_FILE_INFO,
        WTD_CACHE_ONLY_URL_RETRIEVAL, WTD_CHOICE_FILE, WTD_REVOKE_NONE, WTD_STATEACTION_CLOSE,
        WTD_STATEACTION_VERIFY, WTD_UI_NONE, WTHelperGetProvSignerFromChain,
        WTHelperProvDataFromStateData, WinVerifyTrust,
    };
    use windows::core::{PCSTR, PCWSTR};

    /// The signer's organization and the root's name of a file whose signature Windows accepts.
    pub fn signer_and_root(file: &Path) -> Option<(String, String)> {
        let path: Vec<u16> = file.as_os_str().encode_wide().chain([0]).collect();
        let mut info = WINTRUST_FILE_INFO {
            cbStruct: size_of::<WINTRUST_FILE_INFO>() as u32,
            pcwszFilePath: PCWSTR(path.as_ptr()),
            ..Default::default()
        };
        let mut data = WINTRUST_DATA {
            cbStruct: size_of::<WINTRUST_DATA>() as u32,
            dwUIChoice: WTD_UI_NONE,
            fdwRevocationChecks: WTD_REVOKE_NONE,
            dwUnionChoice: WTD_CHOICE_FILE,
            Anonymous: WINTRUST_DATA_0 {
                pFile: &raw mut info,
            },
            dwStateAction: WTD_STATEACTION_VERIFY,
            dwProvFlags: WTD_CACHE_ONLY_URL_RETRIEVAL,
            ..Default::default()
        };
        let mut action = WINTRUST_ACTION_GENERIC_VERIFY_V2;
        // SAFETY: `data` and the file info and path it points to live through both calls; the
        // second one frees what the first one kept (its state handle).
        unsafe {
            let status = WinVerifyTrust(HWND::default(), &raw mut action, (&raw mut data).cast());
            let names = if status == 0 {
                names(data.hWVTStateData)
            } else {
                None
            };
            data.dwStateAction = WTD_STATEACTION_CLOSE;
            WinVerifyTrust(HWND::default(), &raw mut action, (&raw mut data).cast());
            names
        }
    }

    /// # Safety
    /// `state` is the state handle of a successful `WinVerifyTrust` that was not closed yet.
    unsafe fn names(state: HANDLE) -> Option<(String, String)> {
        // SAFETY: the provider data and its chain belong to `state`, alive until it is closed;
        // the chain has `csCertChain` entries, the signer's certificate first and the root last.
        unsafe {
            let provider = WTHelperProvDataFromStateData(state);
            if provider.is_null() {
                return None;
            }
            let signer = WTHelperGetProvSignerFromChain(provider, 0, false, 0);
            if signer.is_null() || (*signer).pasCertChain.is_null() || (*signer).csCertChain == 0 {
                return None;
            }
            let chain =
                std::slice::from_raw_parts((*signer).pasCertChain, (*signer).csCertChain as usize);
            let organization = name(chain.first()?.pCert, Some(szOID_ORGANIZATION_NAME))?;
            Some((organization, name(chain.last()?.pCert, None)?))
        }
    }

    /// A certificate's subject attribute `attribute` (an OID), or else its display name (the
    /// common name).
    ///
    /// # Safety
    /// `cert` is null or a certificate alive through the call.
    unsafe fn name(cert: *const CERT_CONTEXT, attribute: Option<PCSTR>) -> Option<String> {
        if cert.is_null() {
            return None;
        }
        let (kind, parameter) = match attribute {
            Some(oid) => (CERT_NAME_ATTR_TYPE, Some(oid.0.cast::<std::ffi::c_void>())),
            None => (CERT_NAME_SIMPLE_DISPLAY_TYPE, None),
        };
        let mut buffer = [0u16; 256];
        // SAFETY: Windows writes at most the buffer's length, the terminating zero included; the
        // OID is a static string.
        let len = unsafe { CertGetNameStringW(cert, kind, 0, parameter, Some(&mut buffer)) };
        let len = usize::try_from(len)
            .ok()?
            .checked_sub(1)
            .filter(|len| *len > 0)?;
        Some(String::from_utf16_lossy(&buffer[..len]))
    }
}

#[cfg(test)]
mod tests {
    use std::cell::Cell;
    use std::io::{Read, Write};
    use std::net::TcpListener;

    use super::*;

    /// Runs `repair` with steps that note what ran.
    fn steps(
        fetched: Result<(), Failure>,
        trusted: bool,
        present: bool,
    ) -> (Result<(), Failure>, Vec<&'static str>) {
        let ran = std::cell::RefCell::new(Vec::new());
        let result = repair(
            Path::new("setup.exe"),
            |_| {
                ran.borrow_mut().push("fetch");
                fetched
            },
            |_| {
                ran.borrow_mut().push("trust");
                trusted
            },
            |_| {
                ran.borrow_mut().push("install");
                Ran::Exited(0)
            },
            || {
                ran.borrow_mut().push("look");
                present
            },
        );
        (result, ran.into_inner())
    }

    #[test]
    fn a_repair_installs_only_a_trusted_download_and_ends_on_what_is_there() {
        assert_eq!(
            steps(Ok(()), true, true),
            (Ok(()), vec!["fetch", "trust", "install", "look"])
        );
        assert_eq!(
            steps(Err(Failure::Offline), true, true),
            (Err(Failure::Offline), vec!["fetch"]),
            "nothing runs without the download"
        );
        assert_eq!(
            steps(Ok(()), false, true),
            (Err(Failure::Untrusted), vec!["fetch", "trust"]),
            "an untrusted file never runs"
        );
        assert_eq!(steps(Ok(()), true, false).0, Err(Failure::Failed));
        // The exit code does not decide: WebView2 there after a failed run is a repair.
        let failed_run_but_there = repair(
            Path::new("setup.exe"),
            |_| Ok(()),
            |_| true,
            |_| Ran::Exited(-2_147_219_455),
            || true,
        );
        assert_eq!(failed_run_but_there, Ok(()));
        let timed_out = Cell::new(false);
        let result = repair(
            Path::new("setup.exe"),
            |_| Ok(()),
            |_| true,
            |_| {
                timed_out.set(true);
                Ran::TimedOut
            },
            || false,
        );
        assert!(timed_out.get());
        assert_eq!(result, Err(Failure::Failed));
        assert_eq!(Failure::Failed.name(), "install_failed");
    }

    #[test]
    fn the_download_folder_is_new_each_time() {
        let base = tempfile::tempdir().unwrap();
        let first = work_dir(base.path()).unwrap();
        let second = work_dir(base.path()).unwrap();
        assert_ne!(first, second);
        assert!(std::fs::read_dir(&first).unwrap().next().is_none());
    }

    #[test]
    fn microsofts_names_are_told_from_others() {
        assert!(microsoft_names(
            "Microsoft Corporation",
            "Microsoft Root Certificate Authority 2011"
        ));
        assert!(microsoft_names(
            "Microsoft Corporation",
            "Microsoft Identity Verification Root Certificate Authority 2020"
        ));
        assert!(!microsoft_names(
            "Microsoft Corporation",
            "DigiCert Global Root G3"
        ));
        assert!(!microsoft_names(
            "Microsoft Corporation Ltd",
            "Microsoft Root Certificate Authority 2011"
        ));
        assert!(!microsoft_names(
            "Johannes Schindelin",
            "Microsoft Root Certificate Authority 2011"
        ));
        assert!(!microsoft_names(
            "Microsoft Corporation",
            "Microsoft Code Signing PCA 2011"
        ));
        assert!(!microsoft_names("", ""));
    }

    #[test]
    fn the_installer_run_ends_with_its_code_or_the_wait() {
        assert_eq!(
            run(
                Path::new("this program does not exist.exe"),
                &[],
                Duration::from_secs(5)
            ),
            Ran::NotStarted
        );
        #[cfg(windows)]
        {
            assert_eq!(
                run(
                    Path::new("cmd.exe"),
                    &["/c", "exit", "3"],
                    Duration::from_secs(30)
                ),
                Ran::Exited(3)
            );
            assert_eq!(
                run(
                    Path::new("cmd.exe"),
                    &["/c", "ping", "-n", "3", "127.0.0.1"],
                    Duration::from_millis(300)
                ),
                Ran::TimedOut
            );
        }
    }

    /// A program with Microsoft's signature inside it (not only in a Windows catalog): Edge,
    /// Edge Update and the .NET host are on Windows 10 and 11 machines and CI runners. Changed by one
    /// byte its signature no longer holds; an unsigned file and another publisher's program are
    /// not Microsoft's.
    #[cfg(windows)]
    #[test]
    fn only_a_whole_file_with_microsofts_signature_is_trusted() {
        let program_files = |var: &str| std::env::var_os(var).map(PathBuf::from);
        let candidates: Vec<PathBuf> = [
            (
                program_files("ProgramFiles(x86)"),
                "Microsoft/Edge/Application/msedge.exe",
            ),
            (
                program_files("ProgramFiles(x86)"),
                "Microsoft/EdgeUpdate/MicrosoftEdgeUpdate.exe",
            ),
            (program_files("ProgramFiles"), "dotnet/dotnet.exe"),
        ]
        .into_iter()
        .filter_map(|(base, rest)| Some(base?.join(rest)))
        .collect();
        // Every one of them that is here counts, whatever the name on its certificate.
        for path in candidates.iter().filter(|path| path.is_file()) {
            assert!(signed_by_microsoft(path), "{}", path.display());
        }
        let dir = tempfile::tempdir().unwrap();
        let plain = dir.path().join("plain.exe");
        std::fs::write(&plain, b"MZ this is not a program").unwrap();
        assert!(!signed_by_microsoft(&plain));
        assert!(!signed_by_microsoft(&dir.path().join("missing.exe")));
        let Some(signed) = candidates.iter().find(|path| path.is_file()) else {
            eprintln!("no program signed by Microsoft found: the signature half is skipped");
            return;
        };
        assert!(signed_by_microsoft(signed), "{}", signed.display());
        let mut bytes = std::fs::read(signed).unwrap();
        let middle = bytes.len() / 2;
        bytes[middle] ^= 0xFF;
        let changed = dir.path().join("changed.exe");
        std::fs::write(&changed, &bytes).unwrap();
        assert!(!signed_by_microsoft(&changed));
        let git = program_files("ProgramFiles").map(|base| base.join("Git/git-bash.exe"));
        if let Some(git) = git.filter(|path| path.is_file()) {
            assert!(!signed_by_microsoft(&git), "signed, but not by Microsoft");
        }
    }

    /// A server on this computer answers each path once the way a network can.
    fn fixture(answers: Vec<(&'static str, Vec<u8>)>) -> String {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap();
        std::thread::spawn(move || {
            for stream in listener.incoming().take(answers.len()) {
                let Ok(mut stream) = stream else {
                    continue;
                };
                let mut request = [0u8; 2048];
                let read = stream.read(&mut request).unwrap_or(0);
                let request = String::from_utf8_lossy(&request[..read]).into_owned();
                let answer = answers
                    .iter()
                    .find(|(path, _)| request.starts_with(&format!("GET {path} ")))
                    .map_or_else(|| b"HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n".to_vec(), |(_, answer)| answer.clone());
                let _ = stream.write_all(&answer);
            }
        });
        format!("http://{address}")
    }

    fn ok(body: &[u8]) -> Vec<u8> {
        let mut answer = format!(
            "HTTP/1.1 200 OK\r\nContent-Type: application/octet-stream\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
            body.len()
        )
        .into_bytes();
        answer.extend_from_slice(body);
        answer
    }

    #[tokio::test]
    async fn the_bootstrapper_is_downloaded_and_wrong_answers_are_not_kept() {
        let program = vec![0x4D; 300 << 10];
        let base = fixture(vec![
            ("/setup", ok(&program)),
            ("/portal", ok(b"<html>Sign in to the hotel network</html>")),
            (
                "/huge",
                b"HTTP/1.1 200 OK\r\nContent-Length: 104857600\r\nConnection: close\r\n\r\nMZ"
                    .to_vec(),
            ),
            (
                "/gone",
                b"HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"
                    .to_vec(),
            ),
        ]);
        let mut config = pl_net::HttpConfig::new("pl-desktop test");
        config.retries = 0;
        let http = pl_net::Http::new(config).unwrap();
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join(BOOTSTRAPPER_FILE);

        fetch(&http, &format!("{base}/setup"), &file).await.unwrap();
        assert_eq!(std::fs::read(&file).unwrap(), program);

        let other = dir.path().join("other.exe");
        assert_eq!(
            fetch(&http, &format!("{base}/portal"), &other).await,
            Err(Failure::Untrusted)
        );
        assert_eq!(
            fetch(&http, &format!("{base}/huge"), &other).await,
            Err(Failure::Untrusted)
        );
        assert_eq!(
            fetch(&http, &format!("{base}/gone"), &other).await,
            Err(Failure::Failed)
        );
        assert!(!other.exists(), "nothing is kept of a wrong answer");

        // Nobody listens on the port any more (the fixture answered its four requests).
        let closed = TcpListener::bind("127.0.0.1:0")
            .unwrap()
            .local_addr()
            .unwrap();
        assert_eq!(
            fetch(&http, &format!("http://{closed}/setup"), &other).await,
            Err(Failure::Offline)
        );
    }

    /// Manual check (needs the internet): the real bootstrapper downloads and passes the signature
    /// check. `cargo test -p pl-desktop -- --ignored the_real_bootstrapper`
    #[tokio::test]
    #[ignore = "downloads from Microsoft"]
    async fn the_real_bootstrapper_is_microsofts() {
        let http = pl_net::Http::new(pl_net::HttpConfig::new("pl-desktop test")).unwrap();
        let dir = tempfile::tempdir().unwrap();
        let file = work_dir(dir.path()).unwrap().join(BOOTSTRAPPER_FILE);
        fetch(&http, BOOTSTRAPPER_URL, &file).await.unwrap();
        assert!(signed_by_microsoft(&file));
    }
}
