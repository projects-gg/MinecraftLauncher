use std::collections::BTreeMap;
use std::future::Future;
use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::time::{Duration, Instant};

use pl_auth::FailureClass;
use pl_content::{PackManifest, PackState, plan_sync};
use pl_lang::pick;
use pl_mc::install::context::BACKGROUND_CONCURRENCY;
use pl_mc::install::space::{self, GameFiles, Target};
use pl_mc::install::{
    InstallOptions, InstallProgress, InstallStage, LaunchBar, LaunchPart, McContext,
    install_version,
};
use pl_mc::instance::Instance;
use pl_mc::launch::aot::{self, AotPlan};
use pl_mc::launch::{
    GameAccount, GameEvent, GameProcess, LaunchIdentity, QuickPlay, SpawnOptions, UserType,
    WorldEntry, build_launch_command,
};
use pl_net::{CancellationToken, VerifyMode};
use serde::Serialize;
use tauri::ipc::Channel;
use tauri::{AppHandle, Emitter, Manager, State};

use crate::commands::instances::{
    InstalledMarker, file_check_path, read_marker, request_file_check, write_marker,
};
use crate::commands::modcenter::ModsNoticeView;
use crate::commands::{modhealth, modrinth, official, versions};
use crate::error::{CmdError, CmdResult};
use crate::state::{AppState, RunningGame};

#[derive(Debug, Clone, Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct ProgressView {
    /// metadata | java | libraries | assets | client | natives | loader | pack | checking
    pub stage: String,
    /// The whole launch, 0–100, never going back (the stage's own figures are the fields below).
    pub percent: f64,
    pub done_files: u64,
    pub total_files: u64,
    pub bytes_per_sec: u64,
    pub eta_secs: Option<u64>,
}

#[derive(Debug, Clone, Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct CrashView {
    pub title: String,
    pub hint: String,
    pub actions: Vec<String>,
    pub mods: Vec<String>,
    pub log_file: Option<String>,
    pub crash_report: Option<String>,
    pub kind: pl_mc::launch::crash::CrashKind,
    pub instance_id: String,
    /// Mods the crash points at, strongest evidence first.
    pub suspects: Vec<crate::commands::modhealth::CrashSuspectView>,
    /// "Onar" has something to do.
    pub repairable: bool,
    /// The first strongly suspected mod that can be turned off ("Bu modu kapat").
    pub turn_off: Option<TurnOffView>,
    /// "Yeniden yükle" makes sense (a mod crash in a set with mods).
    pub reinstall: bool,
    /// Memory crashes: the maximum memory to retry with.
    pub memory: Option<MemoryAdviceView>,
    /// The JVM did not start because of the instance's own JVM arguments, and it has some:
    /// "Argümanları sıfırla ve tekrar dene" (`instance_set_jvm_args`).
    pub reset_jvm_args: bool,
    /// "Önceki Sürüme Dön" (REPAIR-RB): a suspect changed since the last game that worked, and
    /// the version that worked runs here (`mods_rollback`).
    pub rollback: Option<Box<crate::commands::rollback::RollbackOfferView>>,
    /// Why a suspect that changed since the last game that worked cannot go back.
    pub rollback_note: Option<Box<crate::commands::rollback::RollbackNoteView>>,
    /// What `crash_open_file` opens: the crash report, the JVM's fatal error log or the game's
    /// own log of the run.
    pub open_file: Option<pl_mc::launch::crash_file::CrashFileKind>,
    /// CRASH-HEAL: how many times in a row this crash happened (1 for a first one).
    pub repeated: u32,
    /// A native crash while the game loaded that is mostly a one-off: told so, "Tekrar Oyna" first.
    pub transient: bool,
    /// "Sorunlu Modu Bul" is offered (`crash_search_start`).
    pub search: bool,
    /// CRASH-JAVA: the step's change to the game's options (`step` as `options`), for the
    /// troubleshooter's copy of the dialog: `instance_crash_options_fix`.
    pub options_fix: Option<pl_mc::instance::OptionsFixOffer>,
    /// Advice the crash itself points at (CRASH-NATIVE): the dialog says it in place of the
    /// kind's hint, and of its title where it has its own.
    pub advice: Option<pl_mc::launch::crash::CrashAdvice>,
    /// CRASH-ENDS: what the dialog's main button does, or what is left to the player
    /// (`pl_mc::launch::crash::next_step`).
    pub step: pl_mc::launch::crash::CrashStep,
}

/// A mod the crash dialog can turn off.
#[derive(Debug, Clone, Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct TurnOffView {
    pub file: String,
    pub name: String,
}

/// "Belleği artır/düşür ve tekrar dene".
#[derive(Debug, Clone, Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct MemoryAdviceView {
    pub current_mb: u32,
    pub suggested_mb: u32,
    pub increase: bool,
}

/// Everything that happens between pressing OYNA and the game closing.
#[derive(Debug, Clone, Serialize, specta::Type)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum LaunchEventView {
    Progress(ProgressView),
    /// The network is unreachable: continuing with installed files only.
    Offline,
    Launching,
    /// The game process started; its window is not on screen yet ("Açılıyor").
    #[serde(rename_all = "camelCase")]
    Started {
        pid: Option<u32>,
        /// The launcher's number for this game (PLAY-AGAIN: several may run): the page names it
        /// to close it (`game_close`, `game_kill`) or to move it in game.
        game: u64,
        /// The first start with this version and loader: it takes longer (the loader prepares
        /// its caches, the computer reads every new file once).
        first_start: bool,
        /// The account it plays with: "Oyunda" for that account alone (PLAY-ACCT).
        account: GameAccount,
    },
    /// The game's window is on screen ("Oyunda"); sent once, never after the exit.
    WindowShown,
    #[serde(rename_all = "camelCase")]
    Exited {
        code: Option<i32>,
        runtime_secs: u64,
    },
    Crashed(CrashView),
    /// CRASH-HEAL: a start of "Sorunlu Modu Bul" ended (crashed, opened or said nothing): the
    /// dialog shows the search's next step (`crash_search_state`) instead of the crash help.
    #[serde(rename_all = "camelCase")]
    CrashSearch {
        instance_id: String,
    },
    Error(CmdError),
    /// `launch_cancel` stopped the launch before the game started (downloads and installs end,
    /// partial files go); the command bar simply returns to idle.
    Cancelled,
    /// The official pack moved to a new version during this launch.
    #[serde(rename_all = "camelCase")]
    PackUpdated {
        name: String,
        version: String,
        changelog: Option<String>,
        changed_files: u64,
    },
    /// Changes the player made in the mods folder were adopted, files could not be read, or the
    /// mods folder was installed again (a non-blocking notice; details in the mod center).
    ModsNotice(ModsNoticeView),
    /// The pack no longer offers this Minecraft version: the installed set was launched as it
    /// is. `recommended` is the version the pack recommends now.
    #[serde(rename_all = "camelCase")]
    PackVersionDropped {
        minecraft: String,
        recommended: Option<String>,
    },
    /// REPAIR-RB: the pack moved past the version of a mod that crashed the game, which the
    /// player had gone back from: the hold ended and the pack's new version is installed (told
    /// once). `names` are the mods' titles.
    PackRollbackEnded {
        names: Vec<String>,
    },
    /// "Devam et" into a world while a mod breaks the game's quick play into worlds and no overlay
    /// of this launcher opens it instead (`pl_mc::launch::world_entry`): the game starts on its
    /// title screen, where the player opens the world. `mods` names those mods.
    WorldFromTitle {
        mods: Vec<String>,
    },
    /// The mods would certainly stop the game: it was not started (the player chooses
    /// "Onar", "Yine de başlat" or "İptal").
    ModsBlocked(crate::commands::modhealth::ModCheckView),
    /// Before the mod check the launcher fixed what it may fix alone (PACK-EDIT): a pack mod a
    /// mod of the player's needs newer moved to that version, an extra copy of a mod installed
    /// twice was turned off ("Geri al": `mods_undo_duplicates`). The launch goes on.
    ModsAutoFixed(crate::commands::modhealth::AutoFixView),
    /// The instance's custom Java does not suit this game (too old for it or its mods, too new
    /// for a LaunchWrapper game, gone, not working): it was not started (the player chooses
    /// "Kur ve oyna", "Yine de dene" or cancels).
    JavaMismatch(crate::commands::java::JavaPromptView),
    /// Some mods will not work; the game starts anyway (shown once per set of warnings).
    ModsWarning(crate::commands::modhealth::ModCheckView),
    /// The official pack's mod keys clash in an older `options.txt`: it was not started (asked
    /// once per session; the player chooses "Düzelt" or "Yine de başlat").
    KeyClash(crate::commands::modhealth::ModCheckView),
    /// The session took screenshots (sent right before `Exited`). `recent` are the newest
    /// files (at most three, newest first) for thumbnails; their folder is allowed in the asset
    /// protocol.
    NewScreenshots {
        count: u32,
        recent: Vec<String>,
    },
    /// "Ekran görüntülerini panoya kopyala" could not put a new screenshot on the clipboard
    /// (sent once per session, during the game; the page shows a quiet notice).
    ScreenshotNotCopied,
}

/// Download preferences from Settings → İndirmeler, and how this launch starts.
#[derive(Debug, Clone, serde::Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct LaunchSettings {
    /// Files downloaded in parallel (clamped to 4..=48).
    pub concurrent_downloads: u32,
    /// Hash every game file before each launch (slower; catches corrupted files).
    pub verify_files: bool,
    /// Start even when the mod check finds problems that stop the game ("Yine de başlat").
    #[serde(default)]
    pub ignore_mod_issues: bool,
    /// "Devam et": join this world or server right away (1.20+; ignored by older versions).
    /// Wins over the instance's auto-join server.
    #[serde(default)]
    pub quick_play: Option<QuickPlay>,
    /// The answer to the Java question of the previous attempt ("Kur ve oyna", "Yine de dene").
    #[serde(default)]
    pub java: Option<crate::commands::java::JavaChoice>,
    /// Settings → Genel "Ekran görüntülerini panoya kopyala": each screenshot the game takes goes
    /// to the clipboard (`crate::shot_copy`).
    #[serde(default)]
    pub copy_screenshots: bool,
    /// Settings → Genel "Oyun içi katman" as the page shows it (`crate::overlay`): this launch's
    /// pack sync installs or removes the mod by it, and the game gets a bridge while it is on.
    #[serde(default)]
    pub overlay: Option<bool>,
    /// Settings → Genel "Sohbette emoji seçici" as the page shows it (CHAT-EMOJI): the mod's jar
    /// is also there for it alone.
    #[serde(default)]
    pub emoji: Option<bool>,
    /// The overlay's client tweaks as the page shows them (DIALOG-FOCUS): the mod's jar is there
    /// for them too, and the game gets the ones on (`crate::overlay::tweaks_arg`).
    #[serde(default)]
    pub tweaks: Option<pl_overlay::ClientTweaks>,
    /// The account to play with (its id) instead of the selected one: a game "Bağlan" closes and
    /// starts again keeps the account it played with (PLAY-ACCT). An account that is gone falls
    /// back to the selected one.
    #[serde(default)]
    pub account: Option<String>,
    /// AUTOJOIN: the Projects sub-server picked beside "Doğrudan sunucuya bağlan" for this
    /// instance (its id; none: the lobby). Its command comes from the signed config, and the game
    /// gets it only when OYNA joins the instance's own server with our overlay mod in place
    /// (`pl_overlay::route_pick`).
    #[serde(default)]
    pub route: Option<String>,
    /// CRASH-HEAL: a start of "Sorunlu Modu Bul" (`crate::commands::crash_heal`): the game plays
    /// in the search's own folder (the game folder without its worlds, its mods without the ones
    /// this start leaves out), without quick play or a recorded cache, and its result moves the
    /// search on.
    #[serde(default)]
    pub crash_search: bool,
}

/// One line of the running game's log, emitted as the `game-log` event.
#[derive(Debug, Clone, Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct GameLogEvent {
    pub instance_id: String,
    pub line: pl_mc::launch::LogLine,
}

fn stage_key(stage: InstallStage) -> &'static str {
    match stage {
        InstallStage::Loader => "loader",
        InstallStage::Metadata => "metadata",
        InstallStage::Java => "java",
        InstallStage::Libraries => "libraries",
        InstallStage::Assets => "assets",
        InstallStage::Client => "client",
        InstallStage::Natives => "natives",
        InstallStage::Done => "natives",
    }
}

/// The stage the command bar names: a download stage that fetched nothing (yet) only checks the
/// files already on disk (every launch of an installed game) and says "Dosyalar denetleniyor"
/// instead of "… indiriliyor".
fn stage_label(p: &InstallProgress) -> &'static str {
    let downloads = matches!(
        p.stage,
        InstallStage::Libraries | InstallStage::Assets | InstallStage::Client
    );
    if downloads && p.download.fetched_bytes == 0 {
        "checking"
    } else {
        stage_key(p.stage)
    }
}

