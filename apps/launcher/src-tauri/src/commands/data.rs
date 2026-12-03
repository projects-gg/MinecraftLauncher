//! Settings → Veri: the data folder, its caches and logs, support bundles, moving the folder to
//! another disk, and "Launcher'ı sıfırla" ([`data_reset`], run by the next start: `crate::reset`).
//! The work itself lives in `pl_data`; this module adds the app's state, the progress channel and
//! the restart.
//!
//! A moved folder is found through a pointer file outside the data folder
//! (`<OS config>/gg.projects.launcher/location.json`; debug builds use their own identifier's
//! folder, see `crate::identity`), read by `state::default_root`. The old folder is deleted by
//! [`finish_pending_move`] once the launcher has run from the new one.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, SystemTime};

use parking_lot::Mutex;
use pl_data::bundle::{self, BundleEntry, BundleFolder, InstanceReport, SystemReport};
use pl_data::relocate::{self, MoveStage};
use pl_data::{CancellationToken, TargetProblem};
use pl_mc::instance::Instance;
use pl_mc::java::JavaSetting;
use serde::Serialize;
use tauri::ipc::Channel;
use tauri::{AppHandle, Manager, State};
use tauri_plugin_opener::OpenerExt;

use crate::error::{CmdError, CmdResult};
use crate::state::AppState;
use pl_lang::pick;

const LOCATION_FILE: &str = "location.json";
/// The old folder of a move is deleted only after the launcher has run this long from the new
/// one.
const FINISH_DELAY: Duration = Duration::from_secs(30);
/// What a support bundle includes.
const BUNDLE_LAUNCHER_LOG_AGE: Duration = Duration::from_secs(3 * 24 * 60 * 60);
const BUNDLE_GAME_LOGS: usize = 5;
const BUNDLE_CRASH_AGE: Duration = Duration::from_secs(14 * 24 * 60 * 60);
const BUNDLE_CRASH_REPORTS: usize = 10;
const SYSTEM_JAVA_TIMEOUT: Duration = Duration::from_secs(15);

/// Where the pointer to a moved data folder lives: outside the data folder, in the OS config
/// folder. Debug builds accept `PROJECTS_LAUNCHER_LOCATION_FILE` (tests on throwaway folders).
pub fn location_file() -> Option<PathBuf> {
    #[cfg(debug_assertions)]
    if let Some(file) =
        std::env::var_os("PROJECTS_LAUNCHER_LOCATION_FILE").filter(|file| !file.is_empty())
    {
        return Some(PathBuf::from(file));
    }
    location_file_of(&crate::identity::current().identifier)
}

/// The pointer file of the launcher with this app identifier (Tauri's app config folder name).
pub fn location_file_of(identifier: &str) -> Option<PathBuf> {
    dirs::config_dir().map(|dir| dir.join(identifier).join(LOCATION_FILE))
}

/// The data folder chosen with "Taşı", when there is one and it is reachable.
pub fn relocated_root() -> Option<PathBuf> {
    relocate::pointed_root(&location_file()?)
}

/// `PROJECTS_LAUNCHER_DATA_DIR` pins the data folder (portable installs, development).
pub(crate) fn pinned_by_environment() -> bool {
    std::env::var_os("PROJECTS_LAUNCHER_DATA_DIR").is_some_and(|dir| !dir.is_empty())
}

fn display(path: &Path) -> String {
    path.display().to_string()
}

// ---------------------------------------------------------------------------------------------
// Jobs: one cleanup or move at a time (a cleanup must not delete what a move is copying, and
// finishing an earlier move must not rewrite the pointer while a new move switches it).

pub(crate) enum DataJob {
    Cleaning,
    Moving(CancellationToken),
    /// Deleting the folders an earlier move left behind.
    Finishing,
    /// A reset was asked for and the launcher restarts to run it.
    Resetting,
}

/// The data job in progress, created on first use (no setup code needed).
#[derive(Default)]
pub struct DataJobs {
    current: Mutex<Option<DataJob>>,
}

fn data_jobs(app: &AppHandle) -> State<'_, DataJobs> {
    if app.try_state::<DataJobs>().is_none() {
        app.manage(DataJobs::default());
    }
    app.state::<DataJobs>()
}

/// Whether a data job (move, cleanup, finishing a move) is running.
pub(crate) fn job_running(app: &AppHandle) -> bool {
    data_jobs(app).current.lock().is_some()
}

/// Whether the data folder is being copied to a new place (or was copied and waits for the
/// restart). A game started meanwhile would write into the old folder, which is deleted after
/// the restart: its changes could be lost.
pub(crate) fn move_running(app: &AppHandle) -> bool {
    matches!(
        data_jobs(app).current.lock().as_ref(),
        Some(DataJob::Moving(_))
    )
}

/// A registered job; unregistered on drop.
pub(crate) struct JobGuard {
    app: AppHandle,
}

