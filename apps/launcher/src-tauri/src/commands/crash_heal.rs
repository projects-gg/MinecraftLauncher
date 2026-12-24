//! CRASH-HEAL: the crash dialog's next steps when a crash keeps coming back.
//!
//! - [`crash_seen`] counts a crash when it is the same as the instance's last one (its kind, trace,
//!   place and first suspect) since a game that ended without a crash ([`game_ended_clean`]
//!   forgets it), with whether it came before the game got to play and how long the game had been
//!   on screen; `crash-streak.json` beside the mod history keeps it across restarts. The dialog
//!   says how many times in a row it happened ([`streak`]).
//! - [`transient`]: a JVM that died in native code on a worker thread while the game loaded
//!   (FreeType's fonts, 26.x) is mostly a one-off: the dialog says so and offers to play again.
//! - "Sorunlu Modu Bul" (`features.crashSearch`, [`apply_flag`]): from the second time in a row, a
//!   mod crash that came before the game got to play and that no specific fix answers offers the
//!   search over the player's own mods (`pl_mc::mods::search`). [`crash_search_start`] only
//!   makes the plan. Each start is a launch with `LaunchSettings::crash_search`: it plays in a
//!   folder of its own ([`start_folder`], `pl_data::search_start`: the game folder without its
//!   worlds, its mods without the ones the start leaves out), so nothing of the player's changes
//!   and a version switch, a data folder move or a launcher that stopped halfway leaves nothing
//!   to put back. The launch hands the start's result to [`start_ended`] and the folder goes.
//!   [`crash_search_end`] ends the search; the mod found (and the mods that need it) go off only
//!   when the player says so.
//! - The crash dialog's ladder (CRASH-ENDS, `pl_mc::launch::crash::next_step`): the streak keeps
//!   which of its steps it took ([`took`]: the game files checked by [`crash_check_files`], the
//!   driver's update said, the search ended, a repair that ran), so the same crash again goes on to
//!   the next one, and whether the launcher answered a crash by itself since the last game that
//!   worked (CRASH-2220: only once, whatever crashes next).
//! - What the dialog offered, and whether the next game worked or crashed again, is counted for
//!   usage data ([`offered`], `fix.<step>.ok` and `fix.<step>.again`): no mod, no name.

use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::LazyLock;
use std::sync::atomic::{AtomicBool, Ordering};

use pl_lang::pick;
use pl_mc::instance::Instance;
use pl_mc::launch::crash::{
    CoverBy, CrashDiagnosis, CrashKind, CrashLeft, CrashStep, CrashTried, search_answers,
};
use pl_mc::mods::search::{Outcome, Said, Search, search_path};
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Manager, State};

use crate::commands::versions::refuse_while_running;
use crate::error::{CmdError, CmdResult};
use crate::state::AppState;

static FLAG: AtomicBool = AtomicBool::new(false);

/// The signed config's `features.crashSearch`, from every applied content snapshot.
pub(crate) fn apply_flag(on: bool) {
    FLAG.store(on, Ordering::Relaxed);
}

/// Whether "Sorunlu Modu Bul" is on.
pub(crate) fn on() -> bool {
    FLAG.load(Ordering::Relaxed)
}

/// One change of an instance's streak or search at a time.
static WRITING: LazyLock<tokio::sync::Mutex<()>> = LazyLock::new(Default::default);

// --- the streak ---------------------------------------------------------------------------------

const STREAK_FILE: &str = "crash-streak.json";
/// The folder a search start plays in, beside the instance's notes.
const START_FOLDER: &str = "search-start";

#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Streak {
    minecraft: String,
    signature: String,
    count: u32,
    /// The last crash came before the game got to play (it never left its loading).
    #[serde(default)]
    startup: bool,
    /// How long the game had been on screen when it crashed (seconds; 0 before its window).
    #[serde(default)]
    on_screen_secs: u64,
    /// The last crash's kind, error and place ([`shape`]): what a search looks for.
    #[serde(default)]
    shape: String,
    /// CRASH-ENDS: the times in the streak the dialog took a step of its ladder ([`Took`]; 0 for
    /// not yet): the game files checked, the graphics driver's update said, the search ended.
    #[serde(default)]
    files_at: u32,
    #[serde(default)]
    driver_at: u32,
    #[serde(default)]
    search_at: u32,
    /// CRASH-2220: a repair of the crash ran.
    #[serde(default)]
    repair_at: u32,
    /// The launcher answered a crash by itself since the last game that worked: kept when another
    /// crash follows, so two crashes never start the game in turns.
    #[serde(default)]
    covered: bool,
    /// What the dialog offered for the last crash ([`offered`]); empty before it did.
    #[serde(default)]
    offered: String,
}

