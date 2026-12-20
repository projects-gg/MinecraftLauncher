//! Why a launcher self-update failed, in closed words (UPD-RETRY): the usage category
//! `update.<stage>.<cause>` (the Worker takes `[A-Za-z0-9.:_-]{1,32}`) and the kind of line the player
//! reads. Causes never carry an address, a path or a server's text.

use pl_net::NetError;

/// The step of a self-update that failed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum UpdateStage {
    /// Reading the release channel.
    Check,
    /// Downloading the update (and checking its signature).
    Download,
    /// Handing it to the installer.
    Install,
}

impl UpdateStage {
    fn word(self) -> &'static str {
        match self {
            Self::Check => "check",
            Self::Download => "download",
            Self::Install => "install",
        }
    }
}

/// Every cause an update failure can name. The network's own (`pl_net::NetError::cause`), `offline`
/// (the internet itself was down), `large` (more than any update can be), `json` and `target` (a channel file that does not read or
/// has nothing for this system), `signature` (what came does not match the release's signature: never
/// installed) and the installer's (`disk`, `denied`, `missing`, `memory`, `io`, `format`, `replace`,
/// `package`, `auth`, `dispatch`). Anything else reads `other`.
pub const UPDATE_CAUSES: &[&str] = &[
    "offline",
    "large",
    "dns",
    "refused",
    "tls",
    "timeout",
    "connect",
    "dropped",
    "request",
    "size",
    "http403",
    "http404",
    "http429",
    "http4xx",
    "http5xx",
    "http",
    "mirrors",
    "json",
    "target",
    "signature",
    "disk",
    "denied",
    "missing",
    "memory",
    "io",
    "format",
    "replace",
    "package",
    "auth",
    "dispatch",
    "other",
];

/// The usage category of a failed update step: `update.download.timeout`. A cause outside
/// [`UPDATE_CAUSES`] reads `other`, so the category stays a closed word of at most 32 characters.
pub fn update_failure(stage: UpdateStage, cause: &str) -> String {
    let cause = if UPDATE_CAUSES.contains(&cause) {
        cause
    } else {
        "other"
    };
    format!("update.{}.{cause}", stage.word())
}

/// The cause of a channel read or a download that failed: `large` for more bytes than allowed (or
/// than the server said), `offline` when the internet itself was down then (the player's line, not
/// the update's server), else the request's own.
pub fn update_net_cause(error: &NetError, internet_up: bool) -> &'static str {
    match error {
        NetError::Size {
            expected, actual, ..
        } if actual > expected => "large",
        _ if !internet_up && error.is_network() => "offline",
        _ => error.cause(),
    }
}

/// What a failed update download tells the player, by its cause.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DownloadTrouble {
    /// No internet.
    Offline,
    /// The update's server is out of reach or busy while the internet works.
    ServerOut,
    /// The transfer kept breaking on the way (it went on where it stopped, a few times).
    Dropped,
    /// What came does not match the release's signature: it was thrown away, nothing installed.
    Unverified,
    /// The server has nothing to give now (a 404, a channel file that does not read).
    Unavailable,
}

pub fn download_trouble(cause: &str) -> DownloadTrouble {
    match cause {
        "offline" => DownloadTrouble::Offline,
        "dns" | "refused" | "tls" | "timeout" | "connect" | "request" | "mirrors" | "http5xx"
        | "http429" => DownloadTrouble::ServerOut,
        "dropped" | "size" => DownloadTrouble::Dropped,
        "signature" => DownloadTrouble::Unverified,
        _ => DownloadTrouble::Unavailable,
    }
}

/// How handing an update to the installer failed, as the updater said it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InstallFault {
    /// The package does not match its signature: never installed.
    Signature,
    /// Writing or starting the installer failed (`kind` and the system's error number).
    Io {
        kind: std::io::ErrorKind,
        os: Option<i32>,
    },
    /// Not a package this system installs.
    Format,
    /// The app could not be moved aside or back into place (macOS, Linux).
    Replace,
    /// The system's package manager refused it (Linux).
    Package,
    /// The system's password prompt was dismissed (Linux).
    Auth,
    /// The installer was never started (the window's thread was gone).
    Dispatch,
    Other,
}