impl Drop for JobGuard {
    fn drop(&mut self) {
        data_jobs(&self.app).current.lock().take();
        crate::commands::cleanup::status_changed(&self.app);
    }
}

pub(crate) fn begin_job(app: &AppHandle, job: DataJob) -> CmdResult<JobGuard> {
    let jobs = data_jobs(app);
    let mut current = jobs.current.lock();
    if let Some(running) = current.as_ref() {
        let message = match running {
            DataJob::Moving(_) => pick(
                "Veri klasörü taşınıyor. Bitmesini bekleyin.",
                "The data folder is moving. Wait for it to finish.",
            ),
            DataJob::Cleaning => pick(
                "Temizlik sürüyor. Bitmesini bekleyin.",
                "A cleanup is running. Wait for it to finish.",
            ),
            DataJob::Finishing => pick(
                "Önceki taşıma tamamlanıyor. Biraz sonra tekrar deneyin.",
                "The last move is finishing. Try again in a bit.",
            ),
            DataJob::Resetting => pick(
                "Launcher sıfırlanmak için yeniden açılıyor.",
                "The launcher is restarting to reset.",
            ),
        };
        return Err(CmdError::new(
            "VERI-MESGUL",
            message,
            "another data job is running",
        ));
    }
    *current = Some(job);
    drop(current);
    crate::commands::cleanup::status_changed(app);
    Ok(JobGuard { app: app.clone() })
}

// ---------------------------------------------------------------------------------------------
// Overview, folder, cache

#[derive(Debug, Clone, Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct DataOverview {
    /// The data folder.
    pub root: String,
    pub cache_bytes: u64,
    pub logs_bytes: u64,
    /// Free space on the data folder's disk.
    pub free_bytes: Option<u64>,
    /// "Taşı" is possible (the folder is not pinned by the launch environment).
    pub movable: bool,
    /// A moved data folder that was not found at start (an unplugged disk): the default folder
    /// is used until it is back.
    pub unreachable: Option<String>,
}

/// Where the data lives and how much the caches and logs take (sizes are computed off the UI
/// thread).
#[tauri::command]
#[specta::specta]
pub async fn data_overview(state: State<'_, AppState>) -> CmdResult<DataOverview> {
    let root = state.root.clone();
    let usage = tauri::async_runtime::spawn_blocking(move || pl_data::usage::usage(&root))
        .await
        .map_err(CmdError::internal)?;
    let pinned = pinned_by_environment();
    let unreachable = location_file()
        .filter(|_| !pinned)
        .and_then(|file| relocate::read_pointer(&file))
        .filter(|pointer| !pointer.root.is_dir())
        .map(|pointer| display(&pointer.root));
    Ok(DataOverview {
        root: display(&state.root),
        cache_bytes: usage.cache_bytes,
        logs_bytes: usage.logs_bytes,
        free_bytes: usage.free_bytes,
        movable: !pinned,
        unreachable,
    })
}

#[tauri::command]
#[specta::specta]
pub async fn data_open_folder(app: AppHandle, state: State<'_, AppState>) -> CmdResult<()> {
    app.opener()
        .open_path(state.root.to_string_lossy(), None::<&str>)
        .map_err(|error| {
            CmdError::new(
                "KLASOR-ACILMADI",
                pick(
                    "Klasör açılamadı. Dosya gezgininden elle açabilirsiniz.",
                    "Couldn't open the folder. You can open it yourself in your file manager.",
                ),
                error.to_string(),
            )
        })
}

// ---------------------------------------------------------------------------------------------
// Support bundle

#[derive(Debug, Clone, Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct SupportBundleView {
    pub path: String,
    pub file_name: String,
    /// Where it was saved: "downloads" | "desktop" | "home".
    pub folder: String,
}

