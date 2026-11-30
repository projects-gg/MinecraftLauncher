//! CRASH-HEAL: the folder a start of "Sorunlu Modu Bul" plays in (`pl_mc::mods::search`). The
//! game gets the instance's game folder as it is, with two differences: its own `mods/` holds the
//! player's enabled jars without the ones the start leaves out (hard links: nothing is copied),
//! and it has no `saves/`, so no world can be opened with mods missing (Fabric and Quilt drop a
//! missing mod's blocks and items from a world without asking). `config/` and the game's files
//! (`options.txt`, `servers.dat`) are copies, so what the start writes there stays in it; every
//! other folder (resource and shader packs, a pack's scripts) is a link to the real one, so the
//! start sees what the crashing game saw. Its own `crash-reports/` and `logs/` tell the launcher
//! what happened. The folder is deleted after the start; deleting never follows a link.

use std::collections::HashSet;
use std::io;
use std::path::Path;

/// What a start never gets: the worlds, the mods (made separately), and what only the player's
/// own games write (their logs, reports, pictures, backups, the launcher's own notes).
const LEFT_OUT: [&str; 7] = [
    "saves",
    "mods",
    "logs",
    "crash-reports",
    "screenshots",
    "backups",
    ".launcher",
];
/// Copied rather than linked: the mods' settings (a start's changes stay in its folder).
const COPIED_FOLDERS: [&str; 1] = ["config"];
/// A copied folder bigger than this is linked instead (a mod keeping its data in `config/`).
const COPY_LIMIT: u64 = 256 * 1024 * 1024;
/// Game files bigger than this are left out (copying them would make every start slow).
const FILE_LIMIT: u64 = 16 * 1024 * 1024;

/// What [`make`] put in the folder, for the log.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct Made {
    pub mods: usize,
    pub left_out: usize,
    pub linked: usize,
    pub copied: usize,
}

/// Makes `folder` (anything there before goes) from `game_dir` for a start that goes without the
/// jars named in `left_out` (file names in `mods/`).
pub fn make(game_dir: &Path, folder: &Path, left_out: &HashSet<String>) -> io::Result<Made> {
    remove(folder)?;
    std::fs::create_dir_all(folder)?;
    let mut made = Made::default();
    let mods = folder.join("mods");
    std::fs::create_dir_all(&mods)?;
    match std::fs::read_dir(game_dir.join("mods")) {
        Ok(entries) => {
            for entry in entries.flatten() {
                let name = entry.file_name().to_string_lossy().into_owned();
                let source = entry.path();
                let kind = std::fs::symlink_metadata(&source)?;
                if kind.is_dir() || kind.file_type().is_symlink() {
                    // A loader's own subfolder: the start sees it as it is.
                    if crate::links::create(&mods.join(&name), &source, true).is_ok() {
                        made.linked += 1;
                    }
                    continue;
                }
                if !name.to_ascii_lowercase().ends_with(".jar") {
                    continue;
                }
                if left_out.contains(&name) {
                    made.left_out += 1;
                    continue;
                }
                let target = mods.join(&name);
                if std::fs::hard_link(&source, &target).is_err() {
                    std::fs::copy(&source, &target)?;
                }
                made.mods += 1;
            }
        }
        Err(error) if error.kind() == io::ErrorKind::NotFound => {}
        Err(error) => return Err(error),
    }
    for entry in std::fs::read_dir(game_dir)?.flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        let source = entry.path();
        if LEFT_OUT.iter().any(|left| left.eq_ignore_ascii_case(&name))
            || folder.starts_with(&source)
        {
            continue;
        }
        let meta = std::fs::symlink_metadata(&source)?;
        let target = folder.join(&name);
        if meta.is_dir() && !meta.file_type().is_symlink() {
            let copied = COPIED_FOLDERS.iter().any(|c| c.eq_ignore_ascii_case(&name))
                && tree_size(&source, COPY_LIMIT + 1) <= COPY_LIMIT;
            if copied {
                copy_tree(&source, &target)?;
                made.copied += 1;
            } else if crate::links::create(&target, &source, true).is_ok() {
                made.linked += 1;
            }
        } else if meta.is_file() {
            let lower = name.to_ascii_lowercase();
            if meta.len() <= FILE_LIMIT && !lower.starts_with("hs_err_pid") {
                std::fs::copy(&source, &target)?;
                made.copied += 1;
            }
        } else if crate::links::create(&target, &source, true).is_ok() {
            // A folder link of the player's: the start follows it as the game would.
            made.linked += 1;
        }
    }
    Ok(made)
}

/// Deletes `folder` and what it holds, never following a link (the real folders it points at stay
/// as they are). Nothing there is fine.
pub fn remove(folder: &Path) -> io::Result<()> {
    let meta = match std::fs::symlink_metadata(folder) {
        Ok(meta) => meta,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(()),
        Err(error) => return Err(error),
    };
    if is_link(&meta) {
        return crate::links::remove(folder);
    }
    if meta.is_dir() {
        for entry in std::fs::read_dir(folder)?.flatten() {
            remove(&entry.path())?;
        }
        std::fs::remove_dir(folder)
    } else {
        std::fs::remove_file(folder)
    }
}

