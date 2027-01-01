//! The crash streak of an instance (CRASH-HEAL): how many times in a row the same crash came, which
//! steps the dialog took for it and whether the launcher answered one by itself
//! (`<instance>/.launcher/crash-streak.json`), until a game works again.
//!
//! What the launcher does by itself it does once (CRASH-2220): [`step_once`] writes that down before
//! it says so, and when it cannot, the dialog comes instead. The process remembers it too, so a
//! file that cannot be written never lets a crash start the game over and over; the file is what
//! two launchers on one data folder share.

use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::LazyLock;

use parking_lot::Mutex;
use serde::{Deserialize, Serialize};

use super::next::{CrashStep, CrashTried, StepFacts, next_step};
use super::{CrashDiagnosis, trace::CrashTrace};
use crate::launch::LOADING_GRACE;
use crate::paths::write_atomic;

const STREAK_FILE: &str = "crash-streak.json";

/// One change of a streak at a time.
static WRITING: LazyLock<tokio::sync::Mutex<()>> = LazyLock::new(Default::default);
/// Instances whose crash the launcher answered by itself since their last game that worked.
static COVERED: LazyLock<Mutex<HashSet<PathBuf>>> = LazyLock::new(Default::default);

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
    /// What the dialog offered for the last crash, in a word for usage data; empty before it did.
    #[serde(default)]
    offered: String,
}

/// The instance's streak as the crash dialog reads it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StreakInfo {
    /// Times in a row (1 for a first one).
    pub count: u32,
    /// The crash came before the game got to play.
    pub startup: bool,
    /// Steps an earlier crash of the streak took (a search that ended counts at once).
    pub tried: CrashTried,
}

impl StreakInfo {
    /// Nothing known: a first crash the launcher does not answer by itself.
    pub fn unknown() -> Self {
        Self {
            count: 1,
            startup: false,
            tried: CrashTried {
                covered: true,
                ..CrashTried::default()
            },
        }
    }
}

/// A step of the crash dialog's ladder the streak remembers (CRASH-ENDS).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Took {
    /// "Dosyaları Onarın".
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

async fn load(path: &Path) -> Streak {
    match tokio::fs::read(path).await {
        Ok(bytes) => serde_json::from_slice(&bytes).unwrap_or_default(),
        Err(_) => Streak::default(),
    }
}

/// Whether the streak was written.
async fn save(path: &Path, streak: &Streak) -> bool {
    let Ok(bytes) = serde_json::to_vec(streak) else {
        return false;
    };
    match write_atomic(path, &bytes).await {
        Ok(()) => true,
        Err(error) => {
            tracing::debug!(%error, "the crash streak was not saved");
            false
        }
    }
}

/// A crash in closed words: its kind, trace and place, and the first mod it points at. Two
/// crashes with the same one are the same crash coming back.
fn signature(diagnosis: &CrashDiagnosis) -> String {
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
pub fn shape(diagnosis: &CrashDiagnosis) -> String {
    let CrashTrace { sig, phase, .. } = &diagnosis.trace;
    let head: Vec<&str> = sig.split('/').take(2).collect();
    format!(
        "{:?}|{}|{}",
        diagnosis.kind,
        head.join("/"),
        phase.unwrap_or("")
    )
}

/// Counts a crash of the instance's game: one more when it is the same as the last one. `startup`:
/// it came before the game got to play; `on_screen_secs`: how long its window had shown. Returns
/// what the dialog had offered when that did not help: the start it was for failed again, or the
/// same crash came back in game.
pub async fn crash_seen(
    instance_dir: &Path,
    minecraft: &str,
    diagnosis: &CrashDiagnosis,
    startup: bool,
    on_screen_secs: u64,
) -> Option<String> {
    let path = streak_path(instance_dir);
    let signature = signature(diagnosis);
    let _writing = WRITING.lock().await;
    let mut streak = load(&path).await;
    let same = streak.minecraft == minecraft && streak.signature == signature;
    // A crash in game says nothing of a step offered for a start: that one worked. Of one offered
    // for a crash in game, only the same crash does (TELEM-2224: steps taken in game never counted
    // as failed, whatever came back).
    let failed_again = streak.startup == startup && (startup || same);
    let offered = std::mem::take(&mut streak.offered);
    if same {
        streak.count = streak.count.saturating_add(1);
    } else {
        streak = Streak {
            minecraft: minecraft.to_owned(),
            signature,
            count: 1,
            covered: streak.covered,
            ..Streak::default()
        };
    }
    streak.startup = startup;
    streak.on_screen_secs = on_screen_secs;
    streak.shape = shape(diagnosis);
    save(&path, &streak).await;
    (failed_again && !offered.is_empty()).then_some(offered)
}

/// The instance's last crash streak.
pub async fn streak(instance_dir: &Path, minecraft: &str) -> StreakInfo {
    let streak = load(&streak_path(instance_dir)).await;
    let covered = streak.covered || COVERED.lock().contains(instance_dir);
    if streak.minecraft != minecraft {
        return StreakInfo {
            count: 1,
            startup: false,
            tried: CrashTried {
                covered,
                ..CrashTried::default()
            },
        };
    }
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
            covered,
        },
    }
}

