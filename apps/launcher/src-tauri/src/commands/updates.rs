//! Launcher self-updates on top of tauri-plugin-updater.
//!
//! 1. Our channel file (`v1/releases/<channel>.json`, Tauri's static format plus `rollout`,
//!    `mandatory`, `minVersion`) is fetched from the content mirrors in order. A test build
//!    (debug, `PROJECTS_LAUNCHER_INSTANCE`) reads only its test mirrors and downloads only from
//!    them; without one it has no updater (`pl_content::release_channel_urls`).
//! 2. `ReleaseChannel::decide` applies staged rollout (stable per-install bucket) and the
//!    minimum version.
//! 3. The update is taken from the channel file just read (`Updater::restore_update`: no second
//!    request, and the version that downloads is the one decided on). Our own client downloads it
//!    from the address the channel names, then from the same file on the release's GitHub page
//!    (`pl_content::release_bundle_urls`), asking again and going on where a broken transfer
//!    stopped while it fails the passing way (`pl_net::Http::fetch_whole`, UPD-RETRY). What an
//!    address gives is checked against the release's signature before it is kept (a mismatch is
//!    thrown away, never installed, and the next address is asked), and the Tauri updater installs
//!    it (checking it once more).
//! 4. Installing never leaves the player stuck (docs/tasks/q2.md, proposal 9): a running game
//!    blocks it (the UI offers the update for after the game); open AFK accounts are stopped
//!    first and come back by themselves after the restart. A one-shot note (`pl_data::restart`)
//!    carries them over, together with the window, the page the player was on and the new
//!    version's notes. A failed install keeps the update and brings the accounts back at once.
//! 5. The notes are in the language the player reads the launcher in (`localizedNotes`, else the
//!    other language's, else the channel's one `notes` text: `pl_content::release_notes`).
//! 6. A failed step counts with a closed-word cause (`update.download.timeout`,
//!    `pl_content::update_failure`) and says in one line what happened; the page offers "Tekrar
//!    Deneyin". Nothing of a failed update stays behind: the next look (the next start's, or six
//!    hours on) tries again.

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};

use parking_lot::Mutex;
use pl_content::{
    DownloadTrouble, InstallFault, InstallTrouble, ReleaseChannel, UpdateDecision, UpdateStage,
    download_trouble, install_trouble, rollout_bucket, update_failure, update_net_cause,
};
use pl_data::restart::RestartNote;
use pl_net::{NetError, WholePolicy};
use serde::Serialize;
use tauri::ipc::Channel;
use tauri::{AppHandle, Manager, State};
use tauri_plugin_updater::{Update, UpdaterExt};

use crate::error::{CmdError, CmdResult};
use crate::state::{AppState, CONTENT_MIRRORS};
use pl_lang::pick;

#[derive(Debug, Clone, Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct UpdateStatus {
    /// "upToDate" | "available" | "mandatory" | "heldBack" | "unavailable"
    pub state: String,
    pub current: String,
    pub version: Option<String>,
    pub notes: Option<String>,
}

#[derive(Debug, Clone, Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct UpdateProgress {
    pub downloaded: u64,
    pub total: Option<u64>,
    pub done: bool,
}

/// Where `update_apply` is (streamed over its channel; it only returns when installing failed).
#[derive(Debug, Clone, Copy, Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub enum UpdateStep {
    /// Open AFK accounts are being stopped; they connect again after the restart.
    StoppingAfk,
    /// The installer starts: the launcher closes and opens again.
    Installing,
}

/// What the update restart left for the UI (`update_restart_info`).
#[derive(Debug, Clone, Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct RestartInfo {
    /// The version the update installed.
    pub version: String,
    /// Its release notes, set when this start runs that version ("Yenilikler", shown once).
    pub notes: Option<String>,
    /// The page the player was on, set right after the restart.
    pub route: Option<String>,
}

/// This start follows an update installed from an open window: the window opens even when the
/// launcher had been started minimized at login (the installer passes the old arguments on).
static SHOW_AFTER_UPDATE: AtomicBool = AtomicBool::new(false);