/// A progress report for the command bar: the stage, its files, speed and time left, and the
/// launch's one overall percentage (`LaunchBar`: every part of the preparation fills its share
/// and the bar never moves back).
fn progress_view(p: &InstallProgress, bar: &LaunchBar) -> ProgressView {
    let d = p.download;
    let fraction = if d.total_bytes > 0 {
        d.done_bytes as f64 / d.total_bytes as f64
    } else if d.total_files > 0 {
        d.done_files as f64 / d.total_files as f64
    } else {
        0.0
    };
    let remaining = d.total_bytes.saturating_sub(d.done_bytes);
    // Loader progress counts steps (installer files and processors), not files to show.
    let files = if p.stage == InstallStage::Loader {
        (0, 0)
    } else {
        (d.done_files as u64, d.total_files as u64)
    };
    ProgressView {
        stage: stage_label(p).to_owned(),
        percent: bar.stage_percent(p.stage, fraction),
        done_files: files.0,
        total_files: files.1,
        bytes_per_sec: d.bytes_per_sec,
        eta_secs: (d.bytes_per_sec > 0 && remaining > 0).then(|| remaining / d.bytes_per_sec),
    }
}

/// Run a user hook (pre-launch / post-exit) with MultiMC-compatible environment variables.
async fn run_hook(command: &str, env: &BTreeMap<String, String>, cwd: &Path) -> Result<(), String> {
    #[cfg(windows)]
    let mut cmd = {
        let mut c = tokio::process::Command::new("cmd");
        c.arg("/C").arg(command);
        c
    };
    #[cfg(not(windows))]
    let mut cmd = {
        let mut c = tokio::process::Command::new("sh");
        c.arg("-c").arg(command);
        c
    };
    cmd.envs(env).current_dir(cwd).kill_on_drop(true);
    let status = tokio::time::timeout(Duration::from_secs(300), cmd.status())
        .await
        .map_err(|_| "the command did not finish within 5 minutes".to_owned())?
        .map_err(|e| e.to_string())?;
    if status.success() {
        Ok(())
    } else {
        Err(format!("the command exited with {status}"))
    }
}

/// A launch being prepared (`AppState::launch_cancel`): from OYNA until the game started or the
/// preparation ended. Cleanup and data moves wait while one exists; `launch_cancel` cancels it.
pub struct PreparingLaunch {
    id: u64,
    cancel: CancellationToken,
}

static NEXT_LAUNCH: AtomicU64 = AtomicU64::new(1);
/// The launcher's numbers for its games (`RunningGame::id`).
static NEXT_GAME: AtomicU64 = AtomicU64::new(1);
/// Screenshots announced after a game ended while other games of its folder still run.
static ANNOUNCED_SHOTS: std::sync::LazyLock<parking_lot::Mutex<pl_mc::gamefiles::AnnouncedShots>> =
    std::sync::LazyLock::new(Default::default);

/// How long a cancelled preparation step may take to stop by itself (removing its partial files)
/// before it is dropped.
const CANCEL_GRACE: Duration = Duration::from_millis(500);

/// The code of a launch (or a step of it) that was cancelled.
const CANCELLED: &str = "IPTAL";

fn cancelled() -> CmdError {
    CmdError::new(
        CANCELLED,
        pick("İşlem iptal edildi.", "Cancelled."),
        "launch cancelled",
    )
}

/// Stops the launch here when it was cancelled.
fn checkpoint(cancel: &CancellationToken) -> CmdResult<()> {
    if cancel.is_cancelled() {
        Err(cancelled())
    } else {
        Ok(())
    }
}

/// Where the time between OYNA and the game's start goes (LAUNCH-SPEED): every step's
/// milliseconds, written to the launcher's log as one line when the launch ends. Background
/// preparation keeps none.
pub(crate) struct LaunchClock {
    started: Instant,
    laps: parking_lot::Mutex<Laps>,
}

struct Laps {
    last: Instant,
    steps: Vec<(&'static str, u64)>,
}

impl LaunchClock {
    fn start() -> Self {
        let now = Instant::now();
        Self {
            started: now,
            laps: parking_lot::Mutex::new(Laps {
                last: now,
                steps: Vec::new(),
            }),
        }
    }

    /// The step `name` ended now (it began where the previous one ended).
    fn lap(&self, name: &'static str) {
        let now = Instant::now();
        let mut laps = self.laps.lock();
        let ms = now.saturating_duration_since(laps.last).as_millis() as u64;
        laps.last = now;
        laps.steps.push((name, ms));
    }

    fn report(&self, outcome: &str) {
        let steps = {
            let laps = self.laps.lock();
            laps.steps
                .iter()
                .map(|(name, ms)| format!("{name}={ms}"))
                .collect::<Vec<_>>()
                .join(" ")
        };
        tracing::info!(
            total_ms = self.started.elapsed().as_millis() as u64,
            %steps,
            outcome,
            "launch timings"
        );
    }
}

/// [`LaunchClock::lap`] for the steps shared with background preparation (no clock there).
fn lap(clock: Option<&LaunchClock>, name: &'static str) {
    if let Some(clock) = clock {
        clock.lap(name);
    }
}

/// Runs a preparation step that is safe to stop half-way (metadata, downloads, installs, a hook
/// process). Once the launch is cancelled the step gets [`CANCEL_GRACE`] to stop on its own
/// (the crates check the token) and is dropped after that, so a cancel never waits for a slow
/// request or a step without a token.
async fn step<T>(
    cancel: &CancellationToken,
    future: impl Future<Output = CmdResult<T>>,
) -> CmdResult<T> {
    tokio::pin!(future);
    tokio::select! {
        biased;
        result = &mut future => result,
        () = cancel.cancelled() => {
            let since = Instant::now();
            let stopped = tokio::time::timeout(CANCEL_GRACE, &mut future).await.is_ok();
            tracing::info!(
                stopped,
                after_ms = since.elapsed().as_millis() as u64,
                "cancelled preparation step ended"
            );
            Err(cancelled())
        }
    }
}

#[tauri::command]
#[specta::specta]
pub async fn launch_instance(
    app: AppHandle,
    state: State<'_, AppState>,
    instance_id: String,
    auto_join: bool,
    settings: LaunchSettings,
    on_event: Channel<LaunchEventView>,
) -> CmdResult<()> {
    let clock = LaunchClock::start();
    // Games already running stay (PLAY-AGAIN): the page asked whatever there was to ask.
    // A desktop shortcut or the tray can start a game while the data folder is being copied;
    // the game would write into the old folder, which goes after the restart.
    if crate::commands::data::move_running(&app) {
        return Err(CmdError::new(
            "TASI-SURUYOR",
            pick(
                "Veri klasörü taşınırken oyun başlatılamaz. Taşıma bitince tekrar deneyin.",
                "The game can't start while the data folder is moving. Try again when the move is done.",
            ),
            "the data folder is being moved",
        ));
    }
    // The page's switch wins over a push it may have missed: the pack sync below follows it.
    if let Some(on) = settings.overlay {
        crate::overlay::set_enabled(&app, on);
    }
    if let Some(on) = settings.emoji {
        crate::overlay::set_emoji(&app, on);
    }
    if let Some(tweaks) = settings.tweaks {
        crate::overlay::set_tweaks(&app, tweaks);
    }
    let cancel = CancellationToken::new();
    let id = NEXT_LAUNCH.fetch_add(1, Ordering::Relaxed);
    let previous = state.launch_cancel.lock().replace(PreparingLaunch {
        id,
        cancel: cancel.clone(),
    });
    if let Some(previous) = previous {
        previous.cancel.cancel();
    }
    crate::commands::cleanup::status_changed(&app);
    // Background preparation stops (what it finished, and its half-done files, are this launch's
    // head start) and a Java runtime update downloading in the background leaves the network to
    // the launch.
    crate::ahead::launch_starts(&app);
    crate::prepare::yield_to_launch(&app).await;
    crate::commands::java::yield_to_launch(&app).await;
    clock.lap("yield");
    let started = Instant::now();
    // On the heap: the preparation's future is the largest of every command (tens of KiB), and
    // Tauri's handler builds each command's future on the main thread's stack (build.rs).
    let result = Box::pin(prepare_and_spawn(
        &app,
        &state,
        &instance_id,
        auto_join,
        settings,
        &on_event,
        &cancel,
        &clock,
    ))
    .await;
    clock.report(match &result {
        Ok(()) => "done",
        Err(_) if cancel.is_cancelled() => "cancelled",
        Err(_) => "error",
    });
    {
        // Only this launch's own entry: a newer launch may have taken its place.
        let mut current = state.launch_cancel.lock();
        if current.as_ref().is_some_and(|launch| launch.id == id) {
            current.take();
        }
    }
    crate::commands::cleanup::status_changed(&app);
    // A launch that ended without a game lets background preparation go on after a while (a game
    // that started tells it when it closes).
    if !state.games.lock().any() {
        crate::prepare::launch_ended(&app);
    }
    match result {
        // A cancel is not an error: no error message, the command bar returns to idle.
        Err(_) if cancel.is_cancelled() => {
            tracing::info!(instance = %instance_id, after_ms = started.elapsed().as_millis() as u64, "launch cancelled");
            let _ = on_event.send(LaunchEventView::Cancelled);
            Ok(())
        }
        Err(error) => {
            let error = out_of_room(error, &state, &instance_id);
            let error = service_or_offline(error, &state, &instance_id).await;
            // Support reads why a launch failed in the launcher log: its code and its closed-word
            // cause only, never its details (paths with the account's name, CRASH-DIAG).
            tracing::warn!(
                instance = %instance_id,
                code = %error.code,
                kind = %error.usage_category(),
                after_ms = started.elapsed().as_millis() as u64,
                "launch failed"
            );
            // Usage data: only the error's code, or its finer closed-word cause (TELEMETRY, DL-CAUSE).
            crate::telemetry::launch_ended(Err(error.usage_category()));
            let _ = on_event.send(LaunchEventView::Error(error.clone()));
            Err(error)
        }
        // Usage data counts the game once its window shows or it ended by itself: a start the
        // player cancels meanwhile is none (TELEM-2221).
        Ok(()) => Ok(()),
    }
}

/// Launch failures a full disk can be behind: a write, a mod loader installer's step, a file
/// its installer should have made, Java, the pack's files.
const ROOM_SENSITIVE: [&str; 6] = ["DISK", "OYUN", "SUREC", "BULUNAMADI", "JAVA", "PAKET"];

/// A full disk shows up in many ways (a batch of downloads, a write deep in a mod loader's
/// installer, a step that only kept the text of what failed). A failure that says so, or one
/// that could come from it while the disk is (nearly) full now, tells the player to make room
/// ("Yer aç") instead.
fn out_of_room(error: CmdError, state: &AppState, instance_id: &str) -> CmdError {
    if error.code == CmdError::DISK_FULL || error.code == "IPTAL" {
        return error;
    }
    let said = pl_net::mentions_disk_full(&error.details);
    let full_now = || {
        let game_dir = state.instances.game_dir(instance_id).ok();
        [Some(state.mc.dirs.root().to_path_buf()), game_dir]
            .into_iter()
            .flatten()
            .any(|dir| free_space(&dir).is_some_and(space::nearly_full))
    };
    if said || (ROOM_SENSITIVE.contains(&error.code.as_str()) && full_now()) {
        tracing::warn!(code = %error.code, "launch failed on a full disk");
        CmdError::disk_full(error.details)
    } else {
        error
    }
}

/// Asked when a launch could not reach a server it needed (NET-OFFLINE): one of them answering tells
/// the internet works. Our own servers, and GitHub's copy of our content, which also carries the
/// pack's update where a network keeps projects.gg out (or while our CDN is down).
const INTERNET_PROBES: [&str; 3] = [
    "https://cdn.projects.gg/v1/index.json",
    "https://projects.gg/",
    "https://raw.githubusercontent.com/projects-gg/launcher-content/main/v1/index.json",
];

/// Whether the internet works now: a server answered just now, else one of [`INTERNET_PROBES`]
/// answers within a few seconds.
pub(crate) async fn internet_up(http: &pl_net::Http) -> bool {
    http.internet_up(&INTERNET_PROBES, Duration::from_secs(4))
        .await
}

/// Whether one of [`INTERNET_PROBES`] answers at this moment ([`internet_up`] also takes an answer
/// from just before, which is no proof when the line may have gone since).
async fn internet_answers(http: &pl_net::Http) -> bool {
    http.any_answers(&INTERNET_PROBES, Duration::from_secs(4))
        .await
}

/// AG-YOK (or the pack's PAKET-AG) while the internet works (NET-OFFLINE): one server was out of
/// reach, not the internet, and the error names whose (AG-SUNUCU) instead of sending the player to
/// check the connection.
async fn service_or_offline(error: CmdError, state: &AppState, instance_id: &str) -> CmdError {
    let offline = error.code == "AG-YOK" || error.code == CmdError::PACK_OFFLINE;
    if !offline || !internet_answers(&state.mc.http).await {
        return error;
    }
    let loader = state
        .instances
        .get(instance_id)
        .await
        .map_or(pl_mc::loaders::LoaderKind::Vanilla, |instance| {
            instance.loader.kind
        });
    tracing::warn!(
        kind = %error.usage_category(),
        "a server the launch needed is out of reach while the internet works"
    );
    error.service_unreachable(loader)
}

/// Free space where a launch writes (or the end-to-end stand-in of debug builds).
pub(crate) fn free_space(path: &Path) -> Option<u64> {
    space::free_space(path)
}

/// The files another installer put in place for `custom` that no server offers (CUSTOM-VER):
/// a missing one is fetched from Mojang's library server when it has it (old `launchwrapper`),
/// else the launch stops and says to install the version again (OptiFine's own jars).
async fn installer_files_present(
    ctx: &McContext,
    custom: &str,
    manifest: Option<&pl_mc::version::VersionManifest>,
    offline: bool,
    cancel: &CancellationToken,
) -> CmdResult<()> {
    let Some(manifest) = manifest.cloned() else {
        return Ok(());
    };
    let dirs = ctx.dirs.clone();
    let platform = ctx.platform.clone();
    let id = custom.to_owned();
    let files = tokio::task::spawn_blocking(move || {
        pl_mc::version::custom::installer_files(&dirs, &id, &manifest, &platform)
    })
    .await
    .map_err(CmdError::internal)?
    .map_err(CmdError::from)?;
    let missing: Vec<_> = files.into_iter().filter(|f| !f.path.is_file()).collect();
    let Some(first) = missing.first() else {
        return Ok(());
    };
    let details = format!("{} missing ({} in all)", first.name, missing.len());
    if offline {
        return Err(crate::commands::custom_versions::files_missing(details));
    }
    let items: Vec<pl_net::DownloadItem> = missing
        .iter()
        .map(|file| pl_net::DownloadItem::with_urls(file.urls.clone(), &file.path))
        .collect();
    let options = pl_net::DownloadOptions {
        cancel: cancel.clone(),
        ..pl_net::DownloadOptions::default()
    };
    match ctx.downloader.download_all(items, &options).await {
        Ok(_) => Ok(()),
        Err(error) if error.is_cancelled() => Err(pl_mc::Error::Cancelled.into()),
        Err(error) => {
            tracing::warn!(%error, %custom, "a file of another installer's version is missing");
            Err(crate::commands::custom_versions::files_missing(details))
        }
    }
}

/// Stops the launch before anything big is downloaded when a disk cannot hold what it still
/// needs: the game, its mod loader and Java in the data folder, the pack's files in the
/// instance folder (`DISK-DOLU`: how much is needed and how much is free; the command bar
/// offers "Yer aç"). A roomy disk costs one look at the version's file list; the files are only
/// checked when room is tight. A guess that fails (an unreadable file list, no answer from
/// Mojang) never stops a launch: a disk that fills up anyway is reported when it happens.
/// Background preparation (`ctx.background`) leaves [`space::BACKGROUND_RESERVE`] free and
/// guesses nothing: a disk or a download it cannot measure stops it.
async fn ensure_room(
    ctx: &McContext,
    instance: &Instance,
    loader_version: Option<&str>,
    manifest: Option<&pl_mc::version::VersionManifest>,
    pack: Option<&PackManifest>,
    game_dir: &Path,
    cancel: &CancellationToken,
) -> CmdResult<()> {
    let background = ctx.background;
    let check: fn(Target, Target) -> Option<space::Shortfall> = if background {
        space::background_shortfall
    } else {
        space::shortfall
    };
    let shared_free = free_space(ctx.dirs.root());
    let game_free = free_space(game_dir);
    if shared_free.is_none() && game_free.is_none() && !background {
        return Ok(());
    }
    let files = match instance.custom_id() {
        // Another installer's version (CUSTOM-VER): its chain as it is.
        Some(id) => GameFiles::for_custom(ctx, id, &instance.java, manifest).await,
        None => {
            GameFiles::for_launch(
                ctx,
                &instance.mc_version,
                instance.loader.kind,
                loader_version,
                &instance.java,
                manifest,
            )
            .await
        }
    };
    let files = match files {
        Ok(files) => files,
        Err(error) if background => return Err(error.into()),
        Err(error) => {
            tracing::warn!(%error, "room check skipped: the version's files are unknown");
            return Ok(());
        }
    };
    let roomy = files.upper_bound(ctx).await.is_some_and(|upper| {
        check(
            Target {
                free: shared_free,
                missing: upper,
            },
            Target {
                free: game_free,
                missing: pack.map_or(0, pack_upper_bound),
            },
        )
        .is_none()
    });
    if roomy {
        return Ok(());
    }
    let shared = match files.missing(ctx, cancel).await {
        Ok(bytes) => bytes,
        Err(_) if cancel.is_cancelled() => return Err(cancelled()),
        Err(error) if background => return Err(error.into()),
        Err(error) => {
            tracing::warn!(%error, "room check skipped: the missing files are unknown");
            return Ok(());
        }
    };
    let game = match pack {
        Some(manifest) => pack_missing(manifest, game_dir).await,
        None => 0,
    };
    let short = check(
        Target {
            free: shared_free,
            missing: shared,
        },
        Target {
            free: game_free,
            missing: game,
        },
    );
    tracing::info!(
        shared,
        game,
        ?shared_free,
        ?game_free,
        short = short.is_some(),
        background,
        "room on the disk checked"
    );
    match short {
        Some(short) => Err(CmdError::disk_short(
            short.needed,
            short.free,
            short.launch_details(),
        )),
        None => Ok(()),
    }
}

/// The pack's files as if none were installed (no file is read).
fn pack_upper_bound(manifest: &PackManifest) -> u64 {
    manifest.files.iter().map(|file| file.file_size).sum()
}

/// The pack files the coming sync downloads, planned as `official::sync_pack_files` plans them
/// (planning only reads). Nothing when the folder cannot be read: the sync reports that itself.
async fn pack_missing(manifest: &PackManifest, game_dir: &Path) -> u64 {
    let previous = PackState::load(game_dir).await.ok().flatten();
    let policy = crate::commands::modcenter::quick(game_dir, previous.as_ref()).await;
    match plan_sync(manifest, game_dir, previous.as_ref(), None, &policy).await {
        Ok(plan) => plan.bytes_to_come().await,
        Err(error) => {
            tracing::debug!(%error, "pack files not counted for the room check");
            0
        }
    }
}

/// Where the steps shared with background preparation report: the launch's channel, or the
/// background preparation (which keeps the notices for the instance's next launch).
pub(crate) type EventSink = Arc<dyn Fn(LaunchEventView) + Send + Sync>;

/// Who gets the game files ready.
#[derive(Clone, Copy)]
pub(crate) enum Readying<'a> {
    /// The player pressed OYNA: their download settings, the Java question, offline play. The
    /// launch holds the instance lock all along. The clock times its steps.
    Launch(&'a LaunchSettings, &'a LaunchClock),
    /// OYNA while another game runs in the instance's folder (PLAY-AGAIN): that game holds the
    /// folder's files, so nothing in it changes (no version switch, no pack step); the shared game
    /// files are only checked. As [`Readying::Launch`] otherwise.
    Beside(&'a LaunchSettings, &'a LaunchClock),
    /// Background preparation (`crate::prepare`): gentle downloads, a disk reserve, no questions
    /// and nothing without the network. It takes the instance lock only to change the instance
    /// (its version, its install marker, its pack's files); the shared game files download
    /// without it, so the instance page and mod changes never wait for them.
    Background {
        lock: &'a Arc<tokio::sync::Mutex<()>>,
    },
}

