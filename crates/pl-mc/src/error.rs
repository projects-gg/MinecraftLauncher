use std::path::PathBuf;

pub type Result<T, E = Error> = std::result::Result<T, E>;

/// Crate-wide error. Prefer the existing variants; add new ones at the end only when a
/// caller genuinely needs to match on them.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error(transparent)]
    Net(#[from] pl_net::NetError),

    #[error("I/O error at {path}: {source}")]
    Io {
        path: PathBuf,
        #[source]
        source: std::io::Error,
    },

    #[error("invalid JSON in {what}: {source}")]
    Json {
        what: String,
        #[source]
        source: serde_json::Error,
    },

    #[error("archive error in {path}: {message}")]
    Archive { path: PathBuf, message: String },

    #[error("Minecraft version {0} was not found")]
    VersionNotFound(String),

    #[error("{0} not found")]
    NotFound(String),

    #[error("invalid data: {0}")]
    Invalid(String),

    #[error("not supported: {0}")]
    Unsupported(String),

    #[error("no suitable Java runtime: {0}")]
    Java(String),

    #[error("process error: {0}")]
    Process(String),

    /// An offline launch (no network at all) did not have this on the computer (NET-OFFLINE: the
    /// usage data and the player's message tell which part).
    #[error("this operation needs an internet connection ({})", .0.as_str())]
    Offline(Need),

    #[error("operation cancelled")]
    Cancelled,

    /// A file or folder with this name already exists (imports, renames and backups never
    /// overwrite).
    #[error("{} already exists", .0.display())]
    AlreadyExists(PathBuf),

    /// The OS trash could not take the item; nothing was deleted. The caller may ask the user
    /// and retry with permanent deletion.
    #[error("could not move {} to the trash: {message}", .path.display())]
    TrashUnavailable { path: PathBuf, message: String },

    /// Server List Ping failure, classified for the UI.
    #[error("server ping to {address} failed: {message}")]
    Ping {
        address: String,
        kind: crate::server::PingFailure,
        message: String,
    },

    /// The disk cannot hold what an install is about to download or unpack; nothing was written
    /// ([`crate::install::space::ensure_room`]).
    #[error(
        "not enough room: {} bytes needed for {} bytes, {} bytes free",
        .0.needed,
        .0.missing,
        .0.free
    )]
    NoRoom(crate::install::space::Shortfall),

    /// A path of the game's command line has letters the system's ANSI code page lacks and no
    /// 8.3 short form to go by: Java could not read it ([`crate::launch::ansi`], CRASH-DIAG).
    #[error("{} has letters Java cannot read on this system", .0.display())]
    UnreadablePath(PathBuf),
}

impl Error {
    pub fn io(path: impl Into<PathBuf>, source: std::io::Error) -> Self {
        Self::Io {
            path: path.into(),
            source,
        }
    }

    pub fn json(what: impl Into<String>, source: serde_json::Error) -> Self {
        Self::Json {
            what: what.into(),
            source,
        }
    }

    pub fn archive(path: impl Into<PathBuf>, message: impl std::fmt::Display) -> Self {
        Self::Archive {
            path: path.into(),
            message: message.to_string(),
        }
    }

    /// True when the error means "no connectivity", so callers can fall back to offline mode.
    pub fn is_offline(&self) -> bool {
        match self {
            Self::Offline(_) => true,
            Self::Net(e) => e.is_network(),
            _ => false,
        }
    }

    /// The server that failed had answered a moment before, or during the batch that failed
    /// (NET-HEAL, [`pl_net::NetError::reached`]): the connection to it broke. Not a computer without
    /// internet, so the player hears that the download stopped. A server that never answered, and
    /// an offline launch (Mojang's list did not answer it), keep the troubleshooter's way.
    pub fn reached_network(&self) -> bool {
        match self {
            Self::Net(e) => e.reached(),
            _ => false,
        }
    }