/// The instance's streak as the crash dialog reads it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct StreakInfo {
    /// Times in a row (1 for a first one).
    pub count: u32,
    /// The crash came before the game got to play.
    pub startup: bool,
    /// Steps an earlier crash of the streak took (a search that ended counts at once).
    pub tried: CrashTried,
}

/// A step of the crash dialog's ladder the streak remembers (CRASH-ENDS).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Took {
    /// "Dosyaları Onarın" ([`crash_check_files`]).
    Files,
    /// The dialog said to update the graphics driver (or macOS).
    Driver,
    /// "Sorunlu Modu Bul" ended with an answer.
    Search,
    /// "Onarın" ran for the crash.
    Repair,
    /// The launcher answers the crash by itself.
    Covered,
}

fn streak_path(instance_dir: &Path) -> PathBuf {
    instance_dir.join(".launcher").join(STREAK_FILE)
}

fn start_folder_of(instance_dir: &Path) -> PathBuf {
    instance_dir.join(".launcher").join(START_FOLDER)
}

async fn load_streak(path: &Path) -> Streak {
    match tokio::fs::read(path).await {
        Ok(bytes) => serde_json::from_slice(&bytes).unwrap_or_default(),
        Err(_) => Streak::default(),
    }
}

/// A crash in closed words: its kind, trace and place, and the first mod it points at. Two
/// crashes with the same one are the same crash coming back.
pub(crate) fn signature(diagnosis: &CrashDiagnosis) -> String {
    let first = diagnosis
        .suspects
        .first()
        .and_then(|s| {
            s.mod_id
                .clone()
                .or_else(|| s.mixin_config.clone())
                .or_else(|| s.class_name.clone())
                .or_else(|| s.file.clone())
        })
        .unwrap_or_default()
        .to_lowercase();
    format!("{}|{first}", shape(diagnosis))
}

/// A crash's shape for a search: its kind, its error (the trace's first two words:
/// `java/RuntimeException`, `exit/1`, `native/freetype`) and where the game was. A start that
/// leaves mods out can change which mod a trace names, never what failed.
pub(crate) fn shape(diagnosis: &CrashDiagnosis) -> String {
    let head: Vec<&str> = diagnosis.trace.sig.split('/').take(2).collect();
    format!(
        "{:?}|{}|{}",
        diagnosis.kind,
        head.join("/"),
        diagnosis.trace.phase.unwrap_or("")
    )
}

/// Counts a crash of the instance's game: one more when it is the same as the last one. `startup`:
/// it came before the game got to play; `on_screen_secs`: how long its window had shown.
pub(crate) async fn crash_seen(
    state: &AppState,
    instance: &Instance,
    diagnosis: &CrashDiagnosis,
    startup: bool,
    on_screen_secs: u64,
) {
    let Ok(instance_dir) = state.instances.instance_dir(&instance.id) else {
        return;
    };
    let path = streak_path(&instance_dir);
    let signature = signature(diagnosis);
    let _writing = WRITING.lock().await;
    let mut streak = load_streak(&path).await;
    if !streak.offered.is_empty() {
        crate::telemetry::fix_ended(&streak.offered, false);
        streak.offered.clear();
    }
    if streak.minecraft == instance.mc_version && streak.signature == signature {
        streak.count = streak.count.saturating_add(1);
    } else {
        streak = Streak {
            minecraft: instance.mc_version.clone(),
            signature,
            count: 1,
            covered: streak.covered,
            ..Streak::default()
        };
    }
    streak.startup = startup;
    streak.on_screen_secs = on_screen_secs;
    streak.shape = shape(diagnosis);
    let saved = match serde_json::to_vec(&streak) {
        Ok(bytes) => pl_mc::paths::write_atomic(&path, &bytes).await.err(),
        Err(_) => None,
    };
    if let Some(error) = saved {
        tracing::debug!(%error, "the crash streak was not saved");
    }
}