/// The game files in place: what the launch command is built from.
pub(crate) struct ReadyGame {
    pub resolved: pl_mc::version::ResolvedVersion,
    pub installed: pl_mc::install::InstalledVersion,
}

/// Background preparation stopped: the network is gone (there is nothing to fetch then).
pub(crate) const OFFLINE: &str = "CEVRIMDISI";
/// Background preparation stopped: the instance's version changed while its files downloaded.
pub(crate) const CHANGED: &str = "KURULUM-DEGISTI";
/// A launch straight into a world another game has open (PLAY-AGAIN): nothing started.
pub(crate) const WORLD_OPEN: &str = "DUNYA-ACIK";

/// The instance lock, unless the preparation is cancelled first.
async fn take_lock<'a>(
    lock: &'a tokio::sync::Mutex<()>,
    cancel: &CancellationToken,
) -> CmdResult<tokio::sync::MutexGuard<'a, ()>> {
    tokio::select! {
        _ = cancel.cancelled() => Err(cancelled()),
        guard = lock.lock() => Ok(guard),
    }
}

/// A step failed because the network is gone or broke on the way.
fn network_lost(error: &CmdError) -> bool {
    error.code == "AG-YOK"
        || error.code == CmdError::PACK_OFFLINE
        || error.code == CmdError::CONNECTION_DROPPED
}

/// Steps 1 and 2 of a launch and the pack's files, shared with background preparation: version
/// metadata, the official pack's version, the mod loader, the game files with Java, the pack sync.
/// No account, no mod check, no process. A launch holds the instance lock; background preparation
/// takes it where it changes the instance. `Ok(None)`: the launch stopped for the Java question
/// (never in the background).
///
/// Without internet a launch starts what is installed. The steps find that out themselves when they
/// ask for Mojang's list. A network that goes later (or a list a look ahead confirmed, which is not
/// asked for) is met by the downloads, which wait for a broken line far longer than a player with a
/// playable game should: so the launch watches the line beside the steps, stops them once it is
/// gone and runs them again offline. A server that gives nothing while the internet works ends the
/// same way: the update waits, the installed game starts. A game that was never installed has
/// nothing to start with and keeps the downloads' patience and their error.
pub(crate) async fn ready_game_files(
    app: &AppHandle,
    state: &AppState,
    instance: &mut Instance,
    dirs: (&Path, &Path),
    readying: Readying<'_>,
    sink: &EventSink,
    cancel: &CancellationToken,
) -> CmdResult<Option<ReadyGame>> {
    let gone = Gone::default();
    let players = matches!(readying, Readying::Launch(..) | Readying::Beside(..));
    if !players || !playable(instance, dirs).await {
        // On the heap, once: the launch's largest future (see `launch_instance`).
        return Box::pin(ready_steps(
            app, state, instance, dirs, readying, &gone, sink, cancel,
        ))
        .await;
    }
    let attempt = cancel.child_token();
    let mut lost = false;
    let first = {
        let mut steps = Box::pin(ready_steps(
            app, state, instance, dirs, readying, &gone, sink, &attempt,
        ));
        tokio::select! {
            biased;
            done = &mut steps => done,
            () = internet_goes(&state.mc.http, &gone) => {
                tracing::warn!("the internet went during the launch: its downloads stop");
                lost = true;
                // The steps end as for a cancel: nothing is dropped while it changes files.
                attempt.cancel();
                steps.await
            }
        }
    };
    let error = match first {
        Err(error) if !cancel.is_cancelled() && !gone.known() => error,
        first => return first,
    };
    // A failure of its own (a wrong checksum, a full disk, a file that is not there) stays one.
    if !(network_lost(&error) || lost && error.code == CANCELLED) {
        return Err(error);
    }
    let server_only = !lost && internet_answers(&state.mc.http).await;
    if server_only {
        // A launch the player had check its files, or set Java up, needs that server.
        let needed = match readying {
            Readying::Launch(settings, _) | Readying::Beside(settings, _) => {
                settings.verify_files
                    || settings.java == Some(crate::commands::java::JavaChoice::Install)
            }
            Readying::Background { .. } => true,
        };
        if needed || file_check_path(dirs.0).is_file() {
            return Err(error);
        }
        tracing::warn!(
            kind = %error.usage_category(),
            "a server is out of reach while the internet works: going on with what is installed"
        );
    } else {
        tracing::warn!(code = %error.code, "no internet: going on with what is installed");
    }
    gone.set(!server_only);
    let ready = Box::pin(ready_steps(
        app, state, instance, dirs, readying, &gone, sink, cancel,
    ))
    .await;
    if server_only && ready.is_ok() {
        // Told to nobody but usage data: the player's connection is fine, the next launch asks for
        // the update again (TELEM-2221).
        crate::telemetry::failed(error.usage_category());
    }
    ready
}

/// What a launch knows about its line while it goes on with what is installed.
#[derive(Default)]
struct Gone {
    /// Nothing is asked for any more.
    known: AtomicBool,
    /// The internet itself is gone: the player is told.
    internet: AtomicBool,
}

impl Gone {
    fn known(&self) -> bool {
        self.known.load(Ordering::Relaxed)
    }

    fn internet(&self) -> bool {
        self.internet.load(Ordering::Relaxed)
    }

    fn set(&self, internet: bool) {
        self.internet.store(internet, Ordering::Relaxed);
        self.known.store(true, Ordering::Relaxed);
    }
}

/// Whether the instance has a set of game files (and its pack's) that starts without the network.
async fn playable(instance: &Instance, (instance_dir, game_dir): (&Path, &Path)) -> bool {
    if instance.managed_pack.is_some() {
        return official::installed_set(instance_dir, game_dir)
            .await
            .is_some();
    }
    read_marker(instance_dir).is_some_and(|marker| marker.matches(instance))
}

/// How long nothing comes from any server before a launch asks whether the internet is gone.
const QUIET_LINE: Duration = Duration::from_secs(3);

/// Returns once the internet is gone, unless the steps found that out already.
async fn internet_goes(http: &pl_net::Http, gone: &Gone) {
    http.internet_gone(&INTERNET_PROBES, QUIET_LINE, Duration::from_secs(4))
        .await;
    if gone.known() {
        std::future::pending::<()>().await;
    }
}