/// This start ran a reset the player asked for in the open window ("Launcher'ı sıfırla",
/// `crate::reset`): the welcome opens even when the launcher had been started minimized at login
/// (a restart passes the old arguments on).
pub(crate) fn show_after_reset() {
    SHOW_AFTER_UPDATE.store(true, Ordering::Relaxed);
}

/// The UI's part of the restart note, taken once.
static AFTER_RESTART: Mutex<Option<RestartInfo>> = Mutex::new(None);

/// The channel the held download (`AppState::pending_update`) came from, asked again before it
/// installs on the way out (UPD-QUIT).
static PENDING_CHANNEL: Mutex<Option<String>> = Mutex::new(None);

/// The channel the page looked at last (`update_check`): the player's choice now. A download held
/// from another channel (the player left beta since) does not install on the way out.
static LOOKED_CHANNEL: Mutex<Option<String>> = Mutex::new(None);

/// How long quitting waits for the channel's answer before installing the held download anyway
/// (as offline: UPD-STALE). The window is already gone meanwhile.
#[cfg(windows)]
const QUIT_LOOK: std::time::Duration = std::time::Duration::from_secs(4);

/// Stable random id of this installation, used only for the rollout bucket.
fn install_id(state: &AppState) -> String {
    let path = state.root.join("install-id");
    if let Ok(id) = std::fs::read_to_string(&path)
        && !id.trim().is_empty()
    {
        return id.trim().to_owned();
    }
    let id = uuid::Uuid::new_v4().to_string();
    let _ = std::fs::write(&path, &id);
    id
}

/// The channel files to read: the content mirrors' for the installed launcher; for a test launcher
/// (debug builds, `PROJECTS_LAUNCHER_INSTANCE`) only its test mirrors', none without them.
fn channel_urls(channel: &str) -> Vec<String> {
    pl_content::release_channel_urls(
        crate::identity::current().is_isolated(),
        CONTENT_MIRRORS,
        crate::state::test_content_mirrors().as_deref(),
        channel,
    )
}

/// A channel file as read: its release, the document whole (the update is taken from it, so the
/// version that downloads is the one decided on) and the address that gave it.
struct ChannelFile {
    release: ReleaseChannel,
    document: serde_json::Value,
    url: String,
}

/// The channel file from the first mirror that gives it. `Ok(None)`: a test launcher without a
/// test mirror, which never sees a real release ("unavailable", so no update pill).
async fn fetch_channel(state: &AppState, channel: &str) -> Result<Option<ChannelFile>, NetError> {
    let urls = channel_urls(channel);
    if urls.is_empty() {
        tracing::info!("launcher updates are off in this test build (no PROJECTS_CONTENT_MIRRORS)");
        return Ok(None);
    }
    let (document, index) = state
        .http
        .get_json_from_mirrors::<serde_json::Value>(&urls)
        .await
        .inspect_err(|error| tracing::info!(%error, "update channel unavailable"))?;
    let url = urls[index].clone();
    let release = serde_json::from_value::<ReleaseChannel>(document.clone()).map_err(|source| {
        tracing::warn!(%source, "the update channel does not read");
        NetError::Json {
            url: url.clone(),
            source,
        }
    })?;
    Ok(Some(ChannelFile {
        release,
        document,
        url,
    }))
}

/// How patient the update's download is ([`WholePolicy::default`]: three asks of each address, a
/// few seconds apart, a broken transfer going on where it stopped). No bundle is near 512 MB.
fn bundle_policy() -> WholePolicy {
    WholePolicy {
        max_bytes: 512 << 20,
        ..WholePolicy::default()
    }
}

/// Counts a failed update step for usage data (`update.download.timeout`).
fn failed(stage: UpdateStage, cause: &str) {
    crate::telemetry::failed(&update_failure(stage, cause));
}

/// Whether the internet works now (NET-OFFLINE: a server answered just now, else one of ours does).
async fn internet_up(state: &AppState) -> bool {
    crate::commands::launch::internet_up(&state.http).await
}