fn is_link(meta: &std::fs::Metadata) -> bool {
    if meta.file_type().is_symlink() {
        return true;
    }
    #[cfg(windows)]
    {
        use std::os::windows::fs::FileTypeExt;
        meta.file_type().is_symlink_dir() || meta.file_type().is_symlink_file()
    }
    #[cfg(not(windows))]
    {
        false
    }
}

/// The bytes under `dir`, counting stopped once past `stop`; links are not followed.
fn tree_size(dir: &Path, stop: u64) -> u64 {
    let mut total = 0u64;
    let mut open = vec![dir.to_path_buf()];
    while let Some(next) = open.pop() {
        let Ok(entries) = std::fs::read_dir(&next) else {
            continue;
        };
        for entry in entries.flatten() {
            let Ok(meta) = std::fs::symlink_metadata(entry.path()) else {
                continue;
            };
            if is_link(&meta) {
                continue;
            }
            if meta.is_dir() {
                open.push(entry.path());
            } else {
                total += meta.len();
                if total > stop {
                    return total;
                }
            }
        }
    }
    total
}

/// Copies `from` to `to` (a new folder); links inside are left out.
fn copy_tree(from: &Path, to: &Path) -> io::Result<()> {
    std::fs::create_dir_all(to)?;
    for entry in std::fs::read_dir(from)?.flatten() {
        let source = entry.path();
        let meta = std::fs::symlink_metadata(&source)?;
        if is_link(&meta) {
            continue;
        }
        let target = to.join(entry.file_name());
        if meta.is_dir() {
            copy_tree(&source, &target)?;
        } else {
            std::fs::copy(&source, &target)?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn write(path: &Path, text: &str) {
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    }

    #[test]
    fn a_start_gets_its_own_mods_and_no_worlds() {
        let tmp = tempfile::tempdir().unwrap();
        let game = tmp.path().join("game");
        write(&game.join("saves/World/level.dat"), "world");
        write(&game.join("mods/a.jar"), "a");
        write(&game.join("mods/b.jar"), "b");
        write(&game.join("mods/c.jar.disabled"), "c");
        write(&game.join("config/sodium.json"), "{}");
        write(&game.join("resourcepacks/pack.zip"), "pack");
        write(&game.join("options.txt"), "lang:tr_tr");
        write(&game.join("logs/latest.log"), "old");
        let folder = tmp.path().join("instance/.launcher/search-start");
        let left_out = HashSet::from(["b.jar".to_owned()]);
        let made = make(&game, &folder, &left_out).unwrap();
        assert_eq!((made.mods, made.left_out), (1, 1));
        assert_eq!(
            std::fs::read_to_string(folder.join("mods/a.jar")).unwrap(),
            "a"
        );
        assert!(!folder.join("mods/b.jar").exists());
        assert!(!folder.join("mods/c.jar.disabled").exists());
        assert!(!folder.join("saves").exists());
        assert!(!folder.join("logs").exists());
        // The start reads the packs the game reads, through a link.
        assert_eq!(
            std::fs::read_to_string(folder.join("resourcepacks/pack.zip")).unwrap(),
            "pack"
        );
        // What the start writes in its settings stays in its folder.
        std::fs::write(folder.join("config/sodium.json"), "{\"changed\":true}").unwrap();
        std::fs::write(folder.join("options.txt"), "lang:en_us").unwrap();
        assert_eq!(
            std::fs::read_to_string(game.join("config/sodium.json")).unwrap(),
            "{}"
        );
        assert_eq!(
            std::fs::read_to_string(game.join("options.txt")).unwrap(),
            "lang:tr_tr"
        );

        // Deleting the folder leaves every real file where it was.
        remove(&folder).unwrap();
        assert!(!folder.exists());
        for file in [
            "mods/a.jar",
            "mods/b.jar",
            "mods/c.jar.disabled",
            "resourcepacks/pack.zip",
            "saves/World/level.dat",
            "config/sodium.json",
        ] {
            assert!(game.join(file).is_file(), "{file}");
        }
        // A second removal finds nothing to do.
        remove(&folder).unwrap();
    }

    #[test]
    fn a_folder_inside_the_game_folder_is_not_copied_into_itself() {
        let tmp = tempfile::tempdir().unwrap();
        let game = tmp.path().join("game");
        write(&game.join("mods/a.jar"), "a");
        let folder = game.join(".launcher/search-start");
        make(&game, &folder, &HashSet::new()).unwrap();
        assert!(folder.join("mods/a.jar").is_file());
        assert!(!folder.join(".launcher").exists());
        remove(&folder).unwrap();
        assert!(game.join("mods/a.jar").is_file());
    }
}
