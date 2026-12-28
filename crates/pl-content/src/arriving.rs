//! The files a sync is about to move among the installed ones, written down before the first move.
//!
//! [`crate::apply_sync`] moves, deletes and then saves the pack state. A launcher that is closed in
//! between leaves new files the state does not know, and the next sync would take them for the
//! player's: a mod left on its version for good once the pack moved on. The next plan reads this
//! list instead: a file of it that is in place, with the content that was to come, gets its record.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use pl_net::HashAlgo;

use crate::error::{Error, Result};
use crate::fsutil::{read_optional, write_durable};
use crate::items::{LauncherItems, ManualChange};
use crate::model::PackManifest;
use crate::path::{LAUNCHER_DIR, join_relative};
use crate::sync::{InstalledFile, PackState, SyncPlan};

pub(crate) const ARRIVING_FILE: &str = "arriving.json";

/// Pack id → path → the record its sync would have saved.
type Lists = BTreeMap<String, BTreeMap<String, InstalledFile>>;

fn list_file(game_dir: &Path) -> PathBuf {
    game_dir.join(LAUNCHER_DIR).join(ARRIVING_FILE)
}

/// An unreadable list counts as none: the files are then what they were without it.
async fn read(game_dir: &Path) -> Lists {
    match read_optional(&list_file(game_dir)).await {
        Ok(Some(bytes)) => serde_json::from_slice(&bytes).unwrap_or_default(),
        _ => Lists::new(),
    }
}

async fn write(game_dir: &Path, lists: &Lists) -> Result<()> {
    let path = list_file(game_dir);
    if lists.is_empty() {
        return match tokio::fs::remove_file(&path).await {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(Error::io(path, e)),
            _ => Ok(()),
        };
    }
    let bytes = serde_json::to_vec(lists).map_err(|e| Error::json(ARRIVING_FILE, e))?;
    write_durable(&path, &bytes).await
}

/// Before the moves of `plan`. What an earlier sync that broke off listed stays until a state is
/// saved. A version the player picked is not listed: without their choice, which the same state
/// would have saved, its file is theirs.
pub(crate) async fn note(plan: &SyncPlan) -> Result<()> {
    let mut lists = read(&plan.game_dir).await;
    let list = lists.entry(plan.pack_id.clone()).or_default();
    for download in &plan.downloads {
        let picked = |id: &String| plan.next_state.overrides.contains_key(id);
        if download.item.as_ref().is_some_and(picked) {
            continue;
        }
        if let Some(record) = plan.next_state.files.get(&download.path) {
            list.insert(download.path.clone(), record.clone());
        }
    }
    write(&plan.game_dir, &lists).await
}

/// The state of `pack_id` is saved: nothing of it is on its way any more.
pub(crate) async fn clear(game_dir: &Path, pack_id: &str) {
    let mut lists = read(game_dir).await;
    if lists.remove(pack_id).is_none() && !lists.is_empty() {
        return;
    }
    if let Err(error) = write(game_dir, &lists).await {
        tracing::warn!(%error, "the list of arriving files stays");
    }
}

/// `previous` with the records of the files a sync of this pack had put in place when it broke
/// off; `None` when there are none.
pub(crate) async fn recorded(
    manifest: &PackManifest,
    game_dir: &Path,
    previous: Option<&PackState>,
) -> Option<PackState> {
    let list = read(game_dir).await.remove(&manifest.projects.pack_id)?;
    let mut state = previous.cloned().unwrap_or_default();
    // Without choices yet, the installed files and the pack's defaults make them.
    let fresh = state.items.is_empty() && state.seen_items.is_empty();
    let mut found = false;
    for (path, record) in list {
        let known = state.files.get(&path);
        if known.is_some_and(|known| known.sha1.eq_ignore_ascii_case(&record.sha1)) {
            continue;
        }
        let Ok(target) = join_relative(game_dir, &path) else {
            continue;
        };
        let here = pl_net::hash_file(&target, HashAlgo::Sha1).await;
        if !here.is_ok_and(|sha1| sha1.eq_ignore_ascii_case(&record.sha1)) {
            continue;
        }
        found = true;
        tracing::info!(path, "a file of a broken-off update gets its record");
        if let Some(id) = record.item.clone()
            && !fresh
        {
            // It came because the item was on.
            let choice = manifest.projects.item(&id).is_some_and(|i| !i.library);
            if choice && !LauncherItems::owns(&id) {
                state.items.insert(id.clone(), true);
            }
            if state.manual.get(&id) == Some(&ManualChange::Removed) {
                state.manual.remove(&id);
            }
        }
        put_record(&mut state, game_dir, path, record).await;
    }
    found.then_some(state)
}

/// Records `path` as the pack's. The older file of its item went with the same update when it is
/// no longer there: its record goes too, or it would read as the player's removal.
pub(crate) async fn put_record(
    state: &mut PackState,
    game_dir: &Path,
    path: String,
    record: InstalledFile,
) {
    if let Some(id) = record.item.as_deref() {
        let mut gone = Vec::new();
        for (old, known) in &state.files {
            if known.item.as_deref() == Some(id) && !on_disk(game_dir, old).await {
                gone.push(old.clone());
            }
        }
        for old in gone {
            state.files.remove(&old);
        }
    }
    state.files.insert(path, record);
}

/// The file is at its path, or beside it as the copy the player switched off.
async fn on_disk(game_dir: &Path, path: &str) -> bool {
    for path in [path.to_owned(), format!("{path}.disabled")] {
        if tokio::fs::metadata(game_dir.join(path)).await.is_ok() {
            return true;
        }
    }
    false
}