/// A channel read or a download that failed: one line on what happened (the page offers "Tekrar
/// Deneyin" beside it).
fn download_error(code: &str, cause: &str, details: String) -> CmdError {
    let message = match download_trouble(cause) {
        DownloadTrouble::Offline => pick(
            "Güncelleme indirilemedi. İnternet bağlantınızı kontrol edin.",
            "The update couldn't be downloaded. Check your internet connection.",
        ),
        DownloadTrouble::ServerOut => pick(
            "Güncelleme sunucusuna şu an ulaşılamıyor, internetiniz çalışıyor.",
            "The update server can't be reached right now, though your internet works.",
        ),
        DownloadTrouble::Dropped => pick(
            "Güncelleme indirilirken bağlantı koptu.",
            "The connection dropped while the update was downloading.",
        ),
        DownloadTrouble::Unverified => pick(
            "İndirilen güncelleme doğrulanamadı, kurulmadı.",
            "The downloaded update couldn't be verified, so it wasn't installed.",
        ),
        DownloadTrouble::Unavailable => pick(
            "Güncelleme şu an indirilemiyor.",
            "The update can't be downloaded right now.",
        ),
    };
    CmdError::new(code, message, details)
}

/// An install that failed: one line on what happened (the page offers "Tekrar Deneyin").
fn install_error(cause: &str, details: String) -> CmdError {
    let message = match install_trouble(cause) {
        InstallTrouble::DiskFull => pick(
            "Güncelleme kurulamadı, diskte yer kalmadı.",
            "The update couldn't be installed because the disk is full.",
        ),
        InstallTrouble::Blocked => pick(
            "Güncelleme kurulamadı. Bir antivirüs programı engellemiş olabilir.",
            "The update couldn't be installed. An antivirus program may have blocked it.",
        ),
        InstallTrouble::Unverified => pick(
            "Güncelleme doğrulanamadı, kurulmadı.",
            "The update couldn't be verified, so it wasn't installed.",
        ),
        InstallTrouble::Failed => pick(
            "Güncelleme kurulamadı.",
            "The update couldn't be installed.",
        ),
    };
    CmdError::new("GUNCELLEME-KURULUM", message, details)
}

#[tauri::command]
#[specta::specta]
pub async fn update_check(
    app: AppHandle,
    state: State<'_, AppState>,
    channel: String,
) -> CmdResult<UpdateStatus> {
    let current_text = app.package_info().version.to_string();
    let current = semver::Version::parse(&current_text).map_err(CmdError::internal)?;
    *LOOKED_CHANNEL.lock() = Some(channel.clone());
    let release = match fetch_channel(&state, &channel).await {
        Ok(file) => file.map(|file| file.release),
        Err(error) => {
            // A channel out of reach while the internet works is the update's trouble (a filter,
            // the CDN); a launcher without internet is not counted. Looked at aside: the answer
            // (and an install that waits for it) does not wait for the look.
            let (http, cause) = (state.http.clone(), error.cause());
            tauri::async_runtime::spawn(async move {
                if crate::commands::launch::internet_up(&http).await {
                    failed(UpdateStage::Check, cause);
                }
            });
            None
        }
    };
    let Some(release) = release else {
        return Ok(UpdateStatus {
            state: "unavailable".into(),
            current: current_text,
            version: None,
            notes: None,
        });
    };
    let bucket = rollout_bucket(&install_id(&state));
    drop_unoffered(&state, &channel, &release, &current, bucket);
    let decision = release.decide(&current, bucket);
    let state_text = match decision {
        UpdateDecision::UpToDate => "upToDate",
        UpdateDecision::HeldBack => "heldBack",
        UpdateDecision::Available => "available",
        UpdateDecision::Mandatory => "mandatory",
        UpdateDecision::Invalid => "unavailable",
    };
    Ok(UpdateStatus {
        state: state_text.into(),
        current: current_text,
        version: Some(release.version.clone()),
        notes: release
            .notes_for(pl_lang::Lang::current())
            .map(str::to_owned),
    })
}