/// A zip for the support team in the user's Downloads (else Desktop): launcher logs of the last
/// three days, the last five game logs, recent crash reports, `sistem.txt` and `kurulumlar.txt`.
/// Everything is masked; accounts, AFK data and keychain contents are never included.
#[tauri::command]
#[specta::specta]
pub async fn data_support_bundle(
    app: AppHandle,
    state: State<'_, AppState>,
) -> CmdResult<SupportBundleView> {
    let Some((dir, folder)) = bundle::bundle_folder() else {
        return Err(CmdError::new(
            "DESTEK-KLASOR",
            pick(
                "Destek paketini kaydedecek bir klasör bulunamadı.",
                "No folder was found to save the support package in.",
            ),
            "no Downloads, Desktop or home folder",
        ));
    };
    let instances = match state.instances.list().await {
        Ok(list) => list,
        Err(error) => {
            tracing::warn!(%error, "support bundle: instances could not be listed");
            Vec::new()
        }
    };
    let game_dirs: Vec<(Instance, PathBuf)> = instances
        .into_iter()
        .filter_map(|instance| {
            let game_dir = state.instances.game_dir(&instance.id).ok()?;
            Some((instance, game_dir))
        })
        .collect();
    let now = jiff::Zoned::now();
    let report = SystemReport {
        created_at: now.strftime("%Y-%m-%d %H:%M (%:z)").to_string(),
        launcher_version: app.package_info().version.to_string(),
        debug_build: cfg!(debug_assertions),
        machine: Default::default(),
        data_dir: state.root.clone(),
        data_dir_free: None,
        secure_storage: !state.ephemeral_secrets,
        java: java_lines(&state).await,
    };
    let root = state.root.clone();
    let file_name = bundle::bundle_file_name(&now);

    let path = tauri::async_runtime::spawn_blocking(move || {
        let entries = bundle_entries(&root, report, &game_dirs);
        let path = bundle::unique_path(&dir, &file_name);
        bundle::write_bundle(&path, &entries).map(|count| (path, count))
    })
    .await
    .map_err(CmdError::internal)?
    .map(|(path, count)| {
        tracing::info!(path = %path.display(), entries = count, "support bundle created");
        path
    })
    .map_err(|error| {
        CmdError::new(
            "DESTEK",
            pick("Destek paketi oluşturulamadı. Diskte yer olduğundan emin olup tekrar deneyin.", "Couldn't create the support package. Make sure there's space on the disk and try again."),
            error.to_string(),
        )
    })?;
    Ok(SupportBundleView {
        file_name: path
            .file_name()
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_default(),
        path: display(&path),
        folder: match folder {
            BundleFolder::Downloads => "downloads",
            BundleFolder::Desktop => "desktop",
            BundleFolder::Home => "home",
        }
        .to_owned(),
    })
}

/// Every file of a support bundle (blocking: reads folders and system facts).
fn bundle_entries(
    root: &Path,
    mut report: SystemReport,
    game_dirs: &[(Instance, PathBuf)],
) -> Vec<BundleEntry> {
    let now = SystemTime::now();
    let logs = root.join(pl_data::usage::LOGS_DIR);
    report.machine = bundle::MachineInfo::collect();
    report.data_dir_free = pl_data::usage::free_space(root);

    let instances: Vec<InstanceReport> = game_dirs
        .iter()
        .map(|(instance, game_dir)| instance_report(instance, game_dir))
        .collect();
    let mut entries = vec![
        BundleEntry::text("sistem.txt", report.render()),
        BundleEntry::text("kurulumlar.txt", bundle::render_instances(&instances)),
    ];
    let file_name = |path: &Path| {
        path.file_name()
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_default()
    };
    for path in bundle::recent_launcher_logs(&logs, now, BUNDLE_LAUNCHER_LOG_AGE) {
        entries.push(BundleEntry::file(
            format!("launcher-kayitlari/{}", file_name(&path)),
            path,
        ));
    }
    for path in bundle::newest_game_logs(&logs, BUNDLE_GAME_LOGS) {
        entries.push(BundleEntry::file(
            format!("oyun-kayitlari/{}", file_name(&path)),
            path,
        ));
    }
    let labelled: Vec<(String, PathBuf)> = game_dirs
        .iter()
        .map(|(instance, game_dir)| (instance.name.clone(), game_dir.clone()))
        .collect();
    for (label, path) in
        bundle::recent_crash_reports(&labelled, now, BUNDLE_CRASH_AGE, BUNDLE_CRASH_REPORTS)
    {
        entries.push(BundleEntry::file(
            format!(
                "cokme-raporlari/{}/{}",
                bundle::zip_component(&label),
                file_name(&path)
            ),
            path,
        ));
    }
    entries
}

fn instance_report(instance: &Instance, game_dir: &Path) -> InstanceReport {
    let mut loader = match &instance.loader.version {
        Some(version) => format!("{:?} {version}", instance.loader.kind),
        None => format!("{:?}", instance.loader.kind),
    };
    if let Some(custom) = instance.custom_id() {
        loader.push_str(&format!(", özel sürüm {custom}"));
    }
    InstanceReport {
        name: instance.name.clone(),
        id: instance.id.clone(),
        minecraft: instance.mc_version.clone(),
        loader,
        pack: instance
            .managed_pack
            .as_ref()
            .map(|pack| format!("{} {}", pack.pack_id, pack.version)),
        java: match &instance.java {
            JavaSetting::Auto => "Otomatik".to_owned(),
            JavaSetting::Custom { path } => format!("Özel: {}", path.display()),
        },
        memory: format!("{}-{} MB", instance.memory.min_mb, instance.memory.max_mb),
        jvm_args: instance.jvm_args.clone(),
        mods: bundle::mod_files(game_dir),
    }
}