/// The instance's last crash streak.
pub(crate) async fn streak(state: &AppState, instance: &Instance) -> StreakInfo {
    let Ok(instance_dir) = state.instances.instance_dir(&instance.id) else {
        return StreakInfo {
            count: 1,
            startup: false,
            tried: CrashTried::default(),
        };
    };
    let streak = load_streak(&streak_path(&instance_dir)).await;
    if streak.minecraft == instance.mc_version {
        let count = streak.count.max(1);
        let earlier = |at: u32| at > 0 && at < count;
        StreakInfo {
            count,
            startup: streak.startup,
            tried: CrashTried {
                files: earlier(streak.files_at),
                driver: earlier(streak.driver_at),
                search: streak.search_at > 0,
                repair: earlier(streak.repair_at),
                covered: streak.covered,
            },
        }
    } else {
        StreakInfo {
            count: 1,
            startup: false,
            tried: CrashTried::default(),
        }
    }
}

/// The instance's streak took `step` now: the same crash again goes on to the next one. A view
/// of the same crash again (the troubleshooter's) still shows it.
pub(crate) async fn took(state: &AppState, instance_id: &str, step: Took) {
    let Ok(instance_dir) = state.instances.instance_dir(instance_id) else {
        return;
    };
    let _writing = WRITING.lock().await;
    took_in(&instance_dir, step).await;
}

/// [`took`] with [`WRITING`] held.
async fn took_in(instance_dir: &Path, step: Took) {
    let path = streak_path(instance_dir);
    let mut streak = load_streak(&path).await;
    let count = streak.count;
    if count == 0 {
        return;
    }
    let at = match step {
        Took::Files => &mut streak.files_at,
        Took::Driver => &mut streak.driver_at,
        Took::Search => &mut streak.search_at,
        Took::Repair => &mut streak.repair_at,
        Took::Covered => {
            streak.covered = true;
            save_step(&path, &streak).await;
            return;
        }
    };
    if *at != 0 {
        return;
    }
    *at = count;
    save_step(&path, &streak).await;
}

async fn save_step(path: &Path, streak: &Streak) {
    let saved = match serde_json::to_vec(streak) {
        Ok(bytes) => pl_mc::paths::write_atomic(path, &bytes).await.err(),
        Err(_) => None,
    };
    if let Some(error) = saved {
        tracing::debug!(%error, "the crash streak's step was not saved");
    }
}

/// The dialog's step in a word for usage data, a closed list.
fn step_word(step: CrashStep) -> &'static str {
    use pl_mc::instance::OptionsFix;
    match step {
        CrashStep::Rollback => "rollback",
        CrashStep::Repair => "repair",
        CrashStep::TurnOff => "turnOff",
        CrashStep::Cover { by } => match by {
            CoverBy::Again => "auto.again",
            CoverBy::Repair => "auto.repair",
            CoverBy::Splash => "auto.splash",
        },
        CrashStep::ResetArgs => "args",
        CrashStep::Memory => "memory",
        CrashStep::InstallJava => "java",
        CrashStep::Options { fix, .. } => match fix {
            OptionsFix::Packs => "packs",
            OptionsFix::Mipmaps => "mipmaps",
            OptionsFix::ViewDistance => "view",
            OptionsFix::Shader => "shader",
            OptionsFix::SoundDevice => "sound",
            OptionsFix::Splash => "splash",
        },
        CrashStep::Files => "files",
        CrashStep::Search => "search",
        CrashStep::PlayAgain { left: None } => "play",
        CrashStep::PlayAgain {
            left: Some(CrashLeft::Driver | CrashLeft::MacUpdate),
        } => "driver",
        CrashStep::PlayAgain {
            left: Some(CrashLeft::Support),
        } => "support",
        CrashStep::PlayAgain { left: Some(_) } => "left",
    }
}