    pub fn is_cancelled(&self) -> bool {
        match self {
            Self::Cancelled => true,
            Self::Net(e) => e.is_cancelled(),
            _ => false,
        }
    }

    /// True when the disk (or the user's disk quota) is full. Steps that ran elsewhere (an
    /// archive, a mod loader installer's process) only kept the text of what failed.
    pub fn is_disk_full(&self) -> bool {
        match self {
            Self::Io { source, .. } => pl_net::is_disk_full(source),
            Self::Net(e) => e.is_disk_full(),
            Self::Archive { message, .. } | Self::Process(message) => {
                pl_net::mentions_disk_full(message)
            }
            _ => false,
        }
    }
}

impl Error {
    /// The finer cause of a download or a missing file, in closed words for usage data
    /// (DL-CAUSE; never a URL, a path, a version or a name): a download's `<cause>.<origin>`
    /// ([`pl_net::NetError::cause`], [`pl_net::NetError::origin`]: `http5xx.libraries`), what
    /// was missing for [`Error::NotFound`] (`loader-installer`), and `offline.<need>` for what an
    /// offline launch did not have (NET-HEAL, NET-OFFLINE: `offline.version`). `None` for the
    /// other errors.
    pub fn usage_detail(&self) -> Option<String> {
        match self {
            Self::Net(error) => Some(format!("{}.{}", error.cause(), error.origin())),
            Self::NotFound(what) => Some(not_found_kind(what).to_owned()),
            Self::Offline(need) => Some(format!("offline.{}", need.as_str())),
            _ => None,
        }
    }
}

/// What an offline launch did not have on the computer ([`Error::Offline`]), in closed words
/// (NET-OFFLINE).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Need {
    /// Mojang's list of versions.
    Manifest,
    /// A version's own file (`versions/<id>/<id>.json`).
    Version,
    /// A mod loader's profile or files.
    Loader,
    /// The Java runtime.
    Java,
    /// The game's jar.
    Client,
    Libraries,
    Assets,
    /// The official pack's files.
    Pack,
    /// Files or details from Modrinth.
    Modrinth,
}

impl Need {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Manifest => "manifest",
            Self::Version => "version",
            Self::Loader => "loader",
            Self::Java => "java",
            Self::Client => "client",
            Self::Libraries => "libraries",
            Self::Assets => "assets",
            Self::Pack => "pack",
            Self::Modrinth => "modrinth",
        }
    }
}

/// Whose server a network failure is about, for the player's line when the internet works but
/// that server does not answer (NET-OFFLINE).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Service {
    /// Mojang's: the version list, the game, its libraries and assets, Mojang's Java.
    Mojang,
    /// The mod loader's (Fabric, Quilt, Forge, NeoForge).
    Loader,
    Modrinth,
    /// Ours (the official pack, the launcher's own files).
    Projects,
    Other,
}

impl Service {
    /// From the closed words of [`Error::usage_detail`]: a download's `<cause>.<origin>`
    /// (`timeout.mojang`) or an offline launch's `offline.<need>` (`offline.loader`).
    pub fn of_detail(detail: &str) -> Self {
        let last = detail.rsplit('.').next().unwrap_or_default();
        if detail.starts_with("offline.") {
            return match last {
                "loader" => Self::Loader,
                "pack" => Self::Projects,
                "modrinth" => Self::Modrinth,
                "manifest" | "version" | "java" | "client" | "libraries" | "assets" => Self::Mojang,
                _ => Self::Other,
            };
        }
        match last {
            "mojang" | "assets" | "libraries" => Self::Mojang,
            "loader" => Self::Loader,
            "modrinth" => Self::Modrinth,
            "projects" => Self::Projects,
            _ => Self::Other,
        }
    }
}