/// Javas the launcher can use: Mojang runtimes in the data folder, then system installs.
async fn java_lines(state: &AppState) -> Vec<String> {
    let mut lines = Vec::new();
    let runtimes = state.mc.dirs.runtimes();
    let components: Vec<String> = std::fs::read_dir(&runtimes)
        .map(|entries| {
            entries
                .filter_map(Result::ok)
                .filter(|entry| entry.file_type().is_ok_and(|t| t.is_dir()))
                .map(|entry| entry.file_name().to_string_lossy().into_owned())
                .collect()
        })
        .unwrap_or_default();
    for component in components {
        if let Some(java) = pl_mc::java::installed_runtime(&state.mc, &component).await {
            lines.push(format!(
                "Mojang {component}: Java {} ({:?}), {}",
                java.info.version,
                java.info.arch,
                java.path.display()
            ));
        }
    }
    match tokio::time::timeout(SYSTEM_JAVA_TIMEOUT, pl_mc::java::detect_system_javas()).await {
        Ok(found) => {
            for java in found {
                let vendor = java
                    .info
                    .vendor
                    .map(|vendor| format!(" {vendor}"))
                    .unwrap_or_default();
                lines.push(format!(
                    "Sistem: Java {}{vendor} ({:?}), {}",
                    java.info.version,
                    java.info.arch,
                    java.path.display()
                ));
            }
        }
        Err(_) => lines.push("Sistemdeki Java'lar zamanında taranamadı.".to_owned()),
    }
    lines
}

// ---------------------------------------------------------------------------------------------
// Moving the data folder

#[derive(Debug, Clone, Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct MovePlanView {
    pub from: String,
    /// The folder the data goes into (a `ProjectsLauncher` folder inside the picked one).
    pub target: String,
    pub total_bytes: u64,
    pub file_count: u64,
    /// Free space on the target disk.
    pub free_bytes: Option<u64>,
    pub enough_space: bool,
}

#[derive(Debug, Clone, Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct MoveProgressView {
    /// "scanning" | "copying" | "verifying"
    pub stage: String,
    pub done_bytes: u64,
    pub total_bytes: u64,
    pub done_files: u64,
    pub total_files: u64,
}

/// Moves need a quiet launcher: running games and AFK accounts keep files open, installs and
/// backups running in the background write files the copy would miss, and a pinned folder
/// (`PROJECTS_LAUNCHER_DATA_DIR`) would ignore the new place anyway.
fn ensure_can_move(app: &AppHandle, state: &AppState) -> CmdResult<()> {
    if pinned_by_environment() {
        return Err(CmdError::new(
            "TASI-SABIT",
            pick(
                "Bu kurulumda veri klasörünün yeri sabit, buradan taşınamaz.",
                "This install keeps the data folder in a fixed place, so it can't be moved from here.",
            ),
            "PROJECTS_LAUNCHER_DATA_DIR is set",
        ));
    }
    if state.games.lock().any() {
        return Err(CmdError::new(
            "TASI-OYUN",
            pick(
                "Oyun açıkken veri klasörü taşınamaz. Önce oyunu kapatın.",
                "You can't move the data folder while the game is open. Close the game first.",
            ),
            "a game is running",
        ));
    }
    if state.launch_cancel.lock().is_some() {
        return Err(CmdError::new(
            "TASI-HAZIRLIK",
            pick(
                "Oyun hazırlanırken veri klasörü taşınamaz. Bitmesini bekleyin.",
                "You can't move the data folder while a game is getting ready. Wait for it to finish.",
            ),
            "a launch is being prepared",
        ));
    }
    if state.afk.any_active() {
        return Err(CmdError::new(
            "TASI-AFK",
            pick(
                "AFK hesapları çalışırken veri klasörü taşınamaz. Önce hepsini durdurun.",
                "You can't move the data folder while AFK accounts are running. Stop them all first.",
            ),
            "AFK sessions are active",
        ));
    }
    if crate::commands::modrinth::jobs_running(app)
        || crate::commands::library::jobs_running(app)
        || crate::commands::java::job_running(app)
    {
        return Err(CmdError::new(
            "TASI-ISLEM",
            pick(
                "Arka planda bir kurulum ya da yedekleme sürüyor. Bitince tekrar deneyin.",
                "An install or backup is running in the background. Try again when it's done.",
            ),
            "a content or library job is running",
        ));
    }
    Ok(())
}