/// The instance's streak took `step` now: the same crash again goes on to the next one. A view
/// of the same crash again (the troubleshooter's) still shows it. Returns whether the streak
/// keeps it.
pub async fn took(instance_dir: &Path, step: Took) -> bool {
    if step == Took::Covered {
        // Before anything can fail: this process never answers a second crash.
        COVERED.lock().insert(instance_dir.to_owned());
    }
    let _writing = WRITING.lock().await;
    let path = streak_path(instance_dir);
    let mut streak = load(&path).await;
    let count = streak.count;
    // No crash was written down: nothing to keep the step with.
    if count == 0 {
        return false;
    }
    let at = match step {
        Took::Files => &mut streak.files_at,
        Took::Driver => &mut streak.driver_at,
        Took::Search => &mut streak.search_at,
        Took::Repair => &mut streak.repair_at,
        Took::Covered => {
            streak.covered = true;
            return save(&path, &streak).await;
        }
    };
    if *at != 0 {
        return true;
    }
    *at = count;
    save(&path, &streak).await
}

/// The dialog's next step for the crash of the instance's last game ([`next_step`]). One the
/// launcher answers by itself is written down first; when that fails, it is the dialog's.
pub async fn step_once(instance_dir: &Path, facts: &StepFacts) -> CrashStep {
    let step = next_step(facts);
    if !matches!(step, CrashStep::Cover { .. }) || took(instance_dir, Took::Covered).await {
        return step;
    }
    next_step(&StepFacts {
        tried: CrashTried {
            covered: true,
            ..facts.tried
        },
        ..*facts
    })
}

/// The dialog offers `word` (its step, for usage data) for the instance's last crash: the next game
/// says how it went.
pub async fn offered(instance_dir: &Path, word: &str) {
    let path = streak_path(instance_dir);
    let _writing = WRITING.lock().await;
    let mut streak = load(&path).await;
    // A later look at the same crash (the troubleshooter's) changes nothing.
    if streak.count == 0 || !streak.offered.is_empty() {
        return;
    }
    word.clone_into(&mut streak.offered);
    save(&path, &streak).await;
}

/// A game of the instance ended without a crash. One that was on screen past its loading worked: its
/// streak is over, and what the dialog had offered comes back. One closed sooner says nothing of a
/// crash that comes later.
pub async fn game_worked(instance_dir: &Path, on_screen_secs: Option<u64>) -> Option<String> {
    if on_screen_secs.is_none_or(|secs| secs < LOADING_GRACE.as_secs()) {
        return None;
    }
    let _writing = WRITING.lock().await;
    COVERED.lock().remove(instance_dir);
    let path = streak_path(instance_dir);
    let offered = load(&path).await.offered;
    let _ = tokio::fs::remove_file(path).await;
    (!offered.is_empty()).then_some(offered)
}

/// The last crash's shape ([`shape`]) and how long its game had been on screen; empty and 0 before
/// one.
pub async fn last_crash(instance_dir: &Path) -> (String, u64) {
    let streak = load(&streak_path(instance_dir)).await;
    (streak.shape, streak.on_screen_secs)
}

#[cfg(test)]
mod tests {
    use super::super::next::{CoverBy, CrashLeft};
    use super::super::{CrashInput, CrashKind, analyze_crash};
    use super::*;
    use crate::instance::crash_options::CrashOptions;

    const MINECRAFT: &str = "1.21.1";

    /// A crash of the game's own while it opens; `other`: not the same one.
    fn crash(other: bool) -> CrashDiagnosis {
        analyze_crash(&CrashInput {
            output: "[12:00:05] [Render thread/INFO]: Setting user: Steve\n",
            exit_code: Some(if other {
                -1_073_740_791
            } else {
                -1_073_741_819
            }),
            ..CrashInput::default()
        })
    }