/// The steps of [`ready_game_files`]. `gone`: nothing is asked for (and the player is told when it
/// is the internet that went); set when the steps find that out themselves.
#[allow(clippy::too_many_arguments)]
async fn ready_steps(
    app: &AppHandle,
    state: &AppState,
    instance: &mut Instance,
    (instance_dir, game_dir): (&Path, &Path),
    readying: Readying<'_>,
    gone: &Gone,
    sink: &EventSink,
    cancel: &CancellationToken,
) -> CmdResult<Option<ReadyGame>> {
    let known_gone = gone.known();
    let (settings, background_lock, beside, clock) = match readying {
        Readying::Launch(settings, clock) => (Some(settings), None, false, Some(clock)),
        Readying::Beside(settings, clock) => (Some(settings), None, true, Some(clock)),
        Readying::Background { lock } => (None, Some(lock), false, None),
    };
    // A data folder whose path has a letter the system's code page lacks: Java cannot run the game
    // from it (it loads its own native libraries and the game's by paths read in that code page,
    // short 8.3 names or not), so nothing is downloaded and OYNA offers to move it (CRASH-DIAG).
    if pl_mc::launch::ansi::foreign_path(&state.root) {
        return Err(CmdError::path_letters(format!(
            "the data folder's path has letters the system code page lacks: {}",
            state.root.display()
        )));
    }
    let background_ctx;
    let ctx = match settings {
        Some(_) => &state.mc,
        None => {
            background_ctx = state.mc.for_background();
            &background_ctx
        }
    };
    let launcher_version = app.package_info().version.to_string();
    // Background: the instance lock while the instance may change (a switch finishing, the pack's
    // version followed).
    let mut background_guard = match background_lock {
        Some(lock) => Some(take_lock(lock, cancel).await?),
        None => None,
    };
    // Beside a running game of this folder its files stay as that game started with them.
    if !beside {
        versions::ensure_switch_finished(state, instance).await?;
    }
    checkpoint(cancel)?;
    lap(clock, "switch");
    // The player's launch: the mods folder is read while the lists and the game's files are seen to
    // (the pack sync below waits for what is still being read), and lists their servers confirmed a
    // moment ago are taken as they are (crate::ahead).
    let (versions_known, content_known) = if !known_gone && settings.is_some() && !beside {
        let mods = game_dir.join("mods");
        drop(tokio::task::spawn_blocking(move || {
            pl_mc::mods::scan::ModScanner::shared().scan_dir(&mods);
        }));
        let pack = instance.managed_pack.is_some();
        step(cancel, async {
            Ok(crate::ahead::confirmed(app, state, pack).await)
        })
        .await?
    } else {
        (false, false)
    };

    // 1. Version metadata, falling back to offline mode when the network is gone. The player's
    //    launch of a managed instance refreshes the pack's content at the same time (two round
    //    trips at once, LAUNCH-SPEED); offline, the pack follows the cached content as before.
    let manifest_step = step(cancel, async {
        if versions_known || known_gone {
            let saved = pl_mc::version::manifest::load_manifest(ctx, true).await;
            if known_gone || saved.is_ok() {
                return Ok(saved.map(|manifest| (manifest, None)));
            }
        }
        Ok(pl_mc::version::manifest::ask_for_manifest(ctx)
            .await
            .map(|asked| (asked.manifest, asked.saved)))
    });
    let (fetched, refreshed) = if settings.is_some() && !beside && instance.managed_pack.is_some() {
        let (fetched, refreshed) = tokio::join!(
            manifest_step,
            step(cancel, async {
                Ok(official::latest(state, content_known || known_gone).await)
            }),
        );
        (fetched?, Some(refreshed?))
    } else {
        (manifest_step.await?, None)
    };
    let (manifest, unreachable) = match fetched {
        Ok((manifest, saved)) => (Some(manifest), saved.filter(pl_mc::Error::is_offline)),
        Err(e) if e.is_offline() => (None, Some(e)),
        Err(e) => return Err(e.into()),
    };
    if settings.is_none() && manifest.is_none() {
        return Err(CmdError::new(OFFLINE, "", "the network is gone"));
    }
    // NET-OFFLINE: Mojang's list out of reach while the internet works (another server answers) is
    // not "no internet". With a saved list the launch goes on as ever (a pack update does not come
    // from Mojang); with none it goes on with the installed files, without the toast that says the
    // internet is gone, and a file it then misses tells whose server failed (AG-SUNUCU).
    let mut offline = known_gone || manifest.is_none();
    if !known_gone && let Some(error) = &unreachable {
        if step(cancel, async { Ok(internet_answers(&ctx.http).await) }).await? {
            tracing::warn!(
                %error,
                saved_list = manifest.is_some(),
                "Mojang's version list is out of reach, the internet works"
            );
        } else {
            if settings.is_none() {
                return Err(CmdError::new(OFFLINE, "", "the network is gone"));
            }
            tracing::warn!(%error, "no internet: going on with what is installed");
            offline = true;
            gone.set(true);
        }
    }
    if gone.internet() {
        sink(LaunchEventView::Offline);
    }
    lap(clock, "manifest");

    // Official pack: Minecraft and loader versions follow the family member of the instance's
    // version. Not beside a running game of this folder: its pack's files are in use (they move
    // with the next launch after it).
    let pack = if beside {
        None
    } else {
        let prepared = match refreshed {
            Some(content) => {
                let content = if offline {
                    official::latest(state, true).await
                } else {
                    content
                };
                step(
                    cancel,
                    official::prepare_pack_from(
                        state,
                        instance,
                        (instance_dir, game_dir),
                        offline,
                        content,
                        &launcher_version,
                    ),
                )
                .await?
            }
            None => {
                step(
                    cancel,
                    official::prepare_pack(
                        state,
                        instance,
                        (instance_dir, game_dir),
                        offline,
                        &launcher_version,
                    ),
                )
                .await?
            }
        };
        if prepared.content_changed {
            let _ = app.emit("content-changed", ());
        }
        if let Some(dropped) = prepared.dropped {
            sink(LaunchEventView::PackVersionDropped {
                minecraft: dropped.minecraft,
                recommended: dropped.recommended,
            });
        }
        prepared.manifest
    };
    lap(clock, "pack");
    // An instance an import gave another launcher's names for its versions takes the names the
    // sources know (VER-MISS: SURUM-YOK, BULUNAMADI.loader-version).
    if !beside {
        crate::commands::version_repair::repair_instance_version(
            state,
            instance,
            manifest.as_ref(),
        )
        .await;
    }
    // Background: the shared game files download without the instance lock (what the instance
    // follows now tells a change made meanwhile).
    drop(background_guard.take());
    let followed = background_lock.is_some().then(|| instance.clone());

    let marker = read_marker(instance_dir);
    // A crash that named damaged files has this launch check every file by its hash, as a first
    // install does (CRASH-DIAG); not beside a running game of this folder (its files are in use).
    let check_files = !beside && file_check_path(instance_dir).is_file();
    let first_install = check_files || marker.as_ref().is_none_or(|m| !m.matches(instance));

    // One bar over the parts this launch runs, in order.
    // Another installer's version (CUSTOM-VER) brings its loader: the launcher installs none.
    let modded = instance.manages_loader();
    let installs_java = settings
        .is_some_and(|s| s.java == Some(crate::commands::java::JavaChoice::Install))
        && matches!(instance.java, pl_mc::java::JavaSetting::Custom { .. });
    let parts: Vec<LaunchPart> = [
        installs_java.then_some(LaunchPart::Java),
        modded.then_some(LaunchPart::Loader),
        Some(LaunchPart::Game),
        pack.is_some().then_some(LaunchPart::Pack),
    ]
    .into_iter()
    .flatten()
    .collect();
    let bar = Arc::new(LaunchBar::new(&parts));

    let events = Arc::clone(sink);
    let progress_bar = Arc::clone(&bar);
    let progress: pl_mc::install::InstallProgressFn = Arc::new(move |p: InstallProgress| {
        events(LaunchEventView::Progress(progress_view(&p, &progress_bar)));
    });

    // A custom Java that does not suit this game is asked about before anything is downloaded;
    // "Kur ve oyna" switches the instance here and the launch goes on. The background leaves
    // the question to the launch (and the instance's Java as it is).
    if let Some(settings) = settings {
        let java_gate = step(
            cancel,
            crate::commands::java::prelaunch(
                app,
                state,
                instance,
                manifest.as_ref(),
                settings.java,
                &progress,
                cancel,
            ),
        )
        .await?;
        if let crate::commands::java::JavaGate::Ask(prompt) = java_gate {
            sink(LaunchEventView::JavaMismatch(prompt));
            return Ok(None);
        }
    }
    lap(clock, "java_check");
    let concurrency = ctx.concurrency(settings.map_or(BACKGROUND_CONCURRENCY, |s| {
        s.concurrent_downloads.clamp(4, 48) as usize
    }));
    let verify_files = settings.is_some_and(|s| s.verify_files);
    let install_options = |verify: VerifyMode| InstallOptions {
        java: instance.java.clone(),
        offline,
        verify: if known_gone && !gone.internet() {
            // Only a server is out of reach: a damaged file is still told, not started with.
            VerifyMode::Size
        } else if offline {
            VerifyMode::Exists
        } else if verify_files {
            VerifyMode::Full
        } else {
            verify
        },
        game_dir: Some(game_dir.to_path_buf()),
        concurrency,
        cancel: cancel.clone(),
        progress: Some(progress.clone()),
    };

    // The mod loader version to install: the instance's, else the newest stable one.
    let loader_version = match instance.loader.kind {
        _ if !modded => None,
        kind => Some(match &instance.loader.version {
            Some(v) if !v.trim().is_empty() => v.clone(),
            _ => step(cancel, async {
                pl_mc::loaders::list_loader_versions(ctx, kind, &instance.mc_version)
                    .await
                    .map_err(CmdError::from)
            })
            .await?
            .into_iter()
            .find(|v| v.stable)
            .map(|v| v.version)
            .ok_or_else(|| {
                crate::commands::version_repair::loader_unavailable(kind, &instance.mc_version)
            })?,
        }),
    };
    lap(clock, "loader_list");

    // Before anything big is downloaded: room on the disk for what this launch still needs.
    if !offline {
        step(
            cancel,
            ensure_room(
                ctx,
                instance,
                loader_version.as_deref(),
                manifest.as_ref(),
                pack.as_ref(),
                game_dir,
                cancel,
            ),
        )
        .await?;
    }
    lap(clock, "room");

    // Mod loaders install their profile (and run Forge/NeoForge installer steps) first. Fabric's
    // and Quilt's game files are left to the install below, so they are checked once.
    if modded {
        bar.enter(LaunchPart::Loader);
    }
    // A loader version the loader's source does not have (another launcher's name for it) is
    // replaced by its newest; the instance keeps that once its files are in place (VER-MISS).
    let mut replaced_loader = None;
    let version_id = match (instance.custom_id(), &loader_version) {
        (Some(custom), _) => custom.to_owned(),
        (None, None) => instance.mc_version.clone(),
        (None, Some(loader_version)) => {
            let verify = if first_install {
                VerifyMode::Full
            } else {
                VerifyMode::Size
            };
            let (id, replaced) = step(
                cancel,
                crate::commands::version_repair::install_loader_profile_or_newest(
                    ctx,
                    instance,
                    loader_version,
                    offline,
                    || install_options(verify),
                ),
            )
            .await?;
            replaced_loader = replaced;
            id
        }
    };
    lap(clock, "loader");

    bar.enter(LaunchPart::Game);
    let resolved = step(cancel, async {
        pl_mc::version::resolve::resolve_version(ctx, &version_id, manifest.as_ref())
            .await
            .map_err(|error| match (&error, instance.custom_id()) {
                (pl_mc::Error::VersionNotFound(_), Some(custom)) => {
                    crate::commands::custom_versions::missing(custom)
                }
                _ => CmdError::from(error),
            })
    })
    .await?;
    lap(clock, "resolve");
    // Another installer's version (CUSTOM-VER) must still read as itself (a copied folder whose
    // JSON names the original would run the original's files), and its own game jar is the
    // installer's: used as it is when there, never replaced by the Mojang jar it inherits.
    let resolved = match (instance.custom_id(), manifest.as_ref()) {
        (Some(custom), Some(manifest)) => {
            if resolved.id != custom
                || !pl_mc::version::custom::chain_reads(&ctx.dirs, custom, manifest)
            {
                return Err(crate::commands::custom_versions::missing(custom));
            }
            pl_mc::version::custom::keep_installer_jar(&ctx.dirs, resolved, manifest)
        }
        _ => resolved,
    };
    // Another installer's version (CUSTOM-VER): the files it put in place that no server offers
    // are looked for before anything is downloaded.
    if let Some(custom) = instance.custom_id() {
        step(
            cancel,
            installer_files_present(ctx, custom, manifest.as_ref(), offline, cancel),
        )
        .await?;
    }

    // 2. Install / verify files. Full hashing only on first install; size checks otherwise
    //    (Forge and NeoForge installs above already verified their files, so a size check
    //    suffices then).
    let verify = if check_files
        || (first_install && (!modded || pl_mc::loaders::profile_only(instance.loader.kind)))
    {
        VerifyMode::Full
    } else {
        VerifyMode::Size
    };
    let installed = step(cancel, async {
        install_version(ctx, &resolved, install_options(verify))
            .await
            .map_err(|error| match (&error, instance.custom_id()) {
                // A file another installer's version brought (a Forge processor's output, its
                // game jar) is gone: only that installer makes it again (CUSTOM-VER).
                (pl_mc::Error::NotFound(_), Some(_)) => {
                    crate::commands::custom_versions::files_missing(error.to_string())
                }
                _ => CmdError::from(error),
            })
    })
    .await?;
    lap(clock, "files");
    // The automatic cleanup keeps what a game was readied with for a while (CleanupState).
    crate::commands::cleanup::note_use(state, &version_id, &installed.java.path);

    // Background: the instance lock again for its own files; an instance whose version changed
    // (or that went) meanwhile is left alone (the change brings its own preparation).
    if let (Some(lock), Some(followed)) = (background_lock, &followed) {
        background_guard = Some(take_lock(lock, cancel).await?);
        let unchanged = state.instances.get(&instance.id).await.is_ok_and(|now| {
            now.mc_version == followed.mc_version
                && now.loader == followed.loader
                && now.managed_pack == followed.managed_pack
                && now.custom_version == followed.custom_version
        });
        if !unchanged {
            return Err(CmdError::new(CHANGED, "", "the instance changed meanwhile"));
        }
    }
    if let Some(version) = replaced_loader.take() {
        crate::commands::version_repair::keep_loader_version(state, instance, version).await;
    }
    let marker = InstalledMarker {
        version_id: version_id.clone(),
        mc_version: instance.mc_version.clone(),
        loader: instance.loader.kind,
        loader_version: instance.loader.version.clone(),
    };
    // Offline only checks that the files exist: the full check waits for a launch online.
    if check_files && !offline {
        let _ = std::fs::remove_file(file_check_path(instance_dir));
    }

    // The pack's own files (mods, configs, resource packs) once the game itself is in place.
    // The sync stops on the token by itself (it is not dropped half-way: it moves files).
    checkpoint(cancel)?;
    if let Some(manifest) = &pack {
        bar.enter(LaunchPart::Pack);
        official::sync_pack_files(
            state,
            instance,
            manifest,
            game_dir,
            offline,
            official::PackSync {
                events: sink,
                bar: &bar,
                ctx,
            },
            cancel,
        )
        .await?;
    }
    // Only now: until the pack's files moved with it, the set that was installed before is the one
    // to go back to without the network.
    let _ = write_marker(instance_dir, &marker);
    lap(clock, "pack_sync");
    drop(background_guard);
    Ok(Some(ReadyGame {
        resolved,
        installed,
    }))
}