impl InstallFault {
    pub fn io(error: &std::io::Error) -> Self {
        Self::Io {
            kind: error.kind(),
            os: error.raw_os_error(),
        }
    }

    /// The closed word of [`UPDATE_CAUSES`]. A full disk is `disk`; an installer the system (or
    /// security software) would not write or start is `denied`, one that vanished right after it was
    /// written (security software took it) `missing`.
    pub fn cause(self) -> &'static str {
        use std::io::ErrorKind;
        match self {
            Self::Signature => "signature",
            Self::Io { kind, os } => {
                let error = match os {
                    Some(code) => std::io::Error::from_raw_os_error(code),
                    None => std::io::Error::from(kind),
                };
                if pl_net::is_disk_full(&error) {
                    "disk"
                } else {
                    match error.kind() {
                        ErrorKind::PermissionDenied => "denied",
                        ErrorKind::NotFound => "missing",
                        ErrorKind::OutOfMemory => "memory",
                        _ => "io",
                    }
                }
            }
            Self::Format => "format",
            Self::Replace => "replace",
            Self::Package => "package",
            Self::Auth => "auth",
            Self::Dispatch => "dispatch",
            Self::Other => "other",
        }
    }
}

/// What a failed install tells the player, by its cause.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InstallTrouble {
    DiskFull,
    /// Security software (or the system) kept the installer from running.
    Blocked,
    /// The package does not match its signature.
    Unverified,
    Failed,
}

