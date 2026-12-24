//! Networking for Projects Launcher.
//!
//! - [`Http`]: one shared HTTP client with sane timeouts, retries and mirror fallback.
//! - [`Downloader`]: parallel, checksum-verified, cancellable downloads that write to a
//!   temporary file and atomically move it into place, reporting aggregated progress.
//! - [`hash_file`] / [`verify_file`]: streaming SHA-1/SHA-256/SHA-512 helpers.
//! - [`is_disk_full`] / [`mentions_disk_full`]: a full disk, however the error reached the caller.
//! - [`background`]: when downloads nobody asked for yet may run (connection cost, battery saver,
//!   other work) and when the next one is due.
//! - [`Early`]: a request made just ahead of who needs its answer, stopped when it stalls.
//! - [`probe`]: one short request that tells how an address answered (or why it did not), for the
//!   troubleshooter.
//! - [`url_answered_within`]: whether a server answered a moment ago (a failure with it then is a
//!   connection that broke, not a computer without internet or a server it cannot reach);
//!   [`any_answered_within`]: whether any did (the internet is there).
//! - [`Http::fetch_whole`]: one large file into memory, asked again and resumed while it fails the
//!   passing way, then from the next address ([`WholePolicy`]; the launcher's own update).

pub mod answered;
pub mod background;
mod client;
mod download;
mod early;
mod error;
mod hash;
pub mod probe;
mod whole;

pub use answered::{any_answered_within, url_answered_within};
pub use client::{Http, HttpConfig};
pub use download::{
    DownloadItem, DownloadOptions, DownloadProgress, DownloadSummary, Downloader, ProgressFn,
    VerifyMode, until_cancelled,
};
pub use early::Early;
pub use error::{NetError, Result, is_disk_full, mentions_disk_full, url_origin};
pub use hash::{Checksum, HashAlgo, hash_bytes, hash_file, verify_file};
pub use probe::{Probe, ProbeMethod, Reach};
pub use tokio_util::sync::{CancellationToken, DropGuard};
pub use whole::WholePolicy;