fn move_error(error: pl_data::Error) -> CmdError {
    use pl_data::Error as E;
    use std::io::ErrorKind;
    let details = error.to_string();
    let (code, message) = match &error {
        E::Cancelled => (
            "IPTAL",
            pick(
                "Taşıma iptal edildi. Verileriniz eski yerinde duruyor.",
                "Move cancelled. Your data is still in its old place.",
            ),
        ),
        E::Target { problem, .. } => match problem {
            TargetProblem::NotAbsolute | TargetProblem::NotAFolder => (
                "TASI-HEDEF",
                pick(
                    "Seçilen yer bir klasör değil. Başka bir klasör seçin.",
                    "That's not a folder. Pick another folder.",
                ),
            ),
            TargetProblem::Same => (
                "TASI-AYNI",
                pick(
                    "Verileriniz zaten bu klasörde.",
                    "Your data is already in this folder.",
                ),
            ),
            TargetProblem::InsideCurrent => (
                "TASI-ICERIDE",
                pick(
                    "Yeni yer, şu anki veri klasörünün içinde olamaz. Başka bir klasör seçin.",
                    "The new place can't be inside the current data folder. Pick another folder.",
                ),
            ),
            TargetProblem::ContainsCurrent => (
                "TASI-KAPSIYOR",
                pick(
                    "Yeni yer, şu anki veri klasörünü içeremez. Başka bir klasör seçin.",
                    "The new place can't contain the current data folder. Pick another folder.",
                ),
            ),
            TargetProblem::NotEmpty => (
                "TASI-DOLU",
                pick(
                    "Seçtiğiniz yerde içi dolu bir ProjectsLauncher klasörü var. Başka bir klasör seçin.",
                    "There's already a ProjectsLauncher folder with files in it there. Pick another folder.",
                ),
            ),
            TargetProblem::NotWritable => (
                "TASI-YAZILAMIYOR",
                pick(
                    "Seçtiğiniz klasöre yazılamıyor. Başka bir klasör seçin.",
                    "The launcher can't write to that folder. Pick another folder.",
                ),
            ),
        },
        E::NotEnoughSpace { .. } => (
            "TASI-YER",
            pick(
                "Seçtiğiniz diskte yeterli boş alan yok. Yer açın ya da başka bir disk seçin.",
                "That disk doesn't have enough free space. Free up space or pick another disk.",
            ),
        ),
        E::Mismatch { .. } => (
            "TASI-DOGRULAMA",
            pick(
                "Kopyalanan dosyalar doğrulanamadı. Verileriniz eski yerinde duruyor, tekrar deneyin.",
                "The copied files couldn't be checked. Your data is still in its old place. Try again.",
            ),
        ),
        E::Link { folder: true, .. } => (
            "TASI-BAGLANTI",
            pick(
                "Veri klasöründeki bir klasör bağlantısı yeni yerde oluşturulamadı. Verileriniz eski yerinde duruyor.",
                "A folder link in the data folder couldn't be made in the new place. Your data is still in its old place.",
            ),
        ),
        E::Link { folder: false, .. } => (
            "TASI-BAGLANTI",
            pick(
                "Veri klasöründeki bir dosya bağlantısı yeni yerde oluşturulamadı. Verileriniz eski yerinde duruyor.",
                "A file link in the data folder couldn't be made in the new place. Your data is still in its old place.",
            ),
        ),
        E::Io { source, .. } if source.kind() == ErrorKind::StorageFull => (
            "TASI-YER",
            pick(
                "Kopyalarken disk doldu. Verileriniz eski yerinde duruyor.",
                "The disk filled up while copying. Your data is still in its old place.",
            ),
        ),
        E::Io { source, .. } if source.kind() == ErrorKind::PermissionDenied => (
            "TASI-ERISIM",
            pick(
                "Bazı dosyalar kopyalanamadı, başka bir program kullanıyor olabilir. Diğer programları kapatıp tekrar deneyin. Verileriniz eski yerinde duruyor.",
                "Some files couldn't be copied. Another program may be using them. Close other programs and try again. Your data is still in its old place.",
            ),
        ),
        _ => (
            "TASI",
            pick(
                "Veri klasörü taşınamadı. Verileriniz eski yerinde duruyor.",
                "Couldn't move the data folder. Your data is still in its old place.",
            ),
        ),
    };
    CmdError::new(code, message, details)
}

/// Where "Veri Klasörünü Taşı" offers to move a data folder Java cannot read on this computer
/// (YOL-HARF, CRASH-DIAG): `<system drive>:\ProjectsLauncher`, or `ProjectsLauncher2` when that
/// one is taken. `None` when the folder has no such letters or cannot move from here (pinned by
/// `PROJECTS_LAUNCHER_DATA_DIR`).
#[tauri::command]
#[specta::specta]
pub fn data_move_suggestion(state: State<'_, AppState>) -> Option<String> {
    if pinned_by_environment() || !pl_mc::launch::ansi::foreign_path(&state.root) {
        return None;
    }
    let drive = std::env::var("SystemDrive")
        .ok()
        .filter(|drive| drive.len() == 2 && drive.ends_with(':') && drive.is_ascii())
        .unwrap_or_else(|| "C:".to_owned());
    relocate::suggested_target(Path::new(&format!("{drive}\\")), &state.root).map(|p| display(&p))
}

// ---------------------------------------------------------------------------------------------
// A disk too full for the game (DISK-ROOM)

/// What the toast of a disk too full for a download offers.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub enum RoomAdviceKind {
    /// "Yer Aç" (Settings → Veri, the cleanup), as before.
    Cleanup,
    /// "Veri Klasörünü Taşı" with `target` picked.
    Move,
    /// The launcher cannot make enough room: `short_bytes` more has to be freed on the disk.
    FreeUp,
}