/// The dialog offers `step` for the instance's last crash: the next game says how it went.
pub(crate) async fn offered(state: &AppState, instance_id: &str, step: CrashStep) {
    let Ok(instance_dir) = state.instances.instance_dir(instance_id) else {
        return;
    };
    let path = streak_path(&instance_dir);
    let _writing = WRITING.lock().await;
    let mut streak = load_streak(&path).await;
    // A later look at the same crash (the troubleshooter's) changes nothing.
    if streak.count == 0 || !streak.offered.is_empty() {
        return;
    }
    step_word(step).clone_into(&mut streak.offered);
    save_step(&path, &streak).await;
}

/// The instance's next start checks every game and Java file on its way, without asking
/// (CRASH-2220: a start that failed without a word), and the streak knows it.
pub(crate) async fn check_files_too(state: &AppState, instance_id: &str) {
    let Ok(instance_dir) = state.instances.instance_dir(instance_id) else {
        return;
    };
    crate::commands::instances::request_file_check(&instance_dir);
    let _writing = WRITING.lock().await;
    took_in(&instance_dir, Took::Files).await;
}

/// A game of the instance ended without a crash: its streak is over (in the background).
pub(crate) fn game_ended_clean(app: &AppHandle, instance_id: &str) {
    let app = app.clone();
    let instance_id = instance_id.to_owned();
    tauri::async_runtime::spawn(async move {
        let state = app.state::<AppState>();
        let Ok(instance_dir) = state.instances.instance_dir(&instance_id) else {
            return;
        };
        let _writing = WRITING.lock().await;
        let path = streak_path(&instance_dir);
        let streak = load_streak(&path).await;
        if !streak.offered.is_empty() {
            crate::telemetry::fix_ended(&streak.offered, true);
        }
        let _ = tokio::fs::remove_file(path).await;
    });
}

/// A JVM that died in native code on a worker thread while the game was loading its resources
/// (Minecraft 26.x's fonts in `freetype.dll`): mostly a one-off, told so the first time.
pub(crate) fn transient(diagnosis: &CrashDiagnosis, repeated: u32) -> bool {
    let trace = &diagnosis.trace;
    repeated <= 1
        && diagnosis.kind == CrashKind::Unknown
        && trace.sig.starts_with("native/")
        && (trace.sig == "native/freetype"
            || trace.fault.is_some_and(|fault| fault.thread() == "worker"))
}

/// Crashes the search can answer: mods stopping the game, before it got to play (an in-game crash
/// would let every start "open" at the title screen and blame the last suspect).
pub(crate) fn searchable(kind: CrashKind, streak: StreakInfo) -> bool {
    streak.startup && search_answers(kind)
}

// --- "Sorunlu Modu Bul" -------------------------------------------------------------------------

/// What the last start said, for the dialog.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub enum CrashSearchLast {
    /// It crashed the same way again.
    Crashed,
    /// It opened and was closed after it got past the crash.
    Opened,
    /// It was closed before it got that far: the same start again.
    Early,
    /// It crashed another way: the same start again.
    Other,
}

/// The search as the dialog shows it.
#[derive(Debug, Clone, Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct CrashSearchView {
    /// Starts whose result counted.
    pub starts: u32,
    /// Starts still to come, about.
    pub left: u32,
    /// The player's own mods it looks through.
    pub total: u32,
    /// Mods that may still be the one.
    pub suspects: u32,
    /// The mods the next start goes without (their names, a few).
    pub aside: Vec<String>,
    /// How many mods the next start goes without.
    pub aside_count: u32,
    /// What the last start said; `None` before the first.
    pub last: Option<CrashSearchLast>,
    /// How it ended; `None` while it goes on.
    pub outcome: Option<CrashSearchOutcomeView>,
}

#[derive(Debug, Clone, Serialize, specta::Type)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum CrashSearchOutcomeView {
    /// The game opens without this mod and crashes with it. `needing`: the player's mods that
    /// need it (they go off with it).
    Found { name: String, needing: Vec<String> },
    /// It crashes without any of the player's own mods too.
    NotInMods,
    /// The starts did not agree, or kept crashing another way.
    Unclear,
}

/// Names shown for the mods a start goes without.
const ASIDE_SHOWN: usize = 4;