/// A held download that `channel`, just read, no longer offers to this install (a stopped rollout,
/// a newer fix) or that came from another channel (the player left beta) is dropped, as the page
/// drops its offer: quitting must not install it (UPD-QUIT).
fn drop_unoffered(
    state: &AppState,
    channel: &str,
    release: &ReleaseChannel,
    current: &semver::Version,
    bucket: u8,
) {
    let mut held_channel = PENDING_CHANNEL.lock();
    let mut pending = state.pending_update.lock();
    let Some((update, _)) = pending.as_ref() else {
        return;
    };
    let offered = held_channel.as_deref() == Some(channel)
        && release.still_offers(current, bucket, &update.version);
    if !offered {
        tracing::info!(held = %update.version, channel, "a held update is no longer offered: dropped");
        *pending = None;
        *held_channel = None;
    }
}

/// BETA-GATE (`pl_social::beta`): where the launcher keeps when beta last let it in.
fn beta_record(state: &AppState) -> pl_social::BetaRecordFile {
    pl_social::BetaRecordFile::new(state.root.join(pl_social::BETA_RECORD_FILE))
}

/// BETA-GATE: the player picked "Beta" in Settings → Güncellemeler. `allowed`: switch to it;
/// otherwise why not (not on the Ar-Ge team, sign in first, cannot ask now) and the page to apply.
#[tauri::command]
#[specta::specta]
pub async fn update_beta_join(state: State<'_, AppState>) -> CmdResult<pl_social::BetaAccess> {
    Ok(state.social.beta_join(&beta_record(&state)).await)
}

/// BETA-GATE: before an update look on the beta channel: `allowed` stays on it; otherwise the
/// launcher goes back to the stable channel (it never installs an older version) and says why.
#[tauri::command]
#[specta::specta]
pub async fn update_beta_keep(state: State<'_, AppState>) -> CmdResult<pl_social::BetaAccess> {
    Ok(state.social.beta_keep(&beta_record(&state)).await)
}

