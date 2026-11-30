//! CRASH-HEAL: the crash dialog's next steps when a crash keeps coming back.
//!
//! - [`crash_seen`] counts a crash when it is the same as the instance's last one (its kind, trace,
//!   place and first suspect) since a game that ended without a crash ([`game_ended_clean`]
//!   forgets it); `crash-streak.json` beside the mod history keeps the count across restarts. The
//!   dialog says how many times in a row it happened ([`repeated`]).
//! - [`transient`]: a JVM that died in native code on a worker thread while the game loaded
//!   (FreeType's fonts, 26.x) is mostly a one-off: the dialog says so and offers to play again.
//! - "Sorunlu Modu Bul" (`features.crashSearch`, [`apply_flag`]): from the second time in a row, a
//!   mod crash that no specific fix answers offers the search over the player's own mods
//!   (`pl_mc::mods::search`): [`crash_search_start`]; the launch hands each start's result to
//!   [`search_round`] and the dialog follows it ([`crash_search_state`]); [`crash_search_end`]
//!   puts every mod back (the one found stays off when the player says so). A search a launcher
//!   left halfway is undone when the launcher starts again ([`restore_left_searches`]).

use std::path::{Path, PathBuf};
use std::sync::LazyLock;
use std::sync::atomic::{AtomicBool, Ordering};

use pl_mc::instance::Instance;
use pl_mc::launch::crash::{CrashDiagnosis, CrashKind};
use pl_mc::mods::search::{Outcome, Search, search_path};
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

#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Streak {
    minecraft: String,
    signature: String,
    count: u32,
}

fn streak_path(instance_dir: &Path) -> PathBuf {
    instance_dir.join(".launcher").join(STREAK_FILE)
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
    format!(
        "{:?}|{}|{}|{first}",
        diagnosis.kind,
        diagnosis.trace.sig,
        diagnosis.trace.phase.unwrap_or("")
    )
}

/// Counts a crash of the instance's game: one more when it is the same as the last one.
pub(crate) async fn crash_seen(state: &AppState, instance: &Instance, diagnosis: &CrashDiagnosis) {
    let Ok(instance_dir) = state.instances.instance_dir(&instance.id) else {
        return;
    };
    let path = streak_path(&instance_dir);
    let signature = signature(diagnosis);
    let _writing = WRITING.lock().await;
    let mut streak = load_streak(&path).await;
    if streak.minecraft == instance.mc_version && streak.signature == signature {
        streak.count = streak.count.saturating_add(1);
    } else {
        streak = Streak {
            minecraft: instance.mc_version.clone(),
            signature,
            count: 1,
        };
    }
    let saved = match serde_json::to_vec(&streak) {
        Ok(bytes) => pl_mc::paths::write_atomic(&path, &bytes).await.err(),
        Err(_) => None,
    };
    if let Some(error) = saved {
        tracing::debug!(%error, "the crash streak was not saved");
    }
}

/// How many times in a row the instance's last crash happened (1 for a first one).
pub(crate) async fn repeated(state: &AppState, instance: &Instance) -> u32 {
    let Ok(instance_dir) = state.instances.instance_dir(&instance.id) else {
        return 1;
    };
    let streak = load_streak(&streak_path(&instance_dir)).await;
    if streak.minecraft == instance.mc_version {
        streak.count.max(1)
    } else {
        1
    }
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
        let _ = tokio::fs::remove_file(streak_path(&instance_dir)).await;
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

/// Crashes the search can answer: mods stopping the game or crashing it.
pub(crate) fn searchable(kind: CrashKind) -> bool {
    matches!(
        kind,
        CrashKind::ModError
            | CrashKind::ModCrash
            | CrashKind::Unknown
            | CrashKind::IncompatibleMods
            | CrashKind::MissingDependency
    )
}

// --- "Sorunlu Modu Bul" -------------------------------------------------------------------------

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
    /// The last counted start crashed (`false`: it opened); `None` before the first.
    pub last_crashed: Option<bool>,
    /// How it ended; `None` while it goes on.
    pub outcome: Option<CrashSearchOutcomeView>,
}

#[derive(Debug, Clone, Serialize, specta::Type)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum CrashSearchOutcomeView {
    /// The game opens without this mod and crashes with it.
    Found { name: String },
    /// It crashes without any of the player's own mods too.
    NotInMods,
    /// The starts did not agree.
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
    CrashSearchView {
        starts: search.starts,
        last_crashed: search.last_crashed,
        left: search.starts_left(),
        total: count(search.units.len()),
        suspects: count(search.suspects.len()),
        aside_count: if search.outcome.is_some() {
            0
        } else {
            count(aside.len())
        },
        aside: if search.outcome.is_some() {
            Vec::new()
        } else {
            aside.into_iter().take(ASIDE_SHOWN).collect()
        },
        outcome: search.outcome.map(|outcome| match outcome {
            Outcome::Found { unit } => CrashSearchOutcomeView::Found {
                name: search
                    .units
                    .get(unit)
                    .map(|unit| unit.name.clone())
                    .unwrap_or_default(),
            },
            Outcome::NotInMods => CrashSearchOutcomeView::NotInMods,
            Outcome::Unclear => CrashSearchOutcomeView::Unclear,
        }),
    }
}