    /// A start's crash that playing again mostly answers, as the crash view reads the streak.
    fn facts(streak: StreakInfo) -> StepFacts {
        StepFacts {
            kind: CrashKind::Unknown,
            advice: None,
            graphics: false,
            shaders: false,
            mipmaps: false,
            java_report: false,
            opening: true,
            startup: streak.startup,
            repeated: streak.count,
            macos: false,
            modded: true,
            own_mods: true,
            search_on: false,
            rollback: false,
            repair: false,
            repair_sure: false,
            issues_ignored: false,
            turn_off: false,
            turn_off_needed: false,
            turn_off_weak: false,
            one_off: true,
            closed: false,
            reset_args: false,
            memory: false,
            custom_java: false,
            options: CrashOptions::default(),
            tried: streak.tried,
        }
    }

    const AGAIN: CrashStep = CrashStep::Cover { by: CoverBy::Again };

    /// Keeps the streak as it is while others can still read it: what a virus scanner or a backup
    /// does to a file on Windows, a folder without the right to write elsewhere.
    struct Held {
        #[cfg(windows)]
        _file: std::fs::File,
        #[cfg(unix)]
        folder: PathBuf,
    }

    fn hold(instance_dir: &Path) -> Held {
        let path = streak_path(instance_dir);
        #[cfg(windows)]
        {
            use std::os::windows::fs::OpenOptionsExt;
            const FILE_SHARE_READ: u32 = 1;
            Held {
                _file: std::fs::OpenOptions::new()
                    .read(true)
                    .share_mode(FILE_SHARE_READ)
                    .open(path)
                    .unwrap(),
            }
        }
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let folder = path.parent().unwrap().to_owned();
            std::fs::set_permissions(&folder, std::fs::Permissions::from_mode(0o555)).unwrap();
            Held { folder }
        }
    }

    #[cfg(unix)]
    impl Drop for Held {
        fn drop(&mut self) {
            use std::os::unix::fs::PermissionsExt;
            let _ = std::fs::set_permissions(&self.folder, std::fs::Permissions::from_mode(0o755));
        }
    }

    #[tokio::test]
    async fn a_start_is_answered_once_until_a_game_works() {
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path();
        crash_seen(dir, MINECRAFT, &crash(false), true, 0).await;
        let first = streak(dir, MINECRAFT).await;
        assert_eq!(step_once(dir, &facts(first)).await, AGAIN);
        // The same crash, then another one: the dialog's.
        for other in [false, true] {
            crash_seen(dir, MINECRAFT, &crash(other), true, 0).await;
            let info = streak(dir, MINECRAFT).await;
            assert!(info.tried.covered);
            assert_ne!(step_once(dir, &facts(info)).await, AGAIN);
        }
        game_worked(dir, Some(60)).await;
        crash_seen(dir, MINECRAFT, &crash(false), true, 0).await;
        let info = streak(dir, MINECRAFT).await;
        assert_eq!(step_once(dir, &facts(info)).await, AGAIN);
    }

    /// The launcher never says it answers a crash when it could not write that down, and never
    /// answers a second one of the same run of crashes when the file forgets the first.
    #[tokio::test]
    async fn a_streak_that_cannot_be_written_never_starts_the_game_over_and_over() {
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path();
        crash_seen(dir, MINECRAFT, &crash(false), true, 0).await;
        let held = hold(dir);
        let info = streak(dir, MINECRAFT).await;
        // The first crash of a start, one the launcher would answer.
        assert!(info.startup && !info.tried.covered);
        assert_eq!(next_step(&facts(info)), AGAIN);
        assert_eq!(
            step_once(dir, &facts(info)).await,
            CrashStep::PlayAgain { left: None }
        );
        for _ in 0..3 {
            crash_seen(dir, MINECRAFT, &crash(false), true, 0).await;
            let info = streak(dir, MINECRAFT).await;
            assert!(info.tried.covered);
            assert_ne!(step_once(dir, &facts(info)).await, AGAIN);
        }
        drop(held);
        assert!(!load(&streak_path(dir)).await.covered);
        assert!(streak(dir, MINECRAFT).await.tried.covered);
        game_worked(dir, Some(60)).await;
        assert!(!streak(dir, MINECRAFT).await.tried.covered);
    }

    /// No streak at all (its folder cannot be made): nothing says the crash was a start's.
    #[tokio::test]
    async fn without_a_streak_the_dialog_comes() {
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path();
        std::fs::write(dir.join(".launcher"), b"a file in the way").unwrap();
        crash_seen(dir, MINECRAFT, &crash(false), true, 0).await;
        let info = streak(dir, MINECRAFT).await;
        assert_ne!(step_once(dir, &facts(info)).await, AGAIN);
        assert!(!took(dir, Took::Files).await);
        assert_ne!(
            step_once(
                dir,
                &StepFacts {
                    startup: true,
                    ..facts(info)
                }
            )
            .await,
            AGAIN
        );
    }

    /// Another launcher on the same data folder has a memory of its own; the file tells it.
    #[tokio::test]
    async fn two_launchers_on_one_folder_answer_a_crash_once() {
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path();
        crash_seen(dir, MINECRAFT, &crash(false), true, 0).await;
        let info = streak(dir, MINECRAFT).await;
        assert_eq!(step_once(dir, &facts(info)).await, AGAIN);
        COVERED.lock().remove(dir);
        crash_seen(dir, MINECRAFT, &crash(false), true, 0).await;
        let info = streak(dir, MINECRAFT).await;
        assert!(info.tried.covered);
        assert_ne!(step_once(dir, &facts(info)).await, AGAIN);
        // The other one's game worked: the file is gone, this one still remembers its own.
        let _ = tokio::fs::remove_file(streak_path(dir)).await;
        COVERED.lock().insert(dir.to_owned());
        crash_seen(dir, MINECRAFT, &crash(false), true, 0).await;
        assert!(streak(dir, MINECRAFT).await.tried.covered);
        game_worked(dir, Some(60)).await;
    }

    /// What the dialog offered for a start failed when the next start crashed, not when the game
    /// opened and crashed later.
    #[tokio::test]
    async fn an_offer_fails_only_when_a_start_crashes_again() {
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path();
        let seen = |startup: bool| {
            let crash = crash(false);
            async move { crash_seen(dir, MINECRAFT, &crash, startup, 0).await }
        };
        assert_eq!(seen(true).await, None);
        offered(dir, "files").await;
        offered(dir, "later look").await;
        assert_eq!(seen(true).await.as_deref(), Some("files"));
        assert_eq!(seen(true).await, None, "said once");
        offered(dir, "repair").await;
        assert_eq!(seen(false).await, None, "the game opened");
        offered(dir, "packs").await;
        assert_eq!(
            seen(false).await.as_deref(),
            Some("packs"),
            "the same crash in game came back"
        );
        offered(dir, "view").await;
        let other = crash(true);
        assert_eq!(
            crash_seen(dir, MINECRAFT, &other, false, 0).await,
            None,
            "another crash in game says nothing of the step for the first"
        );
        offered(dir, "shader").await;
        assert_eq!(seen(true).await, None, "that offer was for a crash in game");
        offered(dir, "search").await;
        assert_eq!(game_worked(dir, Some(60)).await.as_deref(), Some("search"));
        assert_eq!(game_worked(dir, Some(60)).await, None);
    }

    /// A game closed on its loading screen, or whose window never came, did not work.
    #[tokio::test]
    async fn only_a_minute_on_screen_ends_the_streak() {
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path();
        crash_seen(dir, MINECRAFT, &crash(false), true, 0).await;
        let info = streak(dir, MINECRAFT).await;
        assert_eq!(step_once(dir, &facts(info)).await, AGAIN);
        offered(dir, "files").await;
        for soon in [None, Some(0), Some(59)] {
            assert_eq!(game_worked(dir, soon).await, None);
            assert!(streak(dir, MINECRAFT).await.tried.covered, "{soon:?}");
        }
        assert_eq!(game_worked(dir, Some(60)).await.as_deref(), Some("files"));
        assert!(!streak(dir, MINECRAFT).await.tried.covered);
    }

    #[tokio::test]
    async fn the_streak_keeps_what_the_dialog_took() {
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path();
        crash_seen(dir, MINECRAFT, &crash(false), true, 0).await;
        assert!(took(dir, Took::Files).await && took(dir, Took::Files).await);
        // This crash still shows it; the next one goes on.
        assert!(!streak(dir, MINECRAFT).await.tried.files);
        crash_seen(dir, MINECRAFT, &crash(false), false, 90).await;
        let info = streak(dir, MINECRAFT).await;
        assert_eq!(
            (info.count, info.startup, info.tried.files),
            (2, false, true)
        );
        assert_eq!(last_crash(dir).await, (shape(&crash(false)), 90));
        assert_eq!(streak(dir, "1.20.1").await.count, 1);
        assert_ne!(
            next_step(&facts(info)),
            CrashStep::PlayAgain {
                left: Some(CrashLeft::Driver)
            }
        );
    }
}