fn view_of(search: &Search) -> CrashSearchView {
    let aside: Vec<String> = search
        .test
        .iter()
        .filter_map(|&unit| search.units.get(unit))
        .map(|unit| unit.name.clone())
        .collect();
    let count = |n: usize| u32::try_from(n).unwrap_or(u32::MAX);
    let ended = search.outcome.is_some();
    CrashSearchView {
        starts: search.starts,
        left: search.starts_left(),
        total: count(search.units.len()),
        suspects: count(search.suspects.len()),
        aside_count: if ended { 0 } else { count(aside.len()) },
        aside: if ended {
            Vec::new()
        } else {
            aside.into_iter().take(ASIDE_SHOWN).collect()
        },
        last: search.last.map(|said| match said {
            Said::Crashed => CrashSearchLast::Crashed,
            Said::Opened => CrashSearchLast::Opened,
            Said::Early => CrashSearchLast::Early,
            Said::Other => CrashSearchLast::Other,
        }),
        outcome: search.outcome.map(|outcome| match outcome {
            Outcome::Found { .. } => {
                let mut found = search.found_with_dependents().into_iter();
                CrashSearchOutcomeView::Found {
                    name: found
                        .next()
                        .map(|unit| unit.name.clone())
                        .unwrap_or_default(),
                    needing: found.map(|unit| unit.name.clone()).collect(),
                }
            }
            Outcome::NotInMods => CrashSearchOutcomeView::NotInMods,
            Outcome::Unclear => CrashSearchOutcomeView::Unclear,
        }),
    }
}

fn instance_dir_of(state: &AppState, instance_id: &str) -> CmdResult<PathBuf> {
    state
        .instances
        .instance_dir(instance_id)
        .map_err(CmdError::from)
}

fn search_gone() -> CmdError {
    CmdError::new(
        "ARAMA-YOK",
        pick(
            "Bu arama artık yok. Gerekirse yeniden başlatın.",
            "This search is over. Start it again if you need it.",
        ),
        "no crash search for the instance",
    )
}

/// Starts "Sorunlu Modu Bul" for the instance's last crash: only its plan, nothing changes in the
/// player's folders (each start plays in a folder of its own).
#[tauri::command]
#[specta::specta]
pub async fn crash_search_start(
    app: AppHandle,
    state: State<'_, AppState>,
    instance_id: String,
) -> CmdResult<CrashSearchView> {
    refuse_while_running(&state, &instance_id)?;
    let instance = state
        .instances
        .get(&instance_id)
        .await
        .map_err(CmdError::from)?;
    let instance_dir = instance_dir_of(&state, &instance_id)?;
    let path = search_path(&instance_dir);
    let _writing = WRITING.lock().await;
    let streak = load_streak(&streak_path(&instance_dir)).await;
    let shape = crate::commands::modhealth::last_crash(&app, &instance_id)
        .map(|diagnosis| shape(&diagnosis))
        .unwrap_or(streak.shape);
    let (units, _) = crate::commands::modhealth::search_units(&state, &instance).await?;
    let Some(search) = Search::new(&instance.mc_version, &shape, streak.on_screen_secs, units)
    else {
        return Err(CmdError::new(
            "ARAMA-MOD-YOK",
            pick(
                "Aranacak kendi modunuz yok.",
                "You have no mods of your own to look through.",
            ),
            "no mods of the player's own to leave out",
        ));
    };
    search.save(&path).await.map_err(CmdError::from)?;
    tracing::info!(instance = %instance_id, mods = search.units.len(), "crash search started");
    Ok(view_of(&search))
}

/// The instance's search, if one goes on or ended waiting for the player's answer.
#[tauri::command]
#[specta::specta]
pub async fn crash_search_state(
    state: State<'_, AppState>,
    instance_id: String,
) -> CmdResult<Option<CrashSearchView>> {
    let path = search_path(&instance_dir_of(&state, &instance_id)?);
    Ok(Search::load(&path).await.as_ref().map(view_of))
}

