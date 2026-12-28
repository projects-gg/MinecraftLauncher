//! Jars of the pack that an update of an older launcher left behind when it broke off.
//!
//! Launchers up to 2.2.19 put each file of an update in place as it came: an update that ended half
//! way left new jars without a record, and the next sync took them for the player's. The item then
//! stayed on that version for good. [`crate::overrides::own_stand_ins`] knows such a jar while the
//! pack still names it; once the pack has moved on, only its content tells. `left_jars.txt` lists
//! the mod jars of every pack version published up to 28 December 2026, a row each:
//! `<sha1> <until> <item id> <path>`. `until` (Unix seconds) is when the pack moved on to another
//! file, `-` while it had not: a jar written later was not left by an update but put there by the
//! player. Launchers from 2.2.20 on stage an update first and leave nothing behind, so the list is
//! closed.

use std::collections::{BTreeMap, HashSet};
use std::path::Path;
use std::time::{Duration, UNIX_EPOCH};

use pl_net::HashAlgo;

use crate::items::{LauncherItems, ManualChange, PackSelection, resolve_with};
use crate::model::PackManifest;
use crate::overrides::DiskJar;
use crate::sync::{InstalledFile, PackState};

const JARS: &str = include_str!("left_jars.txt");
/// Rows for the sync's tests: their Sodium and Fabric API, both gone from the pack since 2001.
#[cfg(test)]
const TEST_JARS: &str =
    "6f07dc1d0a287f925d7672e6884d85ceb3f339ed 1000000000 sodium mods/sodium-0.5.9.jar
19d3cef9dd655b3cf778fe36d87069e8b8d1b0b4 1000000000 fabric-api mods/fabric api-0.1.jar";
#[cfg(not(test))]
const TEST_JARS: &str = "";

struct Row {
    sha1: &'static str,
    /// Unix seconds.
    until: Option<u64>,
    item: &'static str,
    /// May hold spaces.
    path: &'static str,
}

fn rows() -> impl Iterator<Item = Row> {
    JARS.lines().chain(TEST_JARS.lines()).filter_map(|line| {
        let mut parts = line.splitn(4, ' ');
        Some(Row {
            sha1: parts.next()?,
            until: parts.next()?.parse().ok(),
            item: parts.next()?,
            path: parts.next()?,
        })
    })
}

/// What [`claim`] found.
pub(crate) struct Claim {
    /// The state with a record for every jar left behind; `None` when there is none.
    pub state: Option<PackState>,
    /// Every jar that could be one was read.
    pub complete: bool,
}

/// Gives every jar left behind its record in `previous`, so the sync treats it as the pack's: it is
/// updated or removed like any other. Asked once per set ([`PackState::left_jars_checked`]).
/// An item the player switched off or picked a version for is left alone, and so is a library no
/// item needs (it may be there for a mod of the player's).
pub(crate) async fn claim(
    manifest: &PackManifest,
    game_dir: &Path,
    previous: &PackState,
    selection: Option<&PackSelection>,
    launcher: &LauncherItems,
    disk: &[DiskJar],
) -> Claim {
    let mut found: Vec<(String, String, &'static str)> = Vec::new();
    let mut complete = true;
    if previous.left_jars_checked || previous.files.is_empty() {
        return Claim {
            state: None,
            complete,
        };
    }
    let recorded: HashSet<String> = previous
        .files
        .keys()
        .map(|path| path.to_ascii_lowercase())
        .collect();
    for jar in disk
        .iter()
        .filter(|jar| jar.enabled && !recorded.contains(&jar.path.to_ascii_lowercase()))
    {
        let known: Vec<Row> = rows()
            .filter(|row| {
                row.path.eq_ignore_ascii_case(&jar.path)
                    && manifest.projects.item(row.item).is_some()
                    && !LauncherItems::owns(row.item)
                    && !previous.overrides.contains_key(row.item)
            })
            .collect();
        if known.is_empty() {
            continue;
        }
        let file = game_dir.join(&jar.path);
        let (Some(written), Ok(sha1)) = (
            written_at(&file).await,
            pl_net::hash_file(&file, HashAlgo::Sha1).await,
        ) else {
            complete = false;
            continue;
        };
        if let Some(row) = known.iter().find(|row| {
            row.sha1.eq_ignore_ascii_case(&sha1) && row.until.is_none_or(|until| written <= until)
        }) {
            found.push((jar.path.clone(), sha1, row.item));
        }
    }
    if found.is_empty() {
        return Claim {
            state: None,
            complete,
        };
    }

    let mut state = previous.clone();
    // A launcher before 2.2.21 took the older jar the update had deleted for the player's removal.
    for (_, _, id) in &found {
        if state.manual.get(*id) == Some(&ManualChange::Removed) {
            state.manual.remove(*id);
            state.items.insert((*id).to_owned(), true);
        }
    }
    let resolution = resolve_with(
        manifest,
        Some(&state),
        selection,
        &BTreeMap::new(),
        launcher,
    );
    let mut claimed = false;
    for (path, sha1, id) in found {
        let library = manifest.projects.item(id).is_some_and(|item| item.library);
        let wanted = if library {
            resolution.is_enabled(id)
        } else {
            state.items.get(id) == Some(&true)
        };
        if !wanted {
            continue;
        }
        claimed = true;
        tracing::info!(path, "a jar a broken-off update left is the pack's again");
        // The item's older jar went with that update: the player removed nothing.
        let mut gone = Vec::new();
        for (old, record) in &state.files {
            if record.item.as_deref() == Some(id) && !on_disk(game_dir, old).await {
                gone.push(old.clone());
            }
        }
        for old in gone {
            state.files.remove(&old);
        }
        let policy = manifest.projects.config_policy.policy_for(&path);
        state
            .files
            .insert(path, InstalledFile::new(sha1, policy, Some(id.to_owned())));
    }
    Claim {
        state: claimed.then_some(state),
        complete,
    }
}

/// When the file's content was written, in Unix seconds.
async fn written_at(path: &Path) -> Option<u64> {
    let modified = tokio::fs::metadata(path).await.ok()?.modified().ok()?;
    let since = modified.duration_since(UNIX_EPOCH);
    Some(since.unwrap_or(Duration::ZERO).as_secs())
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_list_is_well_formed() {
        let lines = JARS.lines().chain(TEST_JARS.lines()).count();
        assert!(lines > 100);
        assert_eq!(rows().count(), lines);
        for row in rows() {
            assert!(row.sha1.len() == 40 && row.sha1.bytes().all(|b| b.is_ascii_hexdigit()));
            assert!(row.path.starts_with("mods/") && row.path.ends_with(".jar"));
        }
        assert!(rows().any(|row| row.until.is_none()));
        assert!(rows().any(|row| row.path.starts_with("mods/Resourcify (")));
    }
}