#[derive(Debug, Clone, Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct RoomAdviceView {
    pub kind: RoomAdviceKind,
    /// Move: where the data folder goes (a `ProjectsLauncher` folder on `drive`).
    pub target: Option<String>,
    /// Move: that disk ("D:") and its free space.
    pub drive: Option<String>,
    pub free_bytes: Option<u64>,
    /// Free up: what has to be freed on the data folder's disk (unknown after a disk filled up
    /// part-way through a download).
    pub short_bytes: Option<u64>,
    /// Free up: the cleanup still frees a fair part of it ("Yer Aç").
    pub cleanup: bool,
    /// Free up: the system's storage settings can be opened ([`data_open_storage_settings`]).
    pub storage_settings: bool,
}

impl RoomAdviceView {
    fn cleanup() -> Self {
        Self {
            kind: RoomAdviceKind::Cleanup,
            target: None,
            drive: None,
            free_bytes: None,
            short_bytes: None,
            cleanup: true,
            storage_settings: false,
        }
    }
}

/// What helps a disk too full for a launch or an install (DISK-ROOM): the cleanup when it frees
/// what is missing, else moving the data folder to another disk of this computer that holds it
/// and the download, else how much has to be freed. `details` are the error's (a room check's
/// `not enough room: …` names the need and the free space) and `older_than_days` the cleanup's
/// threshold for old version sets (the player's setting). Windows only: macOS and Linux keep the
/// cleanup ("Yer Aç"). A data folder `PROJECTS_LAUNCHER_DATA_DIR` pins cannot move: it gets the
/// advice of a computer with no other disk (the cleanup, or how much to free with the storage
/// settings).
#[tauri::command]
#[specta::specta]
pub async fn data_room_advice(
    app: AppHandle,
    state: State<'_, AppState>,
    details: String,
    older_than_days: u32,
) -> CmdResult<RoomAdviceView> {
    if !cfg!(windows) {
        return Ok(RoomAdviceView::cleanup());
    }
    let root = state.root.clone();
    let needed = pl_data::room::room_in_details(&details).map(|(needed, _)| needed);
    let measured = root.clone();
    let free = tauri::async_runtime::spawn_blocking(move || {
        crate::commands::launch::free_space(&measured)
    })
    .await
    .ok()
    .flatten();
    let Some(free) = free else {
        return Ok(RoomAdviceView::cleanup());
    };
    // What Settings → Veri could free on that disk: old version sets, unused game files,
    // leftovers, and the launcher trash (it empties itself, but a full disk can empty it now).
    let sets_and_files =
        crate::commands::cleanup::cleanup_summary(app.clone(), state.clone(), older_than_days)
            .await
            .map_or(0, |summary| summary.reclaimable_bytes);
    let trash = crate::commands::cleanup::cleanup_trash(state.clone())
        .await
        .map_or(0, |trash| trash.bytes);
    let situation = pl_data::room::Situation {
        needed,
        free,
        reclaimable: sets_and_files.saturating_add(trash),
    };
    let movable = !pinned_by_environment();
    let advice = tauri::async_runtime::spawn_blocking(move || {
        let disks = pl_data::room::move_candidates(&root, movable);
        pl_data::room::advise(situation, &disks, &root, || pl_data::usage::dir_size(&root))
    })
    .await
    .map_err(CmdError::internal)?;
    tracing::info!(
        ?needed,
        free,
        reclaimable = situation.reclaimable,
        ?advice,
        "room advice for a full disk"
    );
    Ok(match advice {
        pl_data::room::Advice::Cleanup => RoomAdviceView::cleanup(),
        pl_data::room::Advice::Move { target, disk } => RoomAdviceView {
            kind: RoomAdviceKind::Move,
            target: Some(display(&target)),
            drive: Some(disk.label()),
            free_bytes: Some(disk.free),
            short_bytes: None,
            cleanup: false,
            storage_settings: false,
        },
        pl_data::room::Advice::FreeUp { short, cleanup } => RoomAdviceView {
            kind: RoomAdviceKind::FreeUp,
            target: None,
            drive: None,
            free_bytes: None,
            short_bytes: short,
            cleanup,
            storage_settings: true,
        },
    })
}

/// Windows' storage settings (DISK-ROOM's "Depolama Ayarları"): where the system shows what fills
/// the disk (temporary files, the recycle bin, apps) and frees it. Other systems: an error.
#[tauri::command]
#[specta::specta]
pub fn data_open_storage_settings(app: AppHandle) -> CmdResult<()> {
    let failed = |details: String| {
        CmdError::new(
            "DEPOLAMA-AYARLARI",
            pick(
                "Depolama ayarları açılamadı. Bilgisayarınızın ayarlarından yer açabilirsiniz.",
                "Couldn't open the storage settings. You can free up space in your system settings.",
            ),
            details,
        )
    };
    if !cfg!(windows) {
        return Err(failed("no storage settings page on this system".to_owned()));
    }
    app.opener()
        .open_url("ms-settings:storagesense", None::<&str>)
        .map_err(|error| failed(error.to_string()))
}