/// Ends the instance's search. `keep_off`: the mod it found goes off, with the player's mods that
/// need it (they cannot run without it); returns their names. Nothing else changes: the starts
/// played in folders of their own.
#[tauri::command]
#[specta::specta]
pub async fn crash_search_end(
    state: State<'_, AppState>,
    instance_id: String,
    keep_off: bool,
) -> CmdResult<Vec<String>> {
    refuse_while_running(&state, &instance_id)?;
    let instance_dir = instance_dir_of(&state, &instance_id)?;
    let path = search_path(&instance_dir);
    let _writing = WRITING.lock().await;
    let search = Search::load(&path).await;
    let mut turned_off = Vec::new();
    if keep_off && let Some(search) = &search {
        let mods = state
            .instances
            .game_dir(&instance_id)
            .map_err(CmdError::from)?
            .join("mods");
        for unit in search.found_with_dependents() {
            let jar = mods.join(&unit.file);
            if jar.is_file() {
                pl_mc::mods::set_enabled(&jar, false)
                    .await
                    .map_err(CmdError::from)?;
                turned_off.push(unit.name.clone());
            }
        }
    }
    Search::remove(&path).await.map_err(CmdError::from)?;
    remove_start_folder(&instance_dir).await;
    // An answer, kept or not: the same crash again is not offered the search again (CRASH-ENDS).
    if search.is_some_and(|search| search.outcome.is_some()) {
        took_in(&instance_dir, Took::Search).await;
    }
    Ok(turned_off)
}

/// "Dosyaları Onarın" (CRASH-ENDS): the instance's next start checks every game and Java file by
/// its hash and fetches again what differs (as a first install does); the crash's streak
/// remembers it, so the same crash again goes on to the next step.
#[tauri::command]
#[specta::specta]
pub async fn crash_check_files(state: State<'_, AppState>, instance_id: String) -> CmdResult<()> {
    refuse_while_running(&state, &instance_id)?;
    let instance_dir = instance_dir_of(&state, &instance_id)?;
    crate::commands::instances::request_file_check(&instance_dir);
    let _writing = WRITING.lock().await;
    took_in(&instance_dir, Took::Files).await;
    tracing::info!(instance = %instance_id, "the crash dialog asked for a file check");
    Ok(())
}

/// Before a start's downloads: refused while another game of the instance runs, and without a
/// search going on.
pub(crate) async fn check_start(state: &AppState, instance_id: &str) -> CmdResult<()> {
    if state.games.lock().of_instance(instance_id) {
        return Err(CmdError::new(
            "ARAMA-OYUN-ACIK",
            pick(
                "Arama denemesi için önce bu kurulumun açık oyununu kapatın.",
                "Close this instance's open game before the search's next try.",
            ),
            "another game of the instance runs",
        ));
    }
    let path = search_path(&instance_dir_of(state, instance_id)?);
    match Search::load(&path).await {
        Some(search) if search.outcome.is_none() => Ok(()),
        _ => Err(search_gone()),
    }
}