/// Download the update of `channel` in the background (asked again and resumed while it fails the
/// passing way, its signature checked) and keep it ready; `update_apply` installs it. Progress
/// streams over `on_progress`.
#[tauri::command]
#[specta::specta]
pub async fn update_download(
    app: AppHandle,
    state: State<'_, AppState>,
    channel: String,
    on_progress: Channel<UpdateProgress>,
) -> CmdResult<bool> {
    let file = match fetch_channel(&state, &channel).await {
        Ok(Some(file)) => file,
        Ok(None) => return Ok(false),
        Err(error) => {
            let cause = update_net_cause(&error, internet_up(&state).await);
            failed(UpdateStage::Check, cause);
            return Err(download_error("GUNCELLEME-YOK", cause, error.to_string()));
        }
    };
    let endpoint = file.url.parse().map_err(CmdError::internal)?;
    #[allow(unused_mut)]
    let mut builder = app.updater_builder();
    // Debug builds reading test mirrors also take a throwaway key's test bundle
    // (`PROJECTS_UPDATER_TEST_KEY`: the updater public key's text, as in tauri.conf.json), so the
    // install path runs end to end without the real key; release builds never read it.
    #[cfg(debug_assertions)]
    if crate::state::test_content_mirrors().is_some()
        && let Ok(key) = std::env::var("PROJECTS_UPDATER_TEST_KEY")
    {
        builder = builder.pubkey(key.trim());
    }
    let updater = builder
        .endpoints(vec![endpoint])
        .map_err(CmdError::internal)?
        .build()
        .map_err(CmdError::internal)?;
    // From the channel file just read, not from a second request through the updater's own client
    // (UPD-RETRY: that one was never asked again): the version that downloads is the one decided
    // on, and its signature has to name that version.
    let update = match updater.restore_update(file.document) {
        Ok(Some(update)) => update,
        Ok(None) => return Ok(false),
        Err(error) => {
            let cause = match &error {
                tauri_plugin_updater::Error::Serialization(_) => "json",
                tauri_plugin_updater::Error::TargetNotFound(_)
                | tauri_plugin_updater::Error::TargetsNotFound(_) => "target",
                _ => "other",
            };
            failed(UpdateStage::Check, cause);
            return Err(CmdError::new(
                "GUNCELLEME",
                pick("Güncelleme denetlenemedi.", "Couldn't check for updates."),
                error.to_string(),
            ));
        }
    };
    // A test launcher downloads only from its test mirrors, never a real installer.
    if !pl_content::release_bundle_allowed(
        crate::identity::current().is_isolated(),
        crate::state::test_content_mirrors().as_deref(),
        update.download_url.as_str(),
    ) {
        tracing::warn!(
            url = %update.download_url,
            "test build refused an update bundle outside its test mirrors"
        );
        return Ok(false);
    }
    let urls = pl_content::release_bundle_urls(
        crate::identity::current().is_isolated(),
        update.download_url.as_str(),
        &update.version,
    );
    // Address by address, each one's bytes checked against the release's signature before the
    // next is asked. Bytes that do not match are thrown away, never installed: a file changed on
    // the way or a broken copy, while the same file elsewhere may be whole. The error told is the
    // first address's (or the mismatch, which matters more).
    let mut first: Option<NetError> = None;
    let mut unverified: Option<String> = None;
    let mut verified = None;
    for url in &urls {
        let progress = on_progress.clone();
        let fetched = state
            .http
            .fetch_whole(
                std::slice::from_ref(url),
                &bundle_policy(),
                move |downloaded, total| {
                    let _ = progress.send(UpdateProgress {
                        downloaded,
                        total,
                        done: false,
                    });
                },
            )
            .await;
        match fetched {
            Ok(bytes) => match update.verify(&bytes) {
                Ok(()) => {
                    verified = Some(bytes);
                    break;
                }
                Err(error) => {
                    tracing::warn!(%error, "the downloaded update does not match its signature; thrown away");
                    unverified.get_or_insert(error.to_string());
                }
            },
            Err(error) => {
                first.get_or_insert(error);
            }
        }
    }
    let Some(bytes) = verified else {
        if let Some(details) = unverified {
            failed(UpdateStage::Download, "signature");
            return Err(download_error("GUNCELLEME-DOGRULAMA", "signature", details));
        }
        let error = first.unwrap_or_else(|| NetError::AllMirrorsFailed {
            what: String::new(),
            last: "no address for the update".to_owned(),
        });
        let cause = update_net_cause(&error, internet_up(&state).await);
        failed(UpdateStage::Download, cause);
        return Err(download_error("GUNCELLEME-INDIR", cause, error.to_string()));
    };
    let _ = on_progress.send(UpdateProgress {
        downloaded: bytes.len() as u64,
        total: None,
        done: true,
    });
    *state.pending_update.lock() = Some((update, bytes));
    *PENDING_CHANNEL.lock() = Some(channel);
    Ok(true)
}

/// The downloaded update is gone (it never was, or a failed install lost it): download again.
pub const NOT_READY: &str = "GUNCELLEME-HAZIR-DEGIL";

fn not_ready(details: &str) -> CmdError {
    CmdError::new(
        NOT_READY,
        pick("Hazır bir güncelleme yok.", "No update is ready."),
        details,
    )
}

fn note_path(state: &AppState) -> PathBuf {
    state.root.join(pl_data::restart::FILE_NAME)
}

/// A game runs or is being prepared (downloads, Java, mods): installing would end it.
fn game_active(state: &AppState) -> bool {
    state.games.lock().any() || state.launch_cancel.lock().is_some()
}

fn window_on_screen(app: &AppHandle) -> bool {
    app.get_webview_window("main").is_some_and(|window| {
        window.is_visible().unwrap_or(false) && !window.is_minimized().unwrap_or(false)
    })
}