/// What an [`Error::NotFound`] was about, from the fixed beginnings and endings its makers write
/// (the rest of the text names files and versions and is never used).
fn not_found_kind(what: &str) -> &'static str {
    if what.ends_with("(created by the mod loader installer)")
        || what.contains("(needed by installer step ")
    {
        "loader-installer"
    } else if what.starts_with("client jar of ") {
        "client-jar"
    } else if what.starts_with("files of Modrinth version ") || what.starts_with("Modrinth ") {
        "modrinth"
    } else if what.contains(" for Minecraft ") {
        "loader-version"
    } else if what.starts_with("instance ") {
        "instance"
    } else if what.starts_with("world folder ") {
        "world"
    } else if what.starts_with("trash item ") {
        "trash"
    } else if what == "user data directory" {
        "data-dir"
    } else {
        "other"
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn usage_details_are_closed_words() {
        let net = Error::Net(pl_net::NetError::Status {
            url: "https://resources.download.minecraft.net/ab/abcdef".into(),
            status: 503,
        });
        assert_eq!(net.usage_detail().as_deref(), Some("http5xx.assets"));
        for (what, kind) in [
            (
                "C:/Users/KorAtesi/x.jar (created by the mod loader installer)",
                "loader-installer",
            ),
            (
                "/home/korates/lib.jar (needed by installer step PROCESSOR 2)",
                "loader-installer",
            ),
            ("client jar of 26.1.2", "client-jar"),
            ("files of Modrinth version AbCd", "modrinth"),
            ("Modrinth project sodium", "modrinth"),
            ("Fabric 0.19.5 for Minecraft 26.1.2", "loader-version"),
            ("instance korates-world", "instance"),
            ("world folder C:/Users/KorAtesi/saves/x", "world"),
            ("user data directory", "data-dir"),
            ("something else", "other"),
        ] {
            let detail = Error::NotFound(what.into()).usage_detail();
            assert_eq!(detail.as_deref(), Some(kind), "{what}");
        }
        assert_eq!(
            Error::Offline(Need::Version).usage_detail().as_deref(),
            Some("offline.version")
        );
        assert_eq!(Error::Cancelled.usage_detail(), None);
    }

    /// NET-OFFLINE: every usage category the launch may send stays within the service's
    /// limit (`AG-SUNUCU.` and `AG-YOK.` before it, 32 characters, closed words).
    #[test]
    fn offline_details_fit_the_usage_limit() {
        let needs = [
            Need::Manifest,
            Need::Version,
            Need::Loader,
            Need::Java,
            Need::Client,
            Need::Libraries,
            Need::Assets,
            Need::Pack,
            Need::Modrinth,
        ];
        for need in needs {
            let detail = Error::Offline(need).usage_detail().unwrap();
            let category = format!("AG-SUNUCU.{detail}");
            assert!(category.len() <= 32, "{category}");
            assert!(
                category
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || ".:_-".contains(c)),
                "{category}"
            );
        }
        for cause in [
            "timeout", "connect", "dns", "refused", "tls", "dropped", "request",
        ] {
            for origin in [
                "assets",
                "libraries",
                "mojang",
                "loader",
                "modrinth",
                "projects",
            ] {
                let category = format!("AG-SUNUCU.{cause}.{origin}");
                assert!(category.len() <= 32, "{category}");
            }
        }
    }

    /// NET-OFFLINE: whose server a failure is about, from its closed words.
    #[test]
    fn services_from_usage_details() {
        for (detail, service) in [
            ("timeout.mojang", Service::Mojang),
            ("dns.libraries", Service::Mojang),
            ("connect.assets", Service::Mojang),
            ("refused.loader", Service::Loader),
            ("tls.modrinth", Service::Modrinth),
            ("http5xx.projects", Service::Projects),
            ("timeout.github", Service::Other),
            ("offline.version", Service::Mojang),
            ("offline.manifest", Service::Mojang),
            ("offline.java", Service::Mojang),
            ("offline.loader", Service::Loader),
            ("offline.pack", Service::Projects),
            ("offline.modrinth", Service::Modrinth),
            ("", Service::Other),
            ("something", Service::Other),
        ] {
            assert_eq!(Service::of_detail(detail), service, "{detail}");
        }
    }
}