/// Checks the folder the user picked and estimates the move (size, free space). Nothing is
/// written yet.
#[tauri::command]
#[specta::specta]
pub async fn data_move_plan(
    app: AppHandle,
    state: State<'_, AppState>,
    picked: String,
) -> CmdResult<MovePlanView> {
    ensure_can_move(&app, &state)?;
    let current = state.root.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let target = relocate::resolve_target(&current, Path::new(&picked)).map_err(move_error)?;
        let manifest = relocate::scan(&current, &CancellationToken::new()).map_err(move_error)?;
        let free_bytes = pl_data::usage::free_space(&target);
        Ok(MovePlanView {
            from: display(&current),
            target: display(&target),
            total_bytes: manifest.bytes,
            file_count: manifest.files,
            free_bytes,
            enough_space: relocate::ensure_space(manifest.bytes, free_bytes).is_ok(),
        })
    })
    .await
    .map_err(CmdError::internal)?
}

/// Copies the data folder into the picked place with progress, verifies the copy, points the
/// launcher at it and restarts. Until the restart nothing in the old folder changes; on any
/// failure (or `data_move_cancel`) the partial copy is removed.
#[tauri::command]
#[specta::specta]
pub async fn data_move_start(
    app: AppHandle,
    state: State<'_, AppState>,
    picked: String,
    on_progress: Channel<MoveProgressView>,
) -> CmdResult<()> {
    ensure_can_move(&app, &state)?;
    let pointer_file = location_file().ok_or_else(|| {
        CmdError::new(
            "TASI-AYAR",
            pick(
                "Yeni yer kaydedilemiyor, bu bilgisayarda ayar klasörü bulunamadı.",
                "The new place can't be saved: no settings folder was found on this computer.",
            ),
            "no OS config folder",
        )
    })?;
    let cancel = CancellationToken::new();
    let job = begin_job(&app, DataJob::Moving(cancel.clone()))?;
    let current = state.root.clone();
    tracing::info!(from = %current.display(), %picked, "moving the data folder");

    let progress: relocate::ProgressFn = Arc::new(move |p| {
        let _ = on_progress.send(MoveProgressView {
            stage: match p.stage {
                MoveStage::Scanning => "scanning",
                MoveStage::Copying => "copying",
                MoveStage::Verifying => "verifying",
            }
            .to_owned(),
            done_bytes: p.copy.done_bytes,
            total_bytes: p.copy.total_bytes,
            done_files: p.copy.done_files,
            total_files: p.copy.total_files,
        });
    });
    let source = current.clone();
    let copy_cancel = cancel.clone();
    let report = tauri::async_runtime::spawn_blocking(move || {
        let target = relocate::resolve_target(&source, Path::new(&picked))?;
        relocate::copy_data_root(
            &source,
            &target,
            &copy_cancel,
            progress,
            &relocate::is_live_launcher_log,
        )
    })
    .await
    .map_err(CmdError::internal)?
    .map_err(|error| {
        tracing::warn!(%error, "data folder move failed");
        move_error(error)
    })?;

    // Something started meanwhile (the tray menu still works, an install was queued), or the
    // user cancelled at the last moment: the copy would miss what they write, so it goes.
    let late = ensure_can_move(&app, &state).err().or_else(|| {
        cancel
            .is_cancelled()
            .then(|| move_error(pl_data::Error::Cancelled))
    });
    if let Some(error) = late {
        discard_copy(report).await;
        return Err(error);
    }
    let (file, from, to) = (pointer_file, current.clone(), report.target.clone());
    let switched =
        tauri::async_runtime::spawn_blocking(move || relocate::switch_root(&file, &from, &to))
            .await
            .map_err(CmdError::internal)?;
    if let Err(error) = switched {
        discard_copy(report).await;
        return Err(CmdError::new(
            "TASI-GECIS",
            pick(
                "Yeni yer kaydedilemedi. Verileriniz eski yerinde duruyor.",
                "Couldn't save the new place. Your data is still in its old place.",
            ),
            error.to_string(),
        ));
    }
    tracing::info!(
        to = %report.target.display(),
        files = report.files,
        bytes = report.bytes,
        "data folder copied, restarting from the new place"
    );
    // No other data job until the restart; the UI shows the result for a moment first.
    std::mem::forget(job);
    let handle = app.clone();
    tauri::async_runtime::spawn(async move {
        tokio::time::sleep(Duration::from_millis(1500)).await;
        if crate::shell::quit_pending() {
            // The player closed the window during the copy: the launcher quits as it said it
            // would once the move was done, and its next start runs from the new place.
            tracing::info!("the window was closed during the move: quitting instead of restarting");
            crate::shell::quit(&handle);
        } else {
            handle.request_restart();
        }
    });
    Ok(())
}

async fn discard_copy(report: relocate::CopyReport) {
    let _ = tauri::async_runtime::spawn_blocking(move || {
        relocate::discard_copy(&report.target, report.created_target)
    })
    .await;
}