/// Saves the window's size and place now: on Windows the installer ends the launcher with
/// `std::process::exit`, so the window-state plugin's own save at exit never runs (the same at the
/// end of the session, `lib.rs`).
pub(crate) fn save_window_state(app: &AppHandle) {
    use tauri_plugin_window_state::{AppHandleExt, StateFlags};
    // The parts the plugin restores (lib.rs).
    let flags = StateFlags::SIZE | StateFlags::POSITION | StateFlags::MAXIMIZED;
    if let Err(error) = app.save_window_state(flags) {
        tracing::warn!(%error, "window state not saved before the update");
    }
}

async fn write_note(path: &std::path::Path, note: &RestartNote) {
    let (path, note) = (path.to_path_buf(), note.clone());
    match tauri::async_runtime::spawn_blocking(move || pl_data::restart::save(&path, &note)).await {
        Ok(Ok(())) => {}
        Ok(Err(error)) => tracing::warn!(%error, "update restart note not written"),
        Err(error) => tracing::warn!(%error, "update restart note not written"),
    }
}

/// Stops the open AFK accounts and lists them in the note (written before anything stops, so a
/// crash meanwhile still brings them back). A connect that slipped in meanwhile (a click, a
/// countdown that ended) is stopped and listed too.
async fn stop_afk(state: &AppState, path: &std::path::Path, note: &mut RestartNote) {
    for _ in 0..2 {
        for id in state.afk.resume_candidates() {
            if !note.afk_accounts.contains(&id) {
                note.afk_accounts.push(id);
            }
        }
        write_note(path, note).await;
        state.afk.stop_all().await;
        if !state.afk.any_active() {
            break;
        }
    }
    tracing::info!(
        accounts = note.afk_accounts.len(),
        "AFK accounts stopped for the update"
    );
}

/// The install did not happen: the accounts the update stopped connect again now, in the same
/// staggered queue as "connect all".
fn resume_afk_now(app: &AppHandle, accounts: Vec<String>) {
    if accounts.is_empty() {
        return;
    }
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        let state = app.state::<AppState>();
        if let Err(error) = state.afk.connect_staggered(&accounts).await {
            tracing::warn!(%error, "AFK accounts not reconnected after a failed update");
        }
    });
}

/// Why installing failed (a closed word of `pl_content::UPDATE_CAUSES`), with the update when it is
/// still there to try again.
struct InstallFailed {
    kept: Option<(Update, Vec<u8>)>,
    cause: &'static str,
    details: String,
}

/// The closed word of an installer failure, as the updater said it.
fn install_fault(error: &tauri_plugin_updater::Error) -> InstallFault {
    use tauri_plugin_updater::Error as E;
    match error {
        E::Minisign(_)
        | E::Base64(_)
        | E::SignatureUtf8(_)
        | E::SignedVersionMismatch { .. }
        | E::MissingSignedVersion => InstallFault::Signature,
        E::Io(error) => InstallFault::io(error),
        E::InvalidUpdaterFormat | E::BinaryNotFoundInArchive => InstallFault::Format,
        E::TempDirNotOnSameMountPoint
        | E::PreviousAppNotRestored(_)
        | E::TempDirNotFound
        | E::FailedToDetermineExtractPath => InstallFault::Replace,
        E::DebInstallFailed | E::PackageInstallFailed => InstallFault::Package,
        E::AuthenticationFailed => InstallFault::Auth,
        _ => InstallFault::Other,
    }
}

/// Runs the installer on the main thread, as the plugin expects there: on Windows it starts the
/// NSIS installer through the shell (which restarts the launcher when done) and ends this process;
/// on macOS and Linux it replaces the app and the launcher restarts itself. It returns only when
/// nothing was installed.
async fn install(app: &AppHandle, update: Update, bytes: Vec<u8>) -> InstallFailed {
    let (sender, receiver) = tokio::sync::oneshot::channel();
    let handle = app.clone();
    let dispatched = app.run_on_main_thread(move || match update.install(&bytes) {
        Ok(()) => handle.restart(),
        Err(error) => {
            let fault = install_fault(&error);
            // Bytes that do not match the signature are never offered again: the next try
            // downloads anew.
            let kept = (fault != InstallFault::Signature).then_some((update, bytes));
            let _ = sender.send(InstallFailed {
                cause: fault.cause(),
                details: error.to_string(),
                kept,
            });
        }
    });
    if let Err(error) = dispatched {
        return InstallFailed {
            kept: None,
            cause: InstallFault::Dispatch.cause(),
            details: error.to_string(),
        };
    }
    receiver.await.unwrap_or_else(|_| InstallFailed {
        kept: None,
        cause: InstallFault::Dispatch.cause(),
        details: "the install was dropped before it ran".into(),
    })
}