/// How "Devam et" enters its world (OVL-FIX, `pl_mc::launch::world_entry`): `overlay_opens` when
/// this launcher's own overlay mod is in place with a bridge; else the instance's mods decide.
async fn world_entry(game_dir: &Path, overlay_opens: bool) -> WorldEntry {
    if overlay_opens {
        return WorldEntry::Overlay;
    }
    let mods = modhealth::scan(game_dir.join("mods")).await;
    pl_mc::launch::world_entry(false, &mods)
}

/// The account a launch plays with: the one it names (a game "Bağlan" starts again keeps its
/// account), else the selected one.
fn launch_account(state: &AppState, settings: &LaunchSettings) -> Option<pl_auth::Account> {
    settings
        .account
        .as_deref()
        .and_then(|id| uuid::Uuid::parse_str(id).ok())
        .and_then(|id| state.auth.account(id))
        .or_else(|| state.auth.active_account())
}

/// No account to play with. The page asks for one before OYNA starts anything
/// (`features/accounts/play-hold.ts`); a launch from elsewhere still ends here.
fn no_account() -> CmdError {
    CmdError::new(
        "HESAP-YOK",
        pick(
            "Oynamak için önce bir hesap ekleyin (Ayarlar > Hesaplar).",
            "Add an account first to play (Settings > Accounts).",
        ),
        "no active account",
    )
}

/// What the account check before the downloads found about the Microsoft session.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum EarlySession {
    /// Fresh, or not a Microsoft account.
    Ready,
    /// This account's session could not be refreshed for want of a network: the launch plays
    /// with the saved one, as it would have at step 3, without waiting for the network again.
    Offline(uuid::Uuid),
}

/// The launch has an account, and a Microsoft account a session that works (or only lacks the
/// network): said before anything is downloaded (TELEM-FIX). A session only a new sign-in fixes
/// (`MSA-invalid_grant`) stops the launch at once; the page offers "Yeniden Giriş Yap" and starts
/// the game again after it. A fresh token costs no request (`ensure_fresh` asks Microsoft only
/// when it is about to expire), so step 3 then finds it ready.
async fn account_ready(
    state: &AppState,
    settings: &LaunchSettings,
    cancel: &CancellationToken,
) -> CmdResult<EarlySession> {
    let account = launch_account(state, settings).ok_or_else(no_account)?;
    if !account.is_microsoft() {
        return Ok(EarlySession::Ready);
    }
    // A background refresh of this account that stalled stops; the launch refreshes itself (LIGHT).
    crate::session_warm::launch_starts(account.id);
    match state.auth.ensure_fresh(account.id, cancel).await {
        Ok(_) => Ok(EarlySession::Ready),
        Err(_) if cancel.is_cancelled() => Err(cancelled()),
        Err(error) if error.class() == FailureClass::Offline => {
            Ok(EarlySession::Offline(account.id))
        }
        Err(error) => Err(error.into()),
    }
}

