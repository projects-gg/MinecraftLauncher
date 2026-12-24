//! What OYNA does first, done just before it (LAUNCH-2220).
//!
//! A launch asks Mojang for its version list and our server for the pack, looks at every game file
//! and reads the mods folder before Java starts: 0.5 to 2.9 s in the owner's logs, most of it the
//! mod jars a launcher that just started has not read yet. All of that can be done at the moments the
//! player is about to play: the page is ready, the window comes back, another instance is chosen,
//! the pointer (or the keyboard) reaches OYNA. No timer, no polling, nothing while a game runs.
//!
//! What it leaves for the launch:
//! - the two lists, with when their servers confirmed them: a launch within [`FRESH`] uses them as
//!   they are, one that comes while they are asked for waits for that answer ([`JOIN_WAIT`]);
//! - the mods folder in [`ModScanner::shared`] (the launch still lists the folder and reads a jar
//!   that changed);
//! - the game's folders, natives and mod jars in the system's file cache (the launch still checks
//!   every file).
//!
//! Nothing here changes the instance, and no failure is told: the launch finds it itself.

use std::sync::Mutex;
use std::time::{Duration, Instant};

use jiff::Timestamp;
use pl_mc::install::{InstallOptions, install_version};
use pl_mc::mods::scan::ModScanner;
use pl_net::background::{Conditions, Hold};
use pl_net::{CancellationToken, VerifyMode};
use tauri::{AppHandle, Emitter, Manager};

use crate::commands::instances::read_marker;
use crate::commands::official;
use crate::state::AppState;

/// A launch takes the lists as they are when their servers confirmed them within this.
const FRESH: Duration = Duration::from_secs(90);
/// The lists are asked for again at a moment that comes later than this after the last answer.
const ASK_AGAIN: Duration = Duration::from_secs(60);
/// How long a launch waits for an answer already on its way. The two lists take 45 to 520 ms in the
/// owner's logs; past this the launch asks for itself.
const JOIN_WAIT: Duration = Duration::from_millis(500);
/// The game's files of one instance are looked at again after this.
const LOOK_AGAIN: Duration = Duration::from_secs(10 * 60);
/// The page is ready: its own requests and pictures go first.
const PAGE_SETTLES: Duration = Duration::from_millis(1500);

/// Why the launcher looks ahead now.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Moment {
    /// The page told which instance the command bar shows, for the first time.
    Ready,
    /// The window came back on screen.
    Back,
    /// Another instance was chosen, or its version changed.
    Chosen,
    /// The pointer or the keyboard's focus reached OYNA.
    Reached,
}

/// Which parts a look has.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Parts {
    /// Ask Mojang and our server for their lists.
    lists: bool,
    /// Read the mods folder and look at the game's files.
    files: bool,
}

/// Managed state.
#[derive(Default)]
pub struct Ahead {
    /// Held while the lists are asked for.
    asking: tokio::sync::Mutex<()>,
    /// When Mojang's list was last confirmed (the moment it was asked for). Our server's answer
    /// carries its own time (`ContentSnapshot::fetched_at`).
    versions_at: Mutex<Option<Instant>>,
    /// The look on its way: its instance and its stop.
    looking: Mutex<Option<(String, CancellationToken)>>,
    /// The instance whose files were looked at last, with its version.
    looked: Mutex<Option<(String, Instant)>>,
}

/// The applied content's `features.openFirst`.
static OPEN_FIRST: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// From every applied content snapshot.
pub(crate) fn apply_flag(on: bool) {
    OPEN_FIRST.store(on, std::sync::atomic::Ordering::Relaxed);
}

/// Whether a game goes first while it opens (`pl_mc::launch::opening`); in debug builds with
/// `PROJECTS_OPEN_FIRST=1` whatever the config says.
pub(crate) fn goes_first() -> bool {
    OPEN_FIRST.load(std::sync::atomic::Ordering::Relaxed)
        || (cfg!(debug_assertions)
            && std::env::var("PROJECTS_OPEN_FIRST").is_ok_and(|value| value == "1"))
}

/// Debug builds (and measurement builds) look ahead only with this set to `1`: a measurement tells
/// what a launch costs without it.
const E2E_ENV: &str = "PROJECTS_E2E_AHEAD";

fn build_allows() -> bool {
    !cfg!(debug_assertions) || std::env::var_os(E2E_ENV).is_some_and(|value| value == "1")
}

/// What may run at `moment`. OYNA under the pointer is the launch itself, a moment early: only a
/// game or a launch on its way stops it. Any other moment follows background preparation's rules,
/// except that a metered or missing connection still leaves the files.
fn parts(moment: Moment, now: Conditions) -> Option<Parts> {
    if now.game {
        return None;
    }
    if moment == Moment::Reached {
        return Some(Parts {
            lists: true,
            files: !now.busy,
        });
    }
    match now.hold() {
        None => Some(Parts {
            lists: true,
            files: true,
        }),
        Some(Hold::Metered | Hold::Offline) => Some(Parts {
            lists: false,
            files: true,
        }),
        Some(_) => None,
    }
}