/// Install the downloaded update and restart into it. Never under a running game; open AFK accounts
/// are stopped first (`on_step` says so) and connect again after the restart, as does the window
/// and `route`, the page the player is on. When installing fails the update is kept ("Tekrar
/// Deneyin" works) and the AFK accounts connect again at once.
#[tauri::command]
#[specta::specta]
pub async fn update_apply(
    app: AppHandle,
    state: State<'_, AppState>,
    route: Option<String>,
    on_step: Channel<UpdateStep>,
) -> CmdResult<()> {
    let Some((update, bytes)) = state.pending_update.lock().take() else {
        return Err(not_ready("no pending update"));
    };
    if game_active(&state) {
        *state.pending_update.lock() = Some((update, bytes));
        return Err(CmdError::new(
            "GUNCELLEME-OYUN",
            pick(
                "Oyun açıkken güncelleme kurulamaz. Oyundan çıkınca tekrar deneyin.",
                "The update can't be installed while the game is open. Try again after you quit the game.",
            ),
            "a game runs or is being prepared",
        ));
    }
    let path = note_path(&state);
    // The notes in the language the player reads now, from the channel file the update came from
    // (Tauri's updater keeps it whole); its `body` is that file's one `notes` text.
    let notes = pl_content::release_notes_in(&update.raw_json, pl_lang::Lang::current())
        .or_else(|| update.body.clone().filter(|notes| !notes.trim().is_empty()));
    let mut note = RestartNote {
        saved_at: pl_data::restart::now_ms(),
        version: update.version.clone(),
        notes,
        afk_accounts: Vec::new(),
        window_visible: window_on_screen(&app),
        route: route.as_deref().and_then(pl_data::restart::clean_route),
    };
    if state.afk.any_active() {
        let _ = on_step.send(UpdateStep::StoppingAfk);
        stop_afk(&state, &path, &mut note).await;
    } else {
        write_note(&path, &note).await;
    }
    let _ = on_step.send(UpdateStep::Installing);
    save_window_state(&app);

    let refused = install(&app, update, bytes).await;
    tracing::warn!(error = %refused.details, cause = refused.cause, "the update could not be installed");
    failed(UpdateStage::Install, refused.cause);
    pl_data::restart::discard(&path);
    resume_afk_now(&app, note.afk_accounts);
    match refused.kept {
        Some(pending) => {
            *state.pending_update.lock() = Some(pending);
            Err(install_error(refused.cause, refused.details))
        }
        None => Err(not_ready(&refused.details)),
    }
}