#[allow(clippy::too_many_arguments)]
async fn prepare_and_spawn(
    app: &AppHandle,
    state: &AppState,
    instance_id: &str,
    auto_join: bool,
    settings: LaunchSettings,
    on_event: &Channel<LaunchEventView>,
    cancel: &CancellationToken,
    clock: &LaunchClock,
) -> CmdResult<()> {
    let mut instance = state
        .instances
        .get(instance_id)
        .await
        .map_err(CmdError::from)?;
    let instance_dir = state
        .instances
        .instance_dir(instance_id)
        .map_err(CmdError::from)?;
    let game_dir = state
        .instances
        .game_dir(instance_id)
        .map_err(CmdError::from)?;
    let launcher_version = app.package_info().version.to_string();
    // Another game runs in this folder (PLAY-AGAIN): it holds the folder's files, so this launch
    // changes none of them.
    let beside = state.games.lock().in_folder(&game_dir).next().is_some();
    // CRASH-HEAL: a search start needs its search, and no other game of the instance beside it.
    if settings.crash_search {
        crate::commands::crash_heal::check_start(state, instance_id).await?;
    }
    // Straight into a world that another game has open: Minecraft would not open it (its lock),
    // after half a minute of loading. Said before anything is downloaded.
    if let Some(QuickPlay::Singleplayer { world }) = &settings.quick_play
        && pl_mc::launch::world_in_use(&game_dir.join("saves").join(world))
    {
        return Err(CmdError::new(
            WORLD_OPEN,
            pick(
                "Bu dünya diğer oyunda açık.",
                "This world is open in your other game.",
            ),
            "the world's session.lock is held by another game",
        ));
    }
    // An account to play with, and its Microsoft session, before anything is downloaded either
    // (TELEM-FIX): a launch without one, or with a session only a new sign-in fixes, used to say
    // so only once the files were ready.
    let session = account_ready(state, &settings, cancel).await?;
    clock.lap("session");

    // Mod center changes, add-on installs and version switches of this instance wait until the
    // game files are prepared (and the other way round).
    let lock = modrinth::instance_lock(app, instance_id);
    let preparing = tokio::select! {
        _ = cancel.cancelled() => return Err(cancelled()),
        guard = lock.lock() => guard,
    };
    clock.lap("lock");
    // A cache being made below normal priority (AOT-CACHE) waits until this game ends.
    crate::aot::pause();
    let sink: EventSink = {
        let channel = on_event.clone();
        Arc::new(move |event| {
            let _ = channel.send(event);
        })
    };
    let Some(ReadyGame {
        resolved,
        installed,
    }) = ready_game_files(
        app,
        state,
        &mut instance,
        (instance_dir.as_path(), game_dir.as_path()),
        if beside {
            Readying::Beside(&settings, clock)
        } else {
            Readying::Launch(&settings, clock)
        },
        &sink,
        cancel,
    )
    .await?
    else {
        return Ok(());
    };
    // What a background preparation of this instance found on its way (a pack update, mod
    // changes it adopted, a version the pack dropped) is told now, as this launch would have.
    for notice in crate::prepare::take_notices(app, instance_id) {
        let _ = on_event.send(notice);
    }
    // Instances made before every instance got the Projects server: an empty list gets it once.
    crate::commands::instances::seed_default_server_once(state, &mut instance).await;
    // First launch without an options.txt (the player's, a modpack's or the pack's): the
    // launcher's language, GUI scale 2, the client's data version and, for the official pack and
    // instances with ready-made sets (they bring the pack's WI Zoom and Gamma Utils), key
    // bindings their mods do not share.
    let first_keys =
        if instance.managed_pack.is_some() || crate::commands::modsets::has_sets(&game_dir).await {
            pl_mc::instance::FirstKeys::OfficialPack
        } else {
            pl_mc::instance::FirstKeys::Defaults
        };
    // Beside a running game of this folder (PLAY-AGAIN) none of these steps writes anything: the
    // options, the packs and the mods stay as that game started with them (and it passed the
    // check with them).
    let seeded = if beside {
        Ok(pl_mc::instance::OptionsSeed::Exists)
    } else {
        pl_mc::instance::seed_options(
            &game_dir,
            &instance.mc_version,
            &installed.client_jar,
            pl_lang::Lang::current(),
            first_keys,
        )
        .await
    };
    match seeded {
        Ok(pl_mc::instance::OptionsSeed::Written { data_version }) => {
            tracing::info!(?data_version, "first-launch options written");
        }
        Ok(pl_mc::instance::OptionsSeed::Skipped) => {
            tracing::info!("client data version unknown; first-launch options left to the game");
        }
        Ok(pl_mc::instance::OptionsSeed::Exists) => {}
        Err(error) => tracing::warn!(%error, "could not write first-launch options"),
    }
    // Resource packs a ready-made set installed before the game had an options.txt are turned
    // on now, once (a file read when there are none waiting).
    if !beside {
        crate::commands::modsets::activate_pending_packs(&game_dir).await;
        // Better PvP's off hand armor status, which hides the inventory's off hand item, off
        // once in instances from before the pack's settings had it (XAERO-OFFHAND).
        match pl_mc::instance::fix_mod_settings_once(&game_dir).await {
            Ok(true) => tracing::info!("turned a mod setting off once"),
            Ok(false) => {}
            Err(error) => tracing::warn!(%error, "could not fix a mod setting"),
        }
    }
    clock.lap("options");
    // The in-game overlay's jar for this Fabric instance (OVL-B), before the mod check sees the
    // folder: put in place only when nothing about it would stop or warn, else taken away.
    checkpoint(cancel)?;
    let overlay_mod = if beside {
        crate::overlay::present_mod(state, &game_dir)
    } else {
        crate::overlay::prepare_mod(
            state,
            &instance,
            (instance_dir.as_path(), game_dir.as_path()),
            installed.java.info.major,
            cancel,
        )
        .await
    };
    clock.lap("overlay");
    // The mods are checked with the Java that will run, after the pack sync: problems that
    // would certainly stop the game stop the launch here instead.
    checkpoint(cancel)?;
    let java_major = Some(installed.java.info.major);
    if !beside
        && let Some(fixed) = modhealth::autofix(app, state, &instance, java_major, cancel).await
    {
        let _ = on_event.send(LaunchEventView::ModsAutoFixed(fixed));
    }
    clock.lap("autofix");
    checkpoint(cancel)?;
    let health = if beside {
        modhealth::Prelaunch::Clear
    } else {
        modhealth::prelaunch(
            app,
            state,
            &instance,
            java_major,
            settings.ignore_mod_issues,
        )
        .await
    };
    clock.lap("mods");
    checkpoint(cancel)?;
    match health {
        modhealth::Prelaunch::Blocked(check) => {
            let _ = on_event.send(LaunchEventView::ModsBlocked(check));
            return Ok(());
        }
        modhealth::Prelaunch::Warned(check) => {
            let _ = on_event.send(LaunchEventView::ModsWarning(check));
        }
        modhealth::Prelaunch::Keys(check) => {
            let _ = on_event.send(LaunchEventView::KeyClash(check));
            return Ok(());
        }
        modhealth::Prelaunch::Clear => {}
    }
    // "Hesapları Oyun İçi Hesap Değiştiriciye Ekle" (SRV-ACC): the install's In-Game Account
    // Switcher gets the launcher's username accounts it has not had yet. Not beside a running game
    // of this folder (its mod would save its own list over it); never stops the launch.
    if !beside {
        crate::ias::before_launch(state, &game_dir).await;
    }
    // The instance lock (`preparing`) is held until the game counts as running: a version switch
    // or a mod change asked for meanwhile waits for it and is then refused, instead of moving
    // `mods/` and `config/` under a game about to start with the old version.

    // 3. Account: the one the launch names (a game "Bağlan" starts again keeps its account), else
    //    the selected one. Refresh the Microsoft session; offline play keeps working with the
    //    cached one.
    let account = launch_account(state, &settings).ok_or_else(no_account)?;
    let identity = if session == EarlySession::Offline(account.id) {
        // The check before the downloads found no network: no second wait for it.
        state
            .auth
            .prepare_offline_launch(account.id)
            .await
            .map_err(CmdError::from)?
    } else {
        match state.auth.prepare_launch(account.id, cancel).await {
            Ok(identity) => identity,
            Err(_) if cancel.is_cancelled() => return Err(cancelled()),
            Err(e) if e.class() == FailureClass::Offline => state
                .auth
                .prepare_offline_launch(account.id)
                .await
                .map_err(CmdError::from)?,
            Err(e) => return Err(e.into()),
        }
    };
    clock.lap("account");
    checkpoint(cancel)?;
    // Who is in game from the start on: the account center's id and the name the game plays as.
    let game_account = GameAccount {
        id: account.id.to_string(),
        name: identity.name.clone(),
    };
    let identity = LaunchIdentity {
        name: identity.name,
        uuid: identity.uuid,
        access_token: identity.access_token,
        user_type: match identity.user_type {
            pl_auth::UserType::Msa => UserType::Msa,
            pl_auth::UserType::Legacy => UserType::Legacy,
        },
        xuid: identity.xuid,
        client_id: identity.client_id,
    };

    // 4. Command. "Otomatik" memory follows the machine and the mods enabled right now (never
    //    below what the pack recommends).
    let memory = instance.launch_memory(
        pl_mc::instance::system_memory_mb(),
        pl_mc::mods::count_enabled_mods(&game_dir.join("mods")),
    );
    // ... nor above what Windows can still promise (MEM-COMMIT). A player's own value stays.
    let memory = if instance.memory_auto {
        pl_mc::instance::fit_to_commit(memory)
    } else {
        memory
    };
    tracing::info!(
        max_mb = memory.max_mb,
        auto = instance.memory_auto,
        "game memory"
    );
    let mut options = instance.to_launch_options(installed.java.path.clone(), game_dir.clone());
    // CRASH-HEAL: a search start plays in a folder of its own, made now from this one: nothing of
    // the player's changes, and no world can be opened with mods missing.
    if settings.crash_search {
        options.game_dir =
            crate::commands::crash_heal::start_folder(state, &instance, &game_dir).await?;
    }
    options.min_memory_mb = Some(memory.min_mb);
    options.max_memory_mb = Some(memory.max_mb);
    options.launcher_name = "Projects Launcher".to_owned();
    // Java's temp folder, where mods unpack the native libraries they load (voice chat): off a
    // system temp folder whose path the code page cannot carry, unless the player set one
    // (CRASH-DIAG).
    if let Some(dir) =
        pl_mc::launch::ansi::java_temp_dir(&state.root, &std::env::temp_dir(), &options.jvm_args)
    {
        match std::fs::create_dir_all(&dir) {
            Ok(()) => options
                .launcher_jvm_args
                .push(format!("-Djava.io.tmpdir={}", dir.display())),
            Err(error) => tracing::warn!(%error, "could not make Java's temp folder"),
        }
    }
    // The in-game overlay (OVL2): a fresh bridge for this game while its switch is on and the
    // mod is in place. The game reads the port and the token from two system properties; the
    // printable command masks the token. It closes again unless the game starts.
    let overlay = crate::overlay::for_launch(
        state,
        overlay_mod.present,
        &launcher_version,
        &identity.name,
    )
    .await;
    if let Some(endpoint) = overlay.endpoint() {
        options.launcher_jvm_args.extend(endpoint.jvm_args());
        options.secrets.push(endpoint.secret().to_owned());
    }
    // The overlay's client tweaks (DIALOG-FOCUS): on their own property, so they run without the
    // bridge too.
    if let Some(arg) = crate::overlay::tweaks_arg(state, overlay_mod) {
        options.launcher_jvm_args.push(arg);
    }
    // "Hızlı kaynak paketi yükleme": our overlay mod sorts a reload's fonts on its worker threads
    // and keeps a server pack that comes again unchanged instead of reloading it (FASTPACK-LEAVE).
    // In every install that has the mod, on every server (PACK-ALL: the same pack took a player's
    // own install 40 seconds and the official one 5); a server's pack still goes when the player
    // leaves.
    if overlay_mod.ours && crate::fastpack::on() {
        options
            .launcher_jvm_args
            .push(pl_overlay::fast_packs_jvm_arg());
    }
    // "Sunucuların Kaynak Paketleri Hatırlansın" under it (PACK-MEMORY): the mod loads the
    // remembered packs of a server with the game's start (straight joins) or while the game joins
    // it from the menu. Off is
    // passed too, so the mod deletes what it kept once the player (or Studio's flag) turns it off.
    if overlay_mod.ours {
        options
            .launcher_jvm_args
            .push(pl_overlay::pack_memory_jvm_arg(crate::fastpack::remember()));
    }
    options.launcher_version = launcher_version;
    // "Devam et" and an invite's "Katıl" first (a server on every version, a world only with
    // quick play), else the instance's server when auto-join is on.
    options.quick_play = pl_mc::launch::pick_quick_play(
        settings.quick_play.as_ref(),
        instance
            .auto_join
            .as_ref()
            .map(|server| (server.host.as_str(), server.port)),
        auto_join,
        resolved.supports_quick_play(),
    );
    // A search start goes nowhere but the title screen.
    if settings.crash_search {
        options.quick_play = None;
    }
    // AUTOJOIN: the Projects sub-server picked beside "Doğrudan sunucuya bağlan", only for OYNA to
    // the instance's own server with our overlay mod in place; the mod sends its command once,
    // after the lobby says its login is done. The command comes from the signed config.
    let joins_own_server = settings.quick_play.is_none()
        && auto_join
        && matches!(options.quick_play, Some(QuickPlay::Multiplayer { .. }));
    if joins_own_server
        && overlay_mod.ours
        && settings.route.is_some()
        && let Ok(snapshot) = state.content.load_cached().await
        && let Some(sub) = pl_overlay::route_pick(pl_overlay::RouteLaunch {
            config: &snapshot.config,
            instance_server: instance
                .auto_join
                .as_ref()
                .map(|server| server.host.as_str()),
            joins_own_server,
            our_mod: overlay_mod.ours,
            pick: settings.route.as_deref(),
        })
        // "Yalnız testçiler": only while the beta program says this player is in it.
        && (!sub.testers_only || crate::commands::subservers::is_tester(state).await)
    {
        tracing::info!("the overlay switches to the picked sub-server after the lobby's login");
        options
            .launcher_jvm_args
            .push(pl_overlay::route_jvm_arg(&sub.name, &sub.command));
    }
    // A world (OVL-FIX): our own overlay opens it once the title screen drew a frame; without it,
    // a mod that breaks quick play into worlds keeps the game on its title screen, said once.
    if let Some(QuickPlay::Singleplayer { world }) = options.quick_play.clone() {
        let overlay_opens = overlay_mod.ours && overlay.endpoint().is_some();
        match world_entry(&game_dir, overlay_opens).await {
            WorldEntry::QuickPlay => {}
            WorldEntry::Overlay => {
                options.quick_play = None;
                options
                    .launcher_jvm_args
                    .push(pl_overlay::world_jvm_arg(&world));
            }
            WorldEntry::TitleScreen { mods } => {
                tracing::info!(
                    ?mods,
                    "a world from the title screen: these mods break quick play"
                );
                options.quick_play = None;
                let _ = on_event.send(LaunchEventView::WorldFromTitle { mods });
            }
        }
    }
    let mut command =
        build_launch_command(&state.mc.dirs, &resolved, &installed, &identity, &options)
            .map_err(CmdError::from)?;
    // "Hızlı oyun açılışı" (AOT-CACHE): this setup's AOT cache, or a recording of this start when
    // it has none (the client jar then goes to Fabric by a property, `pl_mc::launch::aot`).
    let mut aot = crate::aot::for_launch(
        state,
        &instance.id,
        &installed,
        &command,
        options.wrapper.is_some(),
    )
    .await;
    // Beside a running game of this folder (PLAY-AGAIN, maybe recording): no second recording.
    if beside
        && matches!(
            aot.as_ref().map(|aot| &aot.plan),
            Some(AotPlan::Train { .. })
        )
    {
        aot = None;
    }
    // A search start (its own mods) neither uses nor records a cache.
    if settings.crash_search {
        aot = None;
    }
    match aot.as_ref().map(|aot| &aot.plan) {
        Some(AotPlan::Use { cache }) => {
            options.launcher_jvm_args.extend(aot::use_jvm_args(cache));
            command =
                build_launch_command(&state.mc.dirs, &resolved, &installed, &identity, &options)
                    .map_err(CmdError::from)?;
        }
        Some(AotPlan::Train { config }) => {
            let mut trained = installed.clone();
            trained.classpath.pop();
            let mut training = options.clone();
            let mode = aot.as_ref().map_or(aot::AotMode::Full, |aot| aot.mode);
            training.launcher_jvm_args.extend(aot::training_jvm_args(
                config,
                &installed.client_jar,
                mode,
            ));
            let recorded =
                build_launch_command(&state.mc.dirs, &resolved, &trained, &identity, &training)
                    .map_err(CmdError::from)?;
            if aot
                .as_ref()
                .is_some_and(|aot| aot.begin_training(&installed.java.path, &recorded))
            {
                command = recorded;
            } else {
                aot = None;
            }
        }
        Some(AotPlan::Off) | None => {}
    }
    // Crew capes (CREW-CAPE): our overlay draws them, other games get the agent. Java uses no AOT
    // cache beside an agent, so a start with one goes without.
    let cached = matches!(
        aot.as_ref().map(|aot| &aot.plan),
        Some(AotPlan::Use { .. } | AotPlan::Train { .. })
    );
    let capes = if overlay.endpoint().is_some() {
        Some(crate::capes::agent::Keeper::for_overlay(state))
    } else if cached || settings.crash_search {
        None
    } else {
        crate::capes::agent::for_launch(state, &installed).await
    };
    if let Some(agent) = capes
        .as_ref()
        .and_then(crate::capes::agent::Keeper::jvm_arg)
    {
        options.launcher_jvm_args.push(agent);
        command = build_launch_command(&state.mc.dirs, &resolved, &installed, &identity, &options)
            .map_err(CmdError::from)?;
    }
    tracing::info!(command = %command.display_redacted(), "launching");

    let hook_env: BTreeMap<String, String> = [
        ("INST_NAME", instance.name.clone()),
        ("INST_ID", instance.id.clone()),
        ("INST_DIR", instance_dir.to_string_lossy().into_owned()),
        ("INST_MC_DIR", game_dir.to_string_lossy().into_owned()),
        (
            "INST_JAVA",
            installed.java.path.to_string_lossy().into_owned(),
        ),
    ]
    .into_iter()
    .map(|(k, v)| (k.to_owned(), v))
    .collect();
    if let Some(pre) = &instance.hooks.pre_launch {
        // Dropping the hook on a cancel ends its process (`kill_on_drop`).
        step(cancel, async {
            run_hook(pre, &hook_env, &game_dir).await.map_err(|detail| {
                CmdError::new(
                    "ON-KOMUT",
                    pick(
                        "Başlatmadan önceki komut başarısız oldu.",
                        "The command set to run before the game failed.",
                    ),
                    detail,
                )
            })
        })
        .await?;
    }

    clock.lap("command");
    // 5. Spawn and supervise. The last moment a cancel can still stop the game.
    checkpoint(cancel)?;
    let _ = on_event.send(LaunchEventView::Launching);
    // The first start of this version and loader takes longer; the opening state says so when it
    // lasts. Read before this start is recorded below.
    let set = pl_content::VersionSets::new(&game_dir)
        .active_info()
        .await
        .ok()
        .flatten();
    let first_start = pl_mc::launch::window::first_start(
        set.as_ref().map(|set| pl_mc::launch::window::PlayedSet {
            minecraft: &set.minecraft,
            loader: &set.loader,
            played: set.last_played_at.is_some(),
        }),
        &instance.mc_version,
        instance.loader.kind.modrinth_name().unwrap_or_default(),
        instance.last_played_at.is_some(),
    );
    let events = on_event.clone();
    let log_app = app.clone();
    let log_instance = instance.id.clone();
    // The launcher's number for this game (PLAY-AGAIN: the page names it among several).
    let game_id = NEXT_GAME.fetch_add(1, Ordering::Relaxed);
    // Friends see the game: in game once its window shows, the server read from the log, exited
    // (with several games, the oldest on screen).
    let game_presence = crate::commands::social::GamePresence::new(
        app,
        &state.social,
        game_id,
        options.quick_play.as_ref(),
        Some(instance.mc_version.as_str()),
    );
    // A friend's world that turned the game away for missing mods says so in the log (HOST1).
    let log_worlds = state.worlds.clone();
    let started_account = game_account.clone();
    let on_game: pl_mc::launch::GameEventFn = Arc::new(move |event| {
        game_presence.on_event(&event);
        let view = match event {
            GameEvent::Started { pid } => Some(LaunchEventView::Started {
                pid,
                game: game_id,
                first_start,
                account: started_account.clone(),
            }),
            GameEvent::WindowShown => {
                crate::telemetry::launch_ended(Ok(()));
                crate::telemetry::game_shown();
                Some(LaunchEventView::WindowShown)
            }
            // Sent after the exit, once the suspects are found in the mods folder.
            GameEvent::Crashed(_) => None,
            GameEvent::Line(line) => {
                log_worlds.game_log(&line.message);
                // The instance page's log tab follows the game live. A sleeping page drops the
                // lines instead of keeping a whole session inside WebView2; its log tab reads the
                // log again when the window comes back (LIGHT).
                crate::webview_rest::emit_to_page(
                    &log_app,
                    "game-log",
                    &GameLogEvent {
                        instance_id: log_instance.clone(),
                        line,
                    },
                    crate::webview_rest::Delivery::Passing,
                );
                None
            }
            GameEvent::Exited { .. } => None,
        };
        if let Some(view) = view {
            let _ = events.send(view);
        }
    });
    // Screenshots already there, so the ones this session takes can be announced after it.
    let screenshots_before = pl_mc::gamefiles::ScreenshotSnapshot::take(&game_dir)
        .await
        .map_err(|error| tracing::debug!(%error, "screenshots not listed before the game"))
        .ok();
    // A crash report or JVM log this game's output does not name is not taken by its date while
    // another game shares the folder (PLAY-AGAIN).
    let shared_folder = Arc::new(AtomicBool::new(false));
    let process = GameProcess::spawn(
        &command,
        SpawnOptions {
            instance_id: instance.id.clone(),
            logs_dir: state.root.join("logs"),
            java_major: Some(installed.java.info.major),
            required_java: resolved.java_version.as_ref().and_then(|j| j.major_version),
            max_memory_mb: Some(memory.max_mb),
            // "Oyunda" once the game's own window is on screen (Windows; elsewhere its log).
            window_probe: pl_desktop::game_window::probe(),
            hung_probe: pl_desktop::game_window::hung_probe(),
            shared_folder: Arc::clone(&shared_folder),
            goes_first: crate::ahead::goes_first(),
        },
        on_game,
    )
    .await
    .map_err(CmdError::from)?;
    clock.lap("spawn");
    // World sharing (HOST1): the gate key of the game's worlds comes from its bridge's token.
    let host_token = overlay
        .endpoint()
        .map(|endpoint| endpoint.secret().to_owned());
    // The game runs: its bridge stays until it ends.
    let overlay_port = overlay.keep();
    let process = Arc::new(process);
    let leads = {
        let mut games = state.games.lock();
        // Games of one folder share its crash reports from now on.
        // A search start (CRASH-HEAL) counts as a game of the real folder: its jars are open
        // through the start's hard links, so an OYNA beside it changes none of the folder's
        // files, as beside any game of it.
        for other in games.in_folder(&game_dir) {
            other.shared_folder.store(true, Ordering::SeqCst);
            shared_folder.store(true, Ordering::SeqCst);
        }
        let leads = games.lead().is_none();
        games.push(RunningGame {
            id: game_id,
            instance_id: instance.id.clone(),
            game_dir: game_dir.clone(),
            process: Arc::clone(&process),
            adopted: false,
            account: Some(game_account),
            overlay_port,
            host_token: host_token.clone(),
            shared_folder,
        });
        leads
    };
    tracing::info!(
        game = game_id,
        instance = %instance.id,
        pid = ?process.pid(),
        beside,
        leads,
        "the game runs"
    );
    // World sharing follows the oldest game (HOST1): this one when no other game of this start
    // runs; one started beside it gets none while it runs.
    if leads {
        state.overlay.set_host(overlay_port);
        state.worlds.game_started(&instance.id, host_token);
    }
    crate::commands::cleanup::status_changed(app);
    // SQOL: a screen share whose game closed takes this one (when its window comes).
    crate::voice::share::game_started(app);
    // A cancel that came while the game was being started (after the last checkpoint, before it
    // counted as running) still stops it: the page already went back to OYNA.
    if cancel.is_cancelled() {
        tracing::info!("launch cancelled while the game started; closing it");
        process.kill();
    }
    drop(preparing);
    // "Ekran görüntülerini panoya kopyala": the folder is watched while this game runs.
    crate::shot_copy::session_started(
        app,
        game_id,
        &game_dir,
        on_event.clone(),
        settings.copy_screenshots,
    );
    // The set of this version was played now (cleanup suggestions use it).
    let played = pl_content::SetInfo {
        minecraft: instance.mc_version.clone(),
        loader: instance
            .loader
            .kind
            .modrinth_name()
            .unwrap_or_default()
            .to_owned(),
        loader_version: instance.loader.version.clone().unwrap_or_default(),
        pack_id: instance
            .managed_pack
            .as_ref()
            .map(|managed| managed.pack_id.clone())
            .unwrap_or_default(),
        ..pl_content::SetInfo::default()
    };
    if let Err(error) = pl_content::VersionSets::new(&game_dir)
        .record_played(played, jiff::Timestamp::now())
        .await
    {
        tracing::debug!(%error, "could not record when the set was played");
    }

    let app = app.clone();
    let events = on_event.clone();
    let post_exit = instance.hooks.post_exit.clone();
    let id = instance.id.clone();
    // Memory advice after a crash starts from what the game really had.
    let mut crashed_instance = instance.clone();
    crashed_instance.memory = memory;
    let files_dir = instance_dir.clone();
    let search_start = settings.crash_search;
    tauri::async_runtime::spawn(async move {
        let exit = process.wait().await;
        drop(capes);
        // A page suspended while the game ran must bring the window back and tell about a
        // crash: it runs again before anything below reaches it (crate::webview_rest).
        crate::webview_rest::wake(&app, "the game exited");
        let state = app.state::<AppState>();
        // The game leaves the list; when it led, world sharing moves to the next oldest game.
        let (led, next, games_left) = {
            let mut games = state.games.lock();
            let led = games.lead().is_some_and(|game| game.id == game_id);
            games.remove(game_id);
            let next = games.lead().map(|game| {
                (
                    game.instance_id.clone(),
                    game.host_token.clone(),
                    game.overlay_port,
                )
            });
            (led, next, games.any())
        };
        tracing::info!(game = game_id, led, games_left, "a game ended");
        // Its overlay bridge goes with it (the mod is gone already).
        crate::overlay::game_ended(&state, overlay_port).await;
        if led {
            // The player's world closes with its game (HOST1); a game still running takes world
            // sharing over (PLAY-AGAIN).
            state.worlds.game_exited();
            if let Some((instance, token, port)) = next {
                state.worlds.game_started(&instance, token);
                state.overlay.set_host(port);
            }
        }
        crate::commands::cleanup::status_changed(&app);
        crate::shot_copy::session_ended(&app, game_id);
        if !games_left {
            // Java runtime updates waiting for the game can take their place now.
            crate::commands::java::game_exited(&app);
            // Background preparation looks again once the player is done with the launcher.
            crate::prepare::game_exited(&app);
        }
        // AOT-CACHE: a training's recording waits for its create step (or the key is given up),
        // a cache that crashed its game while it opened, or whose JVM died, is dropped.
        let aot_use = aot.as_ref().map_or(pl_telemetry::AotUse::Never, |aot| {
            crate::aot::usage(&aot.plan)
        });
        if let Some(aot) = aot {
            crate::aot::game_ended(&app, aot, exit.crash.as_ref(), exit.play_time().is_some());
        }
        if exit.on_screen_secs.is_none() && !exit.killed {
            crate::telemetry::launch_ended(Ok(()));
            if exit.crash.is_none() {
                // It ended before its window with nothing that says it failed: no crash to show,
                // but the player got no game either (TELEM-2221).
                tracing::warn!(code = ?exit.code, "the game ended before its window showed");
                crate::telemetry::failed("open.closed");
            }
        }
        // Usage data: the games a cache sped up (TELEM-JVM).
        crate::telemetry::game_ran(aot_use);
        // CRASH-HEAL: a start of "Sorunlu Modu Bul" played in a folder of its own: what it said
        // moves the search on, the folder goes, and the dialog follows the search instead of the
        // crash help.
        let searched = search_start
            && crate::commands::crash_heal::start_ended(
                &state,
                &id,
                exit.crash.as_ref(),
                exit.on_screen_secs,
            )
            .await;
        if searched && exit.crash.is_none() {
            let _ = events.send(LaunchEventView::CrashSearch {
                instance_id: id.clone(),
            });
        }
        if let Some(diagnosis) = exit.crash.as_ref().filter(|crash| crash.trace.path_letters) {
            // Java read a path of ours with a letter the system's code page lacks ("?" in a native
            // library's path): no crash of the game's to tell or to repair, the folder has to
            // move. Told as OYNA's YOL-HARF, with its "Veri Klasörünü Taşı" (CRASH-DIAG).
            tracing::warn!(
                code = CmdError::PATH_LETTERS,
                kind = ?diagnosis.kind,
                "the game failed: Java misread a native library path; told as YOL-HARF"
            );
            crate::telemetry::game_failed(CmdError::PATH_LETTERS);
            let _ = events.send(LaunchEventView::Error(CmdError::path_letters(
                "a native library's path reached Java with letters replaced by '?'",
            )));
        } else if let Some(diagnosis) = exit.crash.clone() {
            // Usage data: the crash's kind and its coarse trace (TELEMETRY, TELEM-FIX, TELEM-JVM);
            // not a search start's (it crashes on purpose, with mods left out).
            if !search_start {
                crate::telemetry::game_crashed(&diagnosis, aot_use);
            }
            // Damaged game or Java files: the next launch checks every file by its hash
            // (CRASH-DIAG). Not for a damaged mod jar: that check does not reach the mods folder,
            // the crash dialog names the mod.
            if diagnosis.kind == pl_mc::launch::crash::CrashKind::CorruptedFiles
                && !diagnosis
                    .suspects
                    .iter()
                    .any(|s| s.reason == pl_mc::launch::crash::SuspectReason::CorruptFile)
            {
                request_file_check(&files_dir);
            }
            if searched {
                // A start of the search crashed: the dialog goes on with the search.
                let _ = events.send(LaunchEventView::CrashSearch {
                    instance_id: id.clone(),
                });
            } else {
                // REPAIR-RB: a mod that went back and crashed again is no longer held.
                crate::commands::rollback::crash_seen(
                    &app,
                    &state,
                    &crashed_instance,
                    &diagnosis,
                    java_major,
                )
                .await;
                // CRASH-HEAL: the same crash again counts in its streak, with whether the game had
                // got to play.
                crate::commands::crash_heal::crash_seen(
                    &state,
                    &crashed_instance,
                    &diagnosis,
                    exit.play_time().is_none() || diagnosis.trace.loading,
                    exit.on_screen_secs.unwrap_or(0),
                )
                .await;
                let view = modhealth::crash_view(
                    &app,
                    &state,
                    &crashed_instance,
                    java_major,
                    diagnosis.clone(),
                )
                .await;
                // The troubleshooter's "Son çökme" row, also after a restart (HELP1).
                crate::commands::troubleshoot::remember_crash(
                    &app, &id, diagnosis, java_major, &view,
                );
                let _ = events.send(LaunchEventView::Crashed(view));
            }
        }
        // A start that never reached the game (closed or crashed while it opened, or crashed on
        // its loading screen) adds no play time and does not count as played. Two games of one
        // instance side by side count their shared time once (PLAY-AGAIN).
        match exit.play_time() {
            Some(played) => {
                let started = process.started_at();
                let played = state.sessions.lock().count(&id, started, started + played);
                if let Err(error) = state.instances.record_session(&id, played).await {
                    tracing::warn!(%error, "could not record play time");
                }
                // A start of "Sorunlu Modu Bul" with mods set aside is no game that worked.
                if exit.crash.is_none() && !search_start {
                    crate::commands::troubleshoot::played_without_crash(&app, &id);
                    // REPAIR-RB: the mods of a game that worked (in the background).
                    crate::commands::rollback::game_ended_clean(&app, &id);
                    // CRASH-HEAL: its crash streak is over.
                    crate::commands::crash_heal::game_ended_clean(&app, &id, exit.on_screen_secs);
                }
            }
            None => tracing::info!(
                runtime_secs = exit.runtime_secs,
                on_screen_secs = ?exit.on_screen_secs,
                crashed = exit.crash.is_some(),
                "the game never got to play; no play time recorded"
            ),
        }
        if let Some(post) = post_exit
            && let Err(detail) = run_hook(&post, &hook_env, &game_dir).await
        {
            tracing::warn!(%detail, "post-exit hook failed");
        }
        // "N yeni ekran görüntüsü": the gallery opens from the notice. Pictures another game of
        // the folder announced already are not told again (PLAY-AGAIN).
        let added = match &screenshots_before {
            Some(before) => before.new_since(&game_dir).await.unwrap_or_default(),
            None => Vec::new(),
        };
        let others_run = state.games.lock().in_folder(&game_dir).next().is_some();
        let added = ANNOUNCED_SHOTS.lock().fresh(&game_dir, added, others_run);
        if !added.is_empty() {
            if let Err(error) = app
                .asset_protocol_scope()
                .allow_directory(game_dir.join("screenshots"), false)
            {
                tracing::debug!(%error, "screenshots folder not allowed for thumbnails");
            }
            let _ = events.send(LaunchEventView::NewScreenshots {
                count: u32::try_from(added.len()).unwrap_or(u32::MAX),
                recent: added
                    .iter()
                    .take(3)
                    .map(|shot| shot.path.to_string_lossy().into_owned())
                    .collect(),
            });
        }
        let _ = events.send(LaunchEventView::Exited {
            code: exit.code,
            runtime_secs: exit.runtime_secs,
        });
    });
    Ok(())
}