/// Something a launch may use was confirmed at `then`: `within` ago at most, and not in the future
/// (the clock was set back).
fn confirmed_within(then: Timestamp, now: Timestamp, within: Duration) -> bool {
    let age = now.duration_since(then);
    !age.is_negative() && age.unsigned_abs() <= within
}

/// The page's own word that the pointer or the keyboard reached OYNA for `instance_id`.
#[tauri::command]
#[specta::specta]
pub fn launch_ahead(app: AppHandle, instance_id: String) {
    look(&app, instance_id, Moment::Reached);
}

/// One of the launcher's own moments, for the instance the command bar shows.
pub fn moment(app: &AppHandle, moment: Moment) {
    if let Some(instance_id) = crate::prepare::chosen(app) {
        look(app, instance_id, moment);
    }
}

/// A launch starts: a look at the files on its way stops (the launch looks itself). The mods folder
/// is read to the end, and the launch takes it from there.
pub fn launch_starts(app: &AppHandle) {
    if let Some(ahead) = app.try_state::<Ahead>()
        && let Ok(mut looking) = ahead.looking.lock()
        && let Some((_, stop)) = looking.take()
    {
        stop.cancel();
    }
}

fn look(app: &AppHandle, instance_id: String, moment: Moment) {
    let (Some(ahead), Some(state)) = (app.try_state::<Ahead>(), app.try_state::<AppState>()) else {
        return;
    };
    if !build_allows() || parts(moment, crate::prepare::conditions(app, &state)).is_none() {
        return;
    }
    let stop = CancellationToken::new();
    {
        let Ok(mut looking) = ahead.looking.lock() else {
            return;
        };
        match looking.as_ref() {
            Some((id, _)) if *id == instance_id => return,
            Some((_, other)) => other.cancel(),
            None => {}
        }
        *looking = Some((instance_id.clone(), stop.clone()));
    }
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        if moment == Moment::Ready {
            tokio::select! {
                () = stop.cancelled() => {}
                () = tokio::time::sleep(PAGE_SETTLES) => {}
            }
        }
        if !stop.is_cancelled() {
            run(&app, &instance_id, moment, &stop).await;
        }
        // Only its own entry: another look may have taken its place.
        if let Ok(mut looking) = app.state::<Ahead>().looking.lock()
            && !stop.is_cancelled()
        {
            looking.take();
        }
    });
}

async fn run(app: &AppHandle, instance_id: &str, moment: Moment, stop: &CancellationToken) {
    let state = app.state::<AppState>();
    // Asked again: the wait above, or another program, may have changed the answer.
    let Some(parts) = parts(moment, crate::prepare::conditions(app, &state)) else {
        return;
    };
    // At the login the launcher waits in the tray: its page is ready, the player is not.
    if moment == Moment::Ready && !crate::prepare::window_on_screen(app) {
        return;
    }
    let Ok(instance) = state.instances.get(instance_id).await else {
        return;
    };
    let started = Instant::now();
    let lists = async {
        if !parts.lists {
            return false;
        }
        confirm_lists(app, &state, instance.managed_pack.is_some()).await
    };
    let files = async {
        if !parts.files {
            return false;
        }
        look_at_files(app, &state, &instance, stop).await
    };
    let (lists, files) = tokio::join!(lists, files);
    if lists || files {
        tracing::info!(
            ?moment,
            lists,
            files,
            stopped = stop.is_cancelled(),
            elapsed_ms = started.elapsed().as_millis() as u64,
            "looked ahead of OYNA"
        );
    }
}

/// Asks for the lists that were not confirmed a moment ago; true when it asked.
async fn confirm_lists(app: &AppHandle, state: &AppState, pack: bool) -> bool {
    let ahead = app.state::<Ahead>();
    let _asking = ahead.asking.lock().await;
    let versions = !ahead.versions_confirmed(ASK_AGAIN);
    let content = pack && !content_confirmed(state, ASK_AGAIN).await;
    if !versions && !content {
        return false;
    }
    let asked = Instant::now();
    tokio::join!(
        async {
            if versions
                && pl_mc::version::manifest::fetch_manifest(&state.mc)
                    .await
                    .is_ok()
                && let Ok(mut at) = ahead.versions_at.lock()
            {
                *at = Some(asked);
            }
        },
        async {
            // A newer pack: the page shows it and background preparation fetches it, as after a
            // launch that brought one.
            if content && let Some((_, true)) = official::latest(state, false).await {
                let _ = app.emit("content-changed", ());
            }
        },
    );
    true
}

