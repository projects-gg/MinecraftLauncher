//! Crew capes in the games our overlay mod is not in (`mods/cape-agent`, CREW-CAPE): vanilla, Forge,
//! NeoForge, Quilt and Fabric, from Minecraft 1.7.6 on. Java starts them with a small agent
//! (`-javaagent`) that hands the game the capes of the folder kept here, `<data>/cache/capes/`:
//!
//! - `agent-<its SHA-1>.jar`: a copy of the one this build ships, as a running game keeps it open and
//!   an update could not replace it in the program's folder.
//! - `list`: `<digest of a player's name> <cape>` for every player who wears one; `<cape>.png`.
//!
//! The list goes on counting while the launcher is closed. While a game runs ([`Keeper`]) it is read
//! again whenever it is old, and the agent notices a new one. Games with the overlay ask for capes
//! themselves, but for each player once: their [`Keeper`] keeps no folder, and the mod is told.

use std::path::{Path, PathBuf};
use std::sync::LazyLock;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use pl_mc::install::InstalledVersion;
use pl_mc::paths::write_atomic_blocking;
use pl_overlay::Overlay;
use tokio::sync::watch;

use super::{BOOK, Book, refresh};
use crate::state::AppState;

/// The applied content's `features.capeAgent`.
static ON: AtomicBool = AtomicBool::new(false);
/// The player's switch or their crew's cape changed: the list is written again.
static CHANGED: LazyLock<watch::Sender<()>> = LazyLock::new(|| watch::channel(()).0);

const LIST: &str = "list";
/// The list is never read again sooner than this, whatever the service says.
const LEAST: Duration = Duration::from_secs(30);

pub(crate) fn apply_flag(on: bool) {
    ON.store(on, Ordering::Relaxed);
}

/// Tells the running games' folder about a change (`super::changed`, the player's switch).
pub(crate) fn touch() {
    CHANGED.send_replace(());
}

fn on() -> bool {
    #[cfg(debug_assertions)]
    if std::env::var("PROJECTS_CAPE_AGENT").is_ok_and(|value| value == "1") {
        return true;
    }
    ON.load(Ordering::Relaxed)
}

/// Keeps the list new while one game runs (dropped: no longer), for the agent it started with or
/// for the overlay.
pub struct Keeper {
    jar: Option<PathBuf>,
    task: tauri::async_runtime::JoinHandle<()>,
}

impl Keeper {
    fn new(state: &AppState, jar: Option<PathBuf>) -> Self {
        let dir = jar.as_deref().and_then(Path::parent).map(Path::to_owned);
        let task = keep(dir, state.overlay.clone(), state.social.clone());
        Self {
            jar,
            task: tauri::async_runtime::spawn(task),
        }
    }

    /// For a game whose overlay draws the capes.
    pub fn for_overlay(state: &AppState) -> Self {
        Self::new(state, None)
    }

    pub fn jvm_arg(&self) -> Option<String> {
        let jar = self.jar.as_ref()?;
        Some(format!("-javaagent:{}", jar.display()))
    }
}

impl Drop for Keeper {
    fn drop(&mut self) {
        self.task.abort();
    }
}

/// The agent for a game that starts now, when it can show capes: the switch is on here and in
/// Studio, and the game has the library the agent works on. Java does not start at all with an agent
/// it cannot open, so without a sound copy at a path it can read there is none.
pub async fn for_launch(state: &AppState, installed: &InstalledVersion) -> Option<Keeper> {
    if !on() || !state.overlay.config().capes || !has_authlib(&installed.classpath) {
        return None;
    }
    let (agent, sha1) = crate::overlay::cape_agent()?;
    let dir = state.mc.dirs.cache().join("capes");
    if pl_mc::launch::ansi::foreign_path(&dir) {
        return None;
    }
    let jar = match tokio::task::spawn_blocking(move || place(&dir, &agent, sha1)).await {
        Ok(Ok(jar)) => jar,
        Ok(Err(error)) => {
            tracing::warn!(%error, "the crew capes' agent is not in place; the game starts without");
            return None;
        }
        Err(_) => return None,
    };
    Some(Keeper::new(state, Some(jar)))
}

fn has_authlib(classpath: &[PathBuf]) -> bool {
    classpath.iter().any(|jar| {
        jar.file_name()
            .and_then(|name| name.to_str())
            .is_some_and(|name| name.starts_with("authlib-"))
    })
}

/// Puts the agent's copy into `dir` and takes older ones away (one a game still has open stays).
fn place(dir: &Path, agent: &[u8], sha1: &str) -> Result<PathBuf, pl_mc::Error> {
    let name = format!("agent-{sha1}.jar");
    let jar = dir.join(&name);
    if std::fs::read(&jar).ok().as_deref() != Some(agent) {
        write_atomic_blocking(&jar, agent)?;
    }
    for entry in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        let other = entry.file_name();
        let other = other.to_string_lossy();
        if other.starts_with("agent-") && other != name.as_str() {
            let _ = std::fs::remove_file(entry.path());
        }
    }
    Ok(jar)
}