/// The folder a start plays in, made now from the real game folder (`pl_data::search_start`):
/// the game folder without its worlds, its mods without the ones this start leaves out. A search
/// whose Minecraft version or mods changed since it began ends here (its plan no longer fits).
pub(crate) async fn start_folder(
    state: &AppState,
    instance: &Instance,
    game_dir: &Path,
) -> CmdResult<PathBuf> {
    let instance_dir = instance_dir_of(state, &instance.id)?;
    let path = search_path(&instance_dir);
    let _writing = WRITING.lock().await;
    let Some(search) = Search::load(&path).await.filter(|s| s.outcome.is_none()) else {
        return Err(search_gone());
    };
    let mods = game_dir.join("mods");
    let fits = search.minecraft == instance.mc_version
        && search
            .units
            .iter()
            .all(|unit| mods.join(&unit.file).is_file());
    if !fits {
        let _ = Search::remove(&path).await;
        return Err(CmdError::new(
            "ARAMA-DEGISTI",
            pick(
                "Kurulumun sürümü ya da modları değiştiği için arama bitti. Gerekirse yeniden başlatın.",
                "The search ended because the instance's version or mods changed. Start it again if you need it.",
            ),
            "the search's Minecraft version or mods are gone",
        ));
    }
    let folder = start_folder_of(&instance_dir);
    let left_out = search.left_out();
    let (from, to) = (game_dir.to_path_buf(), folder.clone());
    let made =
        tokio::task::spawn_blocking(move || pl_data::search_start::make(&from, &to, &left_out))
            .await
            .map_err(CmdError::internal)?;
    let made = match made {
        Ok(made) => made,
        Err(error) => {
            // Nothing half made stays behind.
            remove_start_folder(&instance_dir).await;
            return Err(match error {
                // A disk without folder links (exFAT, FAT32) or a network share: the start would
                // miss what the game reads.
                pl_data::search_start::MakeError::Link { .. } => CmdError::new(
                    "ARAMA-BAGLANTI",
                    pick(
                        "Arama denemesi bu diskte hazırlanamadı. Veri klasörünü bilgisayarınızın kendi diskine taşıyıp tekrar deneyin.",
                        "The search's try couldn't be prepared on this disk. Move the data folder to your computer's own disk and try again.",
                    ),
                    error.to_string(),
                ),
                pl_data::search_start::MakeError::Io(_) => CmdError::new(
                    "ARAMA-KLASOR",
                    pick(
                        "Arama denemesinin klasörü hazırlanamadı. Diskte yer olduğundan emin olup tekrar deneyin.",
                        "The search's try folder couldn't be prepared. Make sure there's room on the disk and try again.",
                    ),
                    error.to_string(),
                ),
            });
        }
    };
    tracing::info!(
        instance = %instance.id,
        mods = made.mods,
        left_out = made.left_out,
        linked = made.linked,
        copied = made.copied,
        "crash search start folder made"
    );
    Ok(folder)
}

/// A search start ended: what it said moves the search on (`crash`: its crash, analyzed;
/// `on_screen_secs`: how long its window showed), and its folder goes. True when the instance
/// has a search (the dialog then follows it instead of the crash help).
pub(crate) async fn start_ended(
    state: &AppState,
    instance_id: &str,
    crash: Option<&CrashDiagnosis>,
    on_screen_secs: Option<u64>,
) -> bool {
    let Ok(instance_dir) = instance_dir_of(state, instance_id) else {
        return false;
    };
    let path = search_path(&instance_dir);
    let _writing = WRITING.lock().await;
    remove_start_folder(&instance_dir).await;
    let Some(mut search) = Search::load(&path).await else {
        return false;
    };
    let said = match crash {
        // A freeze closed, or Java misreading a path: nothing about the mods.
        Some(crash) if crash.kind == CrashKind::NotResponding || crash.trace.path_letters => {
            Said::Early
        }
        Some(crash) if search.same_crash(&shape(crash)) => Said::Crashed,
        Some(_) => Said::Other,
        None if on_screen_secs.is_some_and(|secs| secs >= search.open_after_secs()) => Said::Opened,
        None => Said::Early,
    };
    search.record(said);
    if let Err(error) = search.save(&path).await {
        tracing::warn!(%error, "the crash search's state was not saved");
    }
    tracing::info!(
        instance = %instance_id,
        ?said,
        starts = search.starts,
        suspects = search.suspects.len(),
        ended = search.outcome.is_some(),
        "crash search start counted"
    );
    true
}

async fn remove_start_folder(instance_dir: &Path) {
    let folder = start_folder_of(instance_dir);
    if let Err(error) = tokio::task::spawn_blocking(move || pl_data::search_start::remove(&folder))
        .await
        .unwrap_or(Ok(()))
    {
        tracing::warn!(%error, "a crash search start's folder was not deleted");
    }
}

/// When the launcher starts: a start folder a launcher left behind goes (a search's plan stays;
/// nothing of the player's was changed).
pub(crate) fn remove_left_folders(app: &AppHandle) {
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        let state = app.state::<AppState>();
        let Ok(instances) = state.instances.list().await else {
            return;
        };
        let folders: HashSet<PathBuf> = instances
            .iter()
            .filter_map(|instance| state.instances.instance_dir(&instance.id).ok())
            .map(|dir| start_folder_of(&dir))
            .collect();
        for folder in folders {
            if tokio::fs::try_exists(&folder).await.unwrap_or(false)
                && let Some(dir) = folder.parent().and_then(Path::parent)
            {
                remove_start_folder(dir).await;
            }
        }
    });
}