fn instance_search_path(state: &AppState, instance_id: &str) -> CmdResult<PathBuf> {
    let instance_dir = state
        .instances
        .instance_dir(instance_id)
        .map_err(CmdError::from)?;
    Ok(search_path(&instance_dir))
}

/// Starts "Sorunlu Modu Bul" for the instance's last crash: its first start goes without every
/// mod of the player's own (they are set aside now). Refused while the instance's game runs.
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
    let path = instance_search_path(&state, &instance_id)?;
    let _writing = WRITING.lock().await;
    // A search left from before ends first (its mods come back).
    Search::restore(&path, None).await.map_err(CmdError::from)?;
    let signature = crate::commands::modhealth::last_crash(&app, &instance_id)
        .map(|diagnosis| signature(&diagnosis))
        .unwrap_or_default();
    let (units, mods_dir) = crate::commands::modhealth::search_units(&state, &instance).await?;
    let Some(mut search) = Search::new(&instance.mc_version, &mods_dir, &signature, units) else {
        return Err(CmdError::new(
            "ARAMA-MOD-YOK",
            pl_lang::pick(
                "Aranacak kendi modun yok.",
                "You have no mods of your own to look through.",
            ),
            "no mods of the player's own to set aside",
        ));
    };
    if let Err(error) = search.apply(&path).await {
        // Whatever was set aside comes back.
        let _ = Search::restore(&path, None).await;
        return Err(error.into());
    }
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
    let path = instance_search_path(&state, &instance_id)?;
    Ok(Search::load(&path).await.as_ref().map(view_of))
}

/// Ends the instance's search: every mod it set aside comes back, except the one it found when
/// `keep_off` (it stays turned off, as the player's own choice).
#[tauri::command]
#[specta::specta]
pub async fn crash_search_end(
    state: State<'_, AppState>,
    instance_id: String,
    keep_off: bool,
) -> CmdResult<()> {
    refuse_while_running(&state, &instance_id)?;
    let path = instance_search_path(&state, &instance_id)?;
    let _writing = WRITING.lock().await;
    let found = Search::load(&path).await.and_then(|search| {
        search
            .found()
            .map(|unit| (search.mods_dir.clone(), unit.file.clone()))
    });
    Search::restore(&path, None).await.map_err(CmdError::from)?;
    if keep_off && let Some((mods_dir, file)) = found {
        let jar = mods_dir.join(&file);
        if jar.is_file() {
            pl_mc::mods::set_enabled(&jar, false)
                .await
                .map_err(CmdError::from)?;
        }
    }
    Ok(())
}

/// What one start of a search ended with.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Round {
    /// It crashed again.
    Crashed,
    /// It opened and ran past its loading.
    Opened,
    /// Neither said anything (closed while it opened, or frozen and closed): the same start again.
    Nothing,
}

/// A game of the instance ended while a search goes on: its result moves the search on (the next
/// start's mods are set aside now, or every mod comes back when it ended). True when the instance
/// has a search: the dialog follows it instead of the crash help.
pub(crate) async fn search_round(state: &AppState, instance_id: &str, round: Round) -> bool {
    let Ok(path) = instance_search_path(state, instance_id) else {
        return false;
    };
    let _writing = WRITING.lock().await;
    let Some(mut search) = Search::load(&path).await else {
        return false;
    };
    if search.outcome.is_some() {
        // It ended and waits for the player's answer: a game of theirs meanwhile is theirs.
        return false;
    }
    match round {
        Round::Crashed => search.record(true),
        Round::Opened => search.record(false),
        Round::Nothing => return true,
    }
    if let Err(error) = search.apply(&path).await {
        tracing::warn!(%error, "the crash search could not set the next start's mods");
    }
    tracing::info!(
        instance = %instance_id,
        starts = search.starts,
        suspects = search.suspects.len(),
        ended = search.outcome.is_some(),
        "crash search start counted"
    );
    true
}

/// When the launcher starts: a search a launcher left halfway is undone (its mods come back).
pub(crate) fn restore_left_searches(app: &AppHandle) {
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        let state = app.state::<AppState>();
        let Ok(instances) = state.instances.list().await else {
            return;
        };
        for instance in instances {
            let Ok(path) = instance_search_path(&state, &instance.id) else {
                continue;
            };
            if !tokio::fs::try_exists(&path).await.unwrap_or(false) {
                continue;
            }
            let _writing = WRITING.lock().await;
            match Search::restore(&path, None).await {
                Ok(Some(_)) => {
                    tracing::info!(instance = %instance.id, "a crash search left halfway was undone")
                }
                Ok(None) => {}
                Err(error) => tracing::warn!(%error, "a crash search left halfway was not undone"),
            }
        }
    });
}