async fn keep(dir: Option<PathBuf>, overlay: Overlay, social: pl_social::SocialService) {
    let mut changed = CHANGED.subscribe();
    loop {
        let shown = overlay.config().capes;
        let wait = {
            let mut book = BOOK.lock().await;
            // The overlay asks first: a game without players around needs no list.
            let asked = dir.is_some() || book.due.is_some();
            if shown && asked && book.old(Instant::now()) {
                refresh(&mut book, &overlay, &social).await;
            }
            book.due
                .map_or(LEAST, |due| due.saturating_duration_since(Instant::now()))
                .max(LEAST)
        };
        if let Some(dir) = dir.clone() {
            let written = tokio::task::spawn_blocking(move || {
                if shown {
                    write(&dir, &mut BOOK.blocking_lock())
                } else {
                    write_atomic_blocking(&dir.join(LIST), b"")
                }
            })
            .await;
            if let Ok(Err(error)) = written {
                tracing::warn!(%error, "the crew capes could not be written for the game");
            }
        }
        tokio::select! {
            () = tokio::time::sleep(wait) => {}
            _ = changed.changed() => {}
        }
    }
}

/// Writes the list and its pictures. A list that was never read leaves the last start's.
fn write(dir: &Path, book: &mut Book) -> Result<(), pl_mc::Error> {
    if book.etag.is_none() && book.who.is_empty() {
        return Ok(());
    }
    let mut lines = Vec::with_capacity(book.who.len());
    let mut pictures = Vec::new();
    let who: Vec<(String, usize)> = book
        .who
        .iter()
        .filter(|(digest, _)| digest.len() == 16)
        .map(|(digest, crew)| (digest.clone(), *crew))
        .collect();
    for (digest, crew) in who {
        if let Some(cape) = book.crew(crew) {
            lines.push(format!("{digest} {}\n", cape.sha));
            pictures.push(cape);
        }
    }
    lines.sort_unstable();
    pictures.sort_unstable_by(|a, b| a.sha.cmp(&b.sha));
    pictures.dedup_by(|a, b| a.sha == b.sha);
    // The pictures first: the game asks for one as soon as the list names it.
    for cape in &pictures {
        let file = dir.join(format!("{}.png", cape.sha));
        if !file.is_file() {
            write_atomic_blocking(&file, &cape.png)?;
        }
    }
    let list = lines.concat();
    let file = dir.join(LIST);
    if std::fs::read(&file).ok().as_deref() != Some(list.as_bytes()) {
        write_atomic_blocking(&file, list.as_bytes())?;
    }
    for entry in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        let name = entry.file_name();
        let Some(cape) = name.to_str().and_then(|name| name.strip_suffix(".png")) else {
            continue;
        };
        if pictures
            .binary_search_by(|picture| picture.sha.as_str().cmp(cape))
            .is_err()
        {
            let _ = std::fs::remove_file(entry.path());
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::super::tests::feed;
    use super::*;

    #[test]
    fn the_games_folder_has_the_list_and_its_capes() {
        let dir = tempfile::tempdir().unwrap();
        let mut book = Book::default();
        // Nothing read yet: the last start's list stays.
        std::fs::write(dir.path().join(LIST), "old").unwrap();
        write(dir.path(), &mut book).unwrap();
        assert_eq!(std::fs::read(dir.path().join(LIST)).unwrap(), b"old");

        book.take(feed("Tilki_42"), Some("1".into()));
        write(dir.path(), &mut book).unwrap();
        let list = std::fs::read_to_string(dir.path().join(LIST)).unwrap();
        let fox = book.cape("Tilki_42").unwrap();
        assert_eq!(list.lines().count(), 2);
        assert!(list.contains(&format!("{} {}\n", pl_cape::name_key("Tilki_42"), fox.sha)));
        let picture = dir.path().join(format!("{}.png", fox.sha));
        assert_eq!(std::fs::read(&picture).unwrap(), &fox.png[..]);

        // Everybody took theirs off.
        book.take(pl_social::CapeFeed::default(), Some("2".into()));
        write(dir.path(), &mut book).unwrap();
        assert_eq!(std::fs::read(dir.path().join(LIST)).unwrap(), b"");
        assert!(!picture.exists());
    }

    #[test]
    fn a_new_agent_takes_the_old_ones_place() {
        let dir = tempfile::tempdir().unwrap();
        let old = place(dir.path(), b"old", "aa").unwrap();
        std::fs::write(&old, b"cut short").unwrap();
        assert_eq!(place(dir.path(), b"old", "aa").unwrap(), old);
        assert_eq!(std::fs::read(&old).unwrap(), b"old");
        let new = place(dir.path(), b"new", "bb").unwrap();
        assert!(new.is_file() && !old.exists());
    }

    #[test]
    fn a_game_without_mojangs_library_gets_none() {
        let lib = |name: &str| PathBuf::from("libraries").join(name);
        assert!(has_authlib(&[lib("gson.jar"), lib("authlib-7.0.63.jar")]));
        assert!(!has_authlib(&[lib("gson.jar"), lib("client.jar")]));
    }
}