/// Stops the launch: while it is prepared, downloads and installs end within a second and the
/// launch reports `Cancelled` (its entry stays until it has really stopped, so cleanup and data
/// moves keep waiting until then); once the game started but before its window is on screen
/// ("Açılıyor"), the game is closed and reports its exit, never a crash. A game whose window
/// showed is never closed from here.
#[tauri::command]
#[specta::specta]
pub fn launch_cancel(state: State<'_, AppState>) {
    if let Some(launch) = state.launch_cancel.lock().as_ref() {
        tracing::info!("launch cancel requested");
        launch.cancel.cancel();
    }
    // One launch opens at a time; games on screen beside it are never touched (PLAY-AGAIN).
    for game in state.games.lock().iter() {
        if !game.adopted && !game.process.window_shown() {
            tracing::info!(
                game = game.id,
                "launch cancelled while the game was opening; closing it"
            );
            game.process.kill();
        }
    }
}

/// Ends the game `game` at once (only at the player's word, after the warning).
#[tauri::command]
#[specta::specta]
pub fn game_kill(state: State<'_, AppState>, game: u64) {
    if let Some(running) = state.games.lock().get(game) {
        tracing::info!(game, "ending the game at the player's word");
        running.process.kill();
    }
}

/// "Bağlan" while a game runs (FIX2): asks the game `game` to close the way its own close button
/// does, so it leaves a server and saves a singleplayer world as always; the page starts it again
/// into the server once it has ended (its exit comes as usual). False when nothing of it could be
/// asked (no window yet, or it ended): the page then offers to end it, with its warning
/// (`game_kill`).
#[tauri::command]
#[specta::specta]
pub fn game_close(state: State<'_, AppState>, game: u64) -> bool {
    // The process id only: asking reads the window list and must not hold the lock meanwhile.
    let pid = state
        .games
        .lock()
        .get(game)
        .and_then(|running| running.process.pid());
    let Some(pid) = pid else {
        return false;
    };
    let asked = pl_desktop::game_close::ask_to_close(pid);
    tracing::info!(
        ?asked,
        game,
        "asked the game to close before it joins another server"
    );
    asked.asked()
}