impl Ahead {
    fn versions_confirmed(&self, within: Duration) -> bool {
        self.versions_at
            .lock()
            .is_ok_and(|at| at.is_some_and(|at| at.elapsed() <= within))
    }
}

async fn content_confirmed(state: &AppState, within: Duration) -> bool {
    state
        .content
        .load_cached()
        .await
        .is_ok_and(|snapshot| confirmed_within(snapshot.fetched_at, Timestamp::now(), within))
}

/// The lists a launch may take from their saved copies, because their servers confirmed them a
/// moment ago: Mojang's versions, our server's content. Waits briefly for an answer on its way.
pub async fn confirmed(app: &AppHandle, state: &AppState) -> (bool, bool) {
    let Some(ahead) = app.try_state::<Ahead>().filter(|_| build_allows()) else {
        return (false, false);
    };
    let _ = tokio::time::timeout(JOIN_WAIT, ahead.asking.lock()).await;
    (
        ahead.versions_confirmed(FRESH),
        content_confirmed(state, FRESH).await,
    )
}

/// The mods folder and, once in a while, the game's files; true when it looked at the files.
async fn look_at_files(
    app: &AppHandle,
    state: &AppState,
    instance: &pl_mc::instance::Instance,
    stop: &CancellationToken,
) -> bool {
    let (Ok(instance_dir), Ok(game_dir)) = (
        state.instances.instance_dir(&instance.id),
        state.instances.game_dir(&instance.id),
    ) else {
        return false;
    };
    // Not installed yet, or changed since: the files are background preparation's.
    let Some(marker) = read_marker(&instance_dir).filter(|marker| marker.matches(instance)) else {
        return false;
    };
    let mods = game_dir.join("mods");
    let scan = tokio::task::spawn_blocking(move || {
        ModScanner::shared().scan_dir(&mods);
    });
    let ahead = app.state::<Ahead>();
    let key = format!("{}/{}", instance.id, marker.version_id);
    let due = ahead.looked.lock().is_ok_and(|looked| {
        looked
            .as_ref()
            .is_none_or(|(last, at)| *last != key || at.elapsed() >= LOOK_AGAIN)
    });
    if due {
        // As an offline launch would: nothing is downloaded, what is missing is the launch's.
        let look = async {
            let resolved =
                pl_mc::version::resolve::resolve_version(&state.mc, &marker.version_id, None)
                    .await?;
            install_version(
                &state.mc,
                &resolved,
                InstallOptions {
                    java: instance.java.clone(),
                    offline: true,
                    verify: VerifyMode::Exists,
                    cancel: stop.clone(),
                    ..InstallOptions::default()
                },
            )
            .await
        };
        match look.await {
            Ok(_) => {
                if let Ok(mut looked) = ahead.looked.lock() {
                    *looked = Some((key, Instant::now()));
                }
            }
            Err(error) => tracing::debug!(%error, "the files were not all looked at ahead of OYNA"),
        }
    }
    let _ = scan.await;
    due
}

#[cfg(test)]
mod tests {
    use pl_net::background::NetworkHint;

    use super::*;

    fn idle() -> Conditions {
        Conditions {
            enabled: true,
            network: Some(NetworkHint::unmetered_internet()),
            ..Conditions::default()
        }
    }

    const ALL: Option<Parts> = Some(Parts {
        lists: true,
        files: true,
    });

    #[test]
    fn a_game_or_a_launch_stops_every_moment() {
        for moment in [Moment::Ready, Moment::Back, Moment::Chosen, Moment::Reached] {
            assert_eq!(parts(moment, idle()), ALL);
            let playing = Conditions {
                game: true,
                ..idle()
            };
            assert_eq!(parts(moment, playing), None);
        }
    }

    #[test]
    fn a_metered_line_leaves_the_files_and_the_battery_everything() {
        let metered = Conditions {
            network: None,
            ..idle()
        };
        assert_eq!(
            parts(Moment::Back, metered),
            Some(Parts {
                lists: false,
                files: true
            })
        );
        let saver = Conditions {
            power_saver: Some(true),
            ..idle()
        };
        assert_eq!(parts(Moment::Back, saver), None);
        // The launch would ask and look all the same a moment later.
        assert_eq!(parts(Moment::Reached, metered), ALL);
        assert_eq!(parts(Moment::Reached, saver), ALL);
    }

    #[test]
    fn a_confirmation_counts_for_a_while_and_never_from_the_future() {
        let now = Timestamp::from_second(1_800_000_000).unwrap();
        let at = |second: i64| Timestamp::from_second(1_800_000_000 + second).unwrap();
        assert!(confirmed_within(at(0), now, FRESH));
        assert!(confirmed_within(at(-90), now, FRESH));
        assert!(!confirmed_within(at(-91), now, FRESH));
        assert!(!confirmed_within(at(1), now, FRESH));
    }
}