pub fn install_trouble(cause: &str) -> InstallTrouble {
    match cause {
        "disk" => InstallTrouble::DiskFull,
        "denied" | "missing" => InstallTrouble::Blocked,
        "signature" => InstallTrouble::Unverified,
        _ => InstallTrouble::Failed,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn categories_stay_closed_words_the_worker_takes() {
        let valid = |category: &str| {
            !category.is_empty()
                && category.len() <= 32
                && category
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b".:_-".contains(&b))
        };
        for stage in [
            UpdateStage::Check,
            UpdateStage::Download,
            UpdateStage::Install,
        ] {
            for cause in UPDATE_CAUSES {
                let category = update_failure(stage, cause);
                assert!(valid(&category), "{category}");
            }
        }
        assert_eq!(
            update_failure(UpdateStage::Download, "timeout"),
            "update.download.timeout"
        );
        assert_eq!(
            update_failure(UpdateStage::Download, "signature"),
            "update.download.signature"
        );
        assert_eq!(
            update_failure(UpdateStage::Install, "denied"),
            "update.install.denied"
        );
        assert_eq!(
            update_failure(UpdateStage::Check, "https://cdn.projects.gg/x"),
            "update.check.other",
            "never an address"
        );
    }

    #[test]
    fn every_network_cause_is_on_the_list() {
        let status = |status| NetError::Status {
            url: "https://cdn.projects.gg/v1/releases/2.2.19/x.exe".into(),
            status,
        };
        for code in [403, 404, 408, 416, 429, 500, 503, 302] {
            let cause = status(code).cause();
            assert!(UPDATE_CAUSES.contains(&cause), "{code} {cause}");
        }
        for cause in [
            "timeout", "dns", "refused", "tls", "connect", "dropped", "request", "size", "mirrors",
        ] {
            assert!(UPDATE_CAUSES.contains(&cause), "{cause}");
        }
    }

    #[test]
    fn no_internet_is_the_players_line_not_the_update() {
        let busy = NetError::Status {
            url: "https://cdn.projects.gg/v1/releases/stable.json".into(),
            status: 503,
        };
        assert_eq!(update_net_cause(&busy, true), "http5xx");
        assert_eq!(
            update_net_cause(&busy, false),
            "http5xx",
            "a server answered: not offline"
        );
        let unreachable = NetError::AllMirrorsFailed {
            what: "https://cdn.projects.gg/v1/releases/stable.json".into(),
            last: "error sending request: dns error: no such host".into(),
        };
        assert!(unreachable.is_network());
        assert_eq!(update_net_cause(&unreachable, false), "offline");
        assert_eq!(update_net_cause(&unreachable, true), "connect");
        // Too much is not a broken line: the server has nothing right to give.
        let large = NetError::Size {
            path: "https://cdn.projects.gg/v1/releases/2.2.19/x.exe".into(),
            expected: 512 << 20,
            actual: (512 << 20) + 1,
        };
        assert_eq!(update_net_cause(&large, true), "large");
        assert_eq!(download_trouble("large"), DownloadTrouble::Unavailable);
        let short = NetError::Size {
            path: "https://cdn.projects.gg/v1/releases/2.2.19/x.exe".into(),
            expected: 100,
            actual: 40,
        };
        assert_eq!(update_net_cause(&short, true), "size");
    }

    #[test]
    fn the_player_reads_what_happened() {
        assert_eq!(download_trouble("offline"), DownloadTrouble::Offline);
        for cause in [
            "dns", "refused", "tls", "timeout", "connect", "http5xx", "http429", "mirrors",
        ] {
            assert_eq!(
                download_trouble(cause),
                DownloadTrouble::ServerOut,
                "{cause}"
            );
        }
        assert_eq!(download_trouble("dropped"), DownloadTrouble::Dropped);
        assert_eq!(download_trouble("size"), DownloadTrouble::Dropped);
        assert_eq!(download_trouble("signature"), DownloadTrouble::Unverified);
        assert_eq!(download_trouble("http404"), DownloadTrouble::Unavailable);
        assert_eq!(download_trouble("target"), DownloadTrouble::Unavailable);
    }

    #[test]
    fn installer_failures_read_as_closed_words() {
        use std::io::{Error, ErrorKind};
        // ShellExecuteW's "access denied" (security software, a declined prompt) and "file not
        // found" (the installer taken right after it was written) come as Win32 error numbers.
        #[cfg(windows)]
        {
            assert_eq!(
                InstallFault::io(&Error::from_raw_os_error(5)).cause(),
                "denied"
            );
            assert_eq!(
                InstallFault::io(&Error::from_raw_os_error(2)).cause(),
                "missing"
            );
            assert_eq!(
                InstallFault::io(&Error::from_raw_os_error(3)).cause(),
                "missing"
            );
            assert_eq!(
                InstallFault::io(&Error::from_raw_os_error(112)).cause(),
                "disk"
            );
        }
        #[cfg(unix)]
        {
            assert_eq!(
                InstallFault::io(&Error::from_raw_os_error(13)).cause(),
                "denied"
            );
            assert_eq!(
                InstallFault::io(&Error::from_raw_os_error(28)).cause(),
                "disk"
            );
        }
        assert_eq!(
            InstallFault::io(&Error::from(ErrorKind::PermissionDenied)).cause(),
            "denied"
        );
        assert_eq!(
            InstallFault::io(&Error::from(ErrorKind::OutOfMemory)).cause(),
            "memory"
        );
        assert_eq!(
            InstallFault::io(&Error::other("ShellExecuteW failed with code 31")).cause(),
            "io"
        );
        for fault in [
            InstallFault::Signature,
            InstallFault::Format,
            InstallFault::Replace,
            InstallFault::Package,
            InstallFault::Auth,
            InstallFault::Dispatch,
            InstallFault::Other,
        ] {
            assert!(UPDATE_CAUSES.contains(&fault.cause()), "{fault:?}");
        }
        assert_eq!(install_trouble("disk"), InstallTrouble::DiskFull);
        assert_eq!(install_trouble("denied"), InstallTrouble::Blocked);
        assert_eq!(install_trouble("missing"), InstallTrouble::Blocked);
        assert_eq!(install_trouble("signature"), InstallTrouble::Unverified);
        assert_eq!(install_trouble("io"), InstallTrouble::Failed);
    }
}