/// The instances whose games run, each once (used after a UI reload, and for the views that lock
/// an instance's files while a game of it runs).
#[tauri::command]
#[specta::specta]
pub fn game_running(state: State<'_, AppState>) -> Vec<String> {
    state.games.lock().instance_ids()
}

/// Whether another game of `instance_id` fits in the memory the computer has free now (PLAY-AGAIN,
/// asked before any game beside the ones running): its heap as the launch would set it (the
/// instance's memory setting, "Otomatik" by its enabled mods) and the JVM's own share. Debug
/// builds take the free memory from `PROJECTS_E2E_AVAILABLE_MB` when it is set.
#[tauri::command]
#[specta::specta]
pub async fn game_memory_fits(state: State<'_, AppState>, instance_id: String) -> CmdResult<bool> {
    let instance = state
        .instances
        .get(&instance_id)
        .await
        .map_err(CmdError::from)?;
    let game_dir = state
        .instances
        .game_dir(&instance_id)
        .map_err(CmdError::from)?;
    let mods = game_dir.join("mods");
    let (memory, available) = tauri::async_runtime::spawn_blocking(move || {
        let memory = instance.launch_memory(
            pl_mc::instance::system_memory_mb(),
            pl_mc::mods::count_enabled_mods(&mods),
        );
        (
            memory,
            e2e_available_mb().unwrap_or_else(pl_mc::instance::available_memory_mb),
        )
    })
    .await
    .map_err(|error| CmdError::internal(error.to_string()))?;
    let fits = pl_mc::instance::fits_another_game(available, memory.max_mb);
    tracing::info!(
        instance = %instance_id,
        max_mb = memory.max_mb,
        available_mb = available,
        fits,
        "memory for another game"
    );
    Ok(fits)
}

/// Whether a world is open in a game now ([`game_world_open`]), and whose game it is.
#[derive(Debug, Clone, Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct WorldOpenView {
    /// A game holds the world's lock.
    pub open: bool,
    /// The account of the launcher's games in the instance's folder, when they are all one (the
    /// page says whose game has it). None: no game of the launcher there, or several accounts.
    pub account: Option<String>,
}

/// Whether the world `world` (its folder name under `saves/`) of `instance_id` is open in a game
/// now (PLAY-AGAIN): "Devam et" says so before a press, and a world's "Oyna" before any question,
/// where the launch would otherwise stop on it. Read when the page asks (games starting or ending,
/// the pointer over "Devam et"), never on a timer.
#[tauri::command]
#[specta::specta]
pub async fn game_world_open(
    state: State<'_, AppState>,
    instance_id: String,
    world: String,
) -> CmdResult<WorldOpenView> {
    let closed = WorldOpenView {
        open: false,
        account: None,
    };
    // A folder name only, as the world list gives it: never a way out of `saves/`.
    if world.is_empty() || world == "." || world == ".." || world.contains(['/', '\\', ':']) {
        return Ok(closed);
    }
    let game_dir = state
        .instances
        .game_dir(&instance_id)
        .map_err(CmdError::from)?;
    let names: Vec<String> = state
        .games
        .lock()
        .in_folder(&game_dir)
        .filter_map(|game| game.account.as_ref().map(|account| account.name.clone()))
        .collect();
    let dir = game_dir.join("saves").join(&world);
    let open = tauri::async_runtime::spawn_blocking(move || pl_mc::launch::world_in_use(&dir))
        .await
        .map_err(|error| CmdError::internal(error.to_string()))?;
    if !open {
        return Ok(closed);
    }
    let account = match names.split_first() {
        Some((first, rest)) if rest.iter().all(|name| name == first) => Some(first.clone()),
        _ => None,
    };
    Ok(WorldOpenView { open, account })
}

/// Debug builds: `PROJECTS_E2E_AVAILABLE_MB` stands in for the free memory (end-to-end tests of
/// the "not enough memory" question). Release builds never read it.
fn e2e_available_mb() -> Option<u64> {
    #[cfg(debug_assertions)]
    {
        std::env::var("PROJECTS_E2E_AVAILABLE_MB")
            .ok()
            .and_then(|value| value.trim().parse().ok())
    }
    #[cfg(not(debug_assertions))]
    {
        None
    }
}

/// Settings → Genel "Ekran görüntülerini panoya kopyala" switched: a game that runs now starts
/// or stops copying its new screenshots at once (each launch also brings the setting along).
#[tauri::command]
#[specta::specta]
pub async fn game_copy_screenshots(app: AppHandle, enabled: bool) {
    crate::shot_copy::set_enabled(&app, enabled);
}

// --- a game the launcher left running (SMALL7) -------------------------------------------------

/// The page hears under this name that a game an earlier start left running has ended.
pub const ADOPTED_GAME_EXITED: &str = "adopted-game-exited";

/// A game an earlier start of the launcher left running, followed again by this start
/// ([`adopt_detached`]): the page shows it as "Oyunda" from its first paint.
#[derive(Debug, Clone, Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct AdoptedGameView {
    /// The launcher's number for it (as `LaunchEventView::Started::game`).
    pub game: u64,
    pub instance_id: String,
    /// When its window showed (Unix milliseconds); the session time counts from there.
    pub since_ms: i64,
    /// The account it plays with; none when an older launcher left it running (it then counts as
    /// every account's).
    pub account: Option<GameAccount>,
}

/// Payload of [`ADOPTED_GAME_EXITED`].
#[derive(Debug, Clone, Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct AdoptedGameExit {
    pub game: u64,
    pub instance_id: String,
}

/// The launcher quits while games run ("Oyun açılınca launcher: Kapansın", the tray's "Çıkış"):
/// they play on by themselves, since they never depended on the launcher, and the next start
/// learns of them from the note left here (`shell::quit`, just before the exit).
pub(crate) fn detach_running(state: &AppState) {
    let notes: Vec<pl_mc::launch::DetachedGame> = state
        .games
        .lock()
        .iter()
        .filter_map(|game| {
            let pid = game.process.pid()?;
            // Already ended (its exit is being handled): nothing to leave behind.
            let process_started = pl_desktop::process::start_time(pid)?;
            Some(pl_mc::launch::DetachedGame {
                instance_id: game.instance_id.clone(),
                pid,
                process_started,
                started_at_ms: pl_mc::launch::detached::unix_ms(game.process.started_at()),
                shown_at_ms: game
                    .process
                    .shown_at()
                    .map(pl_mc::launch::detached::unix_ms),
                game_dir: game.game_dir.clone(),
                account: game.account.clone(),
                raised: game.process.hand_back(),
                more: Vec::new(),
            })
        })
        .collect();
    if notes.is_empty() {
        return;
    }
    match pl_mc::launch::detached::save_all(&state.root, &notes) {
        Ok(()) => tracing::info!(
            games = notes.len(),
            "the launcher quits while games run; they play on"
        ),
        Err(error) => tracing::warn!(%error, "the running games' note was not left"),
    }
}

/// At start: the games an earlier start left running when it quit ([`detach_running`]). One that
/// still runs is followed again until it ends: the bar says "Oyunda", nothing changes its files
/// meanwhile and its session is counted (without its log or crash help: its output went with the
/// old launcher). One that ended meanwhile adds its session, ending at its log's last write. Runs
/// in setup, before the page, so the page finds the games at once ([`game_adopted`]).
pub fn adopt_detached(app: &AppHandle) {
    let state = app.state::<AppState>();
    for note in pl_mc::launch::detached::take_all(&state.root) {
        adopt_one(app, &state, note);
    }
}

fn adopt_one(app: &AppHandle, state: &AppState, note: pl_mc::launch::DetachedGame) {
    if !pl_desktop::process::is_same(note.pid, note.process_started) {
        let app = app.clone();
        tauri::async_runtime::spawn(async move { record_detached_session(&app, &note).await });
        return;
    }
    let (pid, process_started) = (note.pid, note.process_started);
    // The launcher that raised it could not hand it back as it quit. Any other priority is the
    // player's.
    if note.raised {
        pl_mc::launch::opening::hand_back(pid);
    }
    let wait = async move {
        tauri::async_runtime::spawn_blocking(move || {
            pl_desktop::process::wait_for_exit(pid, process_started)
        })
        .await
        .ok()
        .flatten()
    };
    let kill = move || {
        if !pl_desktop::process::kill(pid, process_started) {
            tracing::warn!(pid, "could not close the adopted game");
        }
    };
    let process = {
        // Setup runs outside the async runtime: the follower's task needs its handle.
        let tauri::async_runtime::RuntimeHandle::Tokio(handle) = tauri::async_runtime::handle();
        let _runtime = handle.enter();
        Arc::new(GameProcess::adopt(
            pid,
            pl_mc::launch::detached::from_unix_ms(note.started_at_ms),
            note.shown_at_ms.map(pl_mc::launch::detached::from_unix_ms),
            wait,
            kill,
        ))
    };
    let game_id = NEXT_GAME.fetch_add(1, Ordering::Relaxed);
    {
        let mut games = state.games.lock();
        let shared_folder = Arc::new(AtomicBool::new(false));
        for other in games.in_folder(&note.game_dir) {
            other.shared_folder.store(true, Ordering::SeqCst);
            shared_folder.store(true, Ordering::SeqCst);
        }
        games.push(RunningGame {
            id: game_id,
            instance_id: note.instance_id.clone(),
            game_dir: note.game_dir.clone(),
            process: Arc::clone(&process),
            adopted: true,
            account: note.account.clone(),
            overlay_port: None,
            host_token: None,
            shared_folder,
        });
    }
    tracing::info!(instance = %note.instance_id, pid, "a game the last start left running is followed again");
    crate::commands::cleanup::status_changed(app);
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        let exit = process.wait().await;
        crate::webview_rest::wake(&app, "the adopted game exited");
        let state = app.state::<AppState>();
        let games_left = {
            let mut games = state.games.lock();
            games.remove(game_id);
            games.any()
        };
        crate::commands::cleanup::status_changed(&app);
        if !games_left {
            crate::commands::java::game_exited(&app);
            crate::prepare::game_exited(&app);
        }
        if let Some(played) = exit.play_time() {
            let started = process.started_at();
            let played = state
                .sessions
                .lock()
                .count(&note.instance_id, started, started + played);
            if let Err(error) = state
                .instances
                .record_session(&note.instance_id, played)
                .await
            {
                tracing::warn!(%error, "could not record the adopted game's play time");
            }
        }
        let _ = app.emit(
            ADOPTED_GAME_EXITED,
            AdoptedGameExit {
                game: game_id,
                instance_id: note.instance_id.clone(),
            },
        );
    });
}

/// A game that ended while no launcher followed it: its session counts up to its log's last
/// write (`DetachedGame::play_time`).
async fn record_detached_session(app: &AppHandle, note: &pl_mc::launch::DetachedGame) {
    let ended = note.ended_at_ms();
    let Some(played) = note.play_time(ended) else {
        tracing::info!(instance = %note.instance_id, "the game left running ended meanwhile; its session is not known");
        return;
    };
    let at = ended
        .and_then(|ms| jiff::Timestamp::from_millisecond(ms).ok())
        .unwrap_or_else(jiff::Timestamp::now);
    let state = app.state::<AppState>();
    match state
        .instances
        .record_session_ended(&note.instance_id, played, at)
        .await
    {
        Ok(_) => tracing::info!(
            instance = %note.instance_id,
            played_secs = played.as_secs(),
            "the game left running ended meanwhile; its session is counted"
        ),
        Err(error) => tracing::warn!(%error, "could not record the detached game's play time"),
    }
}

/// The games an earlier start left running, while this start follows them ([`adopt_detached`]),
/// oldest first.
#[tauri::command]
#[specta::specta]
pub fn game_adopted(state: State<'_, AppState>) -> Vec<AdoptedGameView> {
    state
        .games
        .lock()
        .iter()
        .filter(|game| game.adopted)
        .map(|game| {
            let since = game
                .process
                .shown_at()
                .unwrap_or_else(|| game.process.started_at());
            AdoptedGameView {
                game: game.id,
                instance_id: game.instance_id.clone(),
                since_ms: pl_mc::launch::detached::unix_ms(since),
                account: game.account.clone(),
            }
        })
        .collect()
}