/// Stops a running move; its partial copy is removed and the data stays where it was.
#[tauri::command]
#[specta::specta]
pub fn data_move_cancel(app: AppHandle) {
    if let Some(DataJob::Moving(cancel)) = data_jobs(&app).current.lock().as_ref() {
        cancel.cancel();
    }
}

/// "Launcher'ı sıfırla": when nothing runs that writes what a reset removes, leaves the note for
/// the next start and restarts; that start runs the reset before anything opens the files
/// (`crate::reset`). What goes and what stays: `pl_data::reset`.
#[tauri::command]
#[specta::specta]
pub async fn data_reset(app: AppHandle, state: State<'_, AppState>) -> CmdResult<()> {
    if let Some(block) = reset_block(&app, &state) {
        return Err(block);
    }
    let job = begin_job(&app, DataJob::Resetting)?;
    let root = state.root.clone();
    tauri::async_runtime::spawn_blocking(move || crate::reset::request(&root))
        .await
        .map_err(CmdError::internal)?
        .map_err(|error| {
            CmdError::new(
                "SIFIRLA-YAZ",
                pick(
                    "Launcher sıfırlanamadı. Tekrar deneyin.",
                    "Couldn't reset the launcher. Try again.",
                ),
                error.to_string(),
            )
        })?;
    tracing::info!("reset asked: restarting to run it");
    // No other data job until the restart; the UI says it restarts for a moment first.
    std::mem::forget(job);
    let handle = app.clone();
    tauri::async_runtime::spawn(async move {
        tokio::time::sleep(Duration::from_millis(1200)).await;
        handle.request_restart();
    });
    Ok(())
}

/// What a reset must wait for: a game or AFK accounts (they write the logs and AFK folders it
/// removes) and the jobs that write the data folder.
fn reset_block(app: &AppHandle, state: &AppState) -> Option<CmdError> {
    let (code, message) = if state.games.lock().any() {
        (
            "SIFIRLA-OYUN",
            pick(
                "Sıfırlamak için önce oyunu kapatın.",
                "Close the game first, then reset.",
            ),
        )
    } else if state.launch_cancel.lock().is_some() {
        (
            "SIFIRLA-HAZIRLIK",
            pick(
                "Oyun hazırlanıyor. Bitince tekrar deneyin.",
                "A game is getting ready. Try again when it's done.",
            ),
        )
    } else if state.afk.any_active() {
        (
            "SIFIRLA-AFK",
            pick(
                "Sıfırlamak için önce AFK hesaplarını durdurun.",
                "Stop your AFK accounts first, then reset.",
            ),
        )
    } else if crate::commands::modrinth::jobs_running(app)
        || crate::commands::library::jobs_running(app)
        || crate::commands::java::job_running(app)
        || job_running(app)
    {
        (
            "SIFIRLA-ISLEM",
            pick(
                "Arka planda bir kurulum ya da yedekleme sürüyor. Bitince tekrar deneyin.",
                "An install or backup is running in the background. Try again when it's done.",
            ),
        )
    } else {
        return None;
    };
    Some(CmdError::new(code, message, "reset blocked"))
}

/// After a move: once the launcher has run a while from the new folder, the old ones are deleted
/// in the background and forgotten (see `pl_data::relocate::finish_move` for the safety rules).
/// Runs as a data job, so a new move cannot switch the pointer meanwhile; when another data job
/// runs, it waits for the next start.
pub fn finish_pending_move(app: &AppHandle) {
    let Some(file) = location_file().filter(|file| file.is_file()) else {
        return;
    };
    let root = app.state::<AppState>().root.clone();
    let handle = app.clone();
    tauri::async_runtime::spawn(async move {
        tokio::time::sleep(FINISH_DELAY).await;
        let Ok(_job) = begin_job(&handle, DataJob::Finishing) else {
            tracing::info!("another data job runs; the old data folder waits for the next start");
            return;
        };
        let default = crate::state::platform_default_root();
        let outcome = tauri::async_runtime::spawn_blocking(move || {
            relocate::finish_move(&file, &root, default.as_deref())
        })
        .await;
        match outcome {
            Ok(Ok(relocate::FinishOutcome::Finished {
                deleted,
                left,
                retry,
            })) => {
                for old in deleted {
                    tracing::info!(old = %old.display(), "deleted a data folder left behind by a move");
                }
                for kept in left {
                    tracing::warn!(old = %kept.folder.display(), reason = kept.reason, retry, "kept a data folder left behind by a move");
                }
            }
            Ok(Ok(relocate::FinishOutcome::NotStartedThere)) => {
                tracing::info!("not started from the moved data folder; finishing the move later");
            }
            Ok(Ok(relocate::FinishOutcome::Nothing)) => {}
            Ok(Err(error)) => tracing::warn!(%error, "could not finish the data folder move"),
            Err(error) => tracing::warn!(%error, "data folder move cleanup did not run"),
        }
    });
}