/// UPD-QUIT: the player quits (the close button, the tray's "Çıkış") while a downloaded update
/// waits and no game runs: it installs on the way out, without the restart, so the next start runs
/// it. Most players close the launcher rather than keep it in the tray, and an update that only
/// installed on a click left many installs versions behind. The installer shows its small progress
/// window, as for a click. The channel is asked first, as before any install (UPD-STALE): a stopped
/// rollout or a newer version drops the held one, an unreachable channel keeps it. Returns only
/// when nothing was installed; the launcher then exits as it would have.
#[cfg(windows)]
pub(crate) async fn install_on_quit(app: &AppHandle) {
    let state = app.state::<AppState>();
    if game_active(&state) {
        return;
    }
    let Some(channel) = PENDING_CHANNEL.lock().clone() else {
        return;
    };
    if LOOKED_CHANNEL.lock().as_deref() != Some(channel.as_str()) {
        return;
    }
    let Some(version) = state
        .pending_update
        .lock()
        .as_ref()
        .map(|(update, _)| update.version.clone())
    else {
        return;
    };
    let Ok(current) = semver::Version::parse(&app.package_info().version.to_string()) else {
        return;
    };
    // Out of sight at once (the tray's "Çıkış" leaves the window up): the page starts nothing
    // while the channel is asked.
    if let Some(window) = app.get_webview_window("main") {
        crate::shell::hide_main_window(&window);
    }
    if let Ok(Ok(Some(ChannelFile { release, .. }))) =
        tokio::time::timeout(QUIT_LOOK, fetch_channel(&state, &channel)).await
        && !release.still_offers(&current, rollout_bucket(&install_id(&state)), &version)
    {
        tracing::info!(
            held = %version,
            channel = %release.version,
            "the held update is no longer offered: not installed on the way out"
        );
        return;
    }
    // The player may have come back meanwhile (a second launch, the tray icon): a game being
    // prepared keeps the update for a later quit; a window on screen again restarts into it.
    if game_active(&state) {
        return;
    }
    let reopened = window_on_screen(app);
    let Some((update, bytes)) = state.pending_update.lock().take() else {
        return;
    };
    let path = note_path(&state);
    // The next start shows the notes once ("Yenilikler"), as after a click.
    let notes = pl_content::release_notes_in(&update.raw_json, pl_lang::Lang::current())
        .or_else(|| update.body.clone().filter(|notes| !notes.trim().is_empty()));
    let note = RestartNote {
        saved_at: pl_data::restart::now_ms(),
        version: update.version.clone(),
        notes,
        afk_accounts: Vec::new(),
        window_visible: reopened,
        route: None,
    };
    write_note(&path, &note).await;
    // `std::process::exit` follows: what the window-state plugin and the exit event would save
    // goes now (the updater's own last step clears the tray icon and the windows).
    save_window_state(app);
    crate::telemetry::flush();
    tracing::info!(%version, reopened, "installing the held update on the way out");
    let refused = install(app, update.restart_after_install(reopened), bytes).await;
    tracing::warn!(error = %refused.details, cause = refused.cause, "the update could not be installed on the way out");
    failed(UpdateStage::Install, refused.cause);
    pl_data::restart::discard(&path);
}

/// Takes the note an update left for this start (`pl_data::restart`): returns the AFK accounts to
/// connect again, keeps the UI's part for `update_restart_info` and decides whether the window
/// opens. A note older than ten minutes (an update that never finished) only keeps its notes.
pub fn take_restart_note(app: &AppHandle) -> Vec<String> {
    let state = app.state::<AppState>();
    let Some(note) = pl_data::restart::take(&note_path(&state)) else {
        return Vec::new();
    };
    let fresh = note.is_fresh_at(pl_data::restart::now_ms());
    let updated = note.version == app.package_info().version.to_string();
    tracing::info!(
        version = %note.version,
        updated,
        fresh,
        afk = note.afk_accounts.len(),
        "started after an update"
    );
    if fresh && note.window_visible {
        SHOW_AFTER_UPDATE.store(true, Ordering::Relaxed);
    }
    let info = RestartInfo {
        version: note.version,
        notes: note.notes.filter(|_| updated),
        route: note.route.filter(|_| fresh),
    };
    if info.notes.is_some() || info.route.is_some() {
        *AFTER_RESTART.lock() = Some(info);
    }
    if fresh { note.afk_accounts } else { Vec::new() }
}

/// The launcher waits in the tray: started at login (`--minimized`), unless this start follows an
/// update the player installed from the open window.
pub fn start_hidden() -> bool {
    crate::shell::start_minimized() && !SHOW_AFTER_UPDATE.load(Ordering::Relaxed)
}

/// What the update restart left for the UI: the new version's notes and the page to return to.
/// Taken once.
#[tauri::command]
#[specta::specta]
pub fn update_restart_info() -> Option<RestartInfo> {
    AFTER_RESTART.lock().take()
}

#[tauri::command]
#[specta::specta]
pub fn app_restart(app: AppHandle) {
    app.restart();
}
