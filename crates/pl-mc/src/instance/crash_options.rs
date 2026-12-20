//! One-press repairs of a crash in the game's `options.txt` (CRASH-JAVA, TELEM-219): the player's
//! resource packs off, the mipmap levels down. Each keeps a copy of the file first, so "Geri al"
//! brings back what was there; the copies share the key fixes' folder and its limit.

use std::collections::HashMap;
use std::path::Path;

use serde::{Deserialize, Serialize};

use super::options::{key_value, split_lines, write_options};
use crate::error::{Error, Result};
use crate::launch::crash::CrashKind;

const OPTIONS_FILE: &str = "options.txt";
const PACKS: &str = "resourcePacks";
const INCOMPATIBLE_PACKS: &str = "incompatibleResourcePacks";
const MIPMAPS: &str = "mipmapLevels";
/// The keys a fix changes, the only ones its undo touches once the game saved the file again.
const FIX_KEYS: [&str; 3] = [PACKS, INCOMPATIBLE_PACKS, MIPMAPS];

/// What a crash repair could change in an instance's `options.txt`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct CrashOptions {
    /// Resource packs of the player's own that are on (not the game's or the mod loader's).
    pub packs: u32,
    /// The mipmap levels (0 when off or not set).
    pub mipmaps: u32,
}

/// A change to `options.txt` the crash dialog offers.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub enum OptionsFix {
    /// Turn the player's resource packs off.
    Packs,
    /// Set the mipmap levels to 0.
    Mipmaps,
}

/// The change the crash dialog offers, and how much it changes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct OptionsFixOffer {
    pub fix: OptionsFix,
    /// The player's packs that go off, or the mipmap levels there are.
    pub count: u32,
}

/// What a crash of `kind` gets offered in the options: for textures that did not fit, the
/// player's packs off, else the mipmaps down; for memory that ran out with no more to give, the
/// packs off; and from the second crash in a row that nothing else answers, the packs off (a
/// change that can help, where playing again alone cannot).
pub fn options_fix_for(
    kind: CrashKind,
    options: CrashOptions,
    more_memory: bool,
    repeated: u32,
    other_offer: bool,
) -> Option<OptionsFixOffer> {
    let packs = (options.packs > 0).then_some(OptionsFixOffer {
        fix: OptionsFix::Packs,
        count: options.packs,
    });
    match kind {
        CrashKind::TexturesTooLarge => packs.or_else(|| {
            (options.mipmaps > 0).then_some(OptionsFixOffer {
                fix: OptionsFix::Mipmaps,
                count: options.mipmaps,
            })
        }),
        CrashKind::OutOfMemory if !more_memory => packs,
        CrashKind::Unknown
        | CrashKind::ModCrash
        | CrashKind::ModError
        | CrashKind::GraphicsDriver
            if repeated >= 2 && !other_offer =>
        {
            packs
        }
        _ => None,
    }
}

/// What [`apply_options_fix`] did.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct OptionsFixDone {
    pub fix: OptionsFix,
    /// The copy of `options.txt` from before, for [`undo_options_fix`].
    pub backup: String,
    /// The packs turned off, or the mipmap levels there were.
    pub count: u32,
}

/// The instance's options as a crash repair sees them; nothing when there is no file.
pub async fn crash_options(game_dir: &Path) -> CrashOptions {
    match tokio::fs::read(game_dir.join(OPTIONS_FILE)).await {
        Ok(content) => read_crash_options(&content),
        Err(_) => CrashOptions::default(),
    }
}

/// Applies `fix` to `<game_dir>/options.txt` after keeping a copy. `None` when it changes
/// nothing (no packs of the player's on, mipmaps already off, no file). The game must not be
/// running: it writes its own copy back.
pub async fn apply_options_fix(game_dir: &Path, fix: OptionsFix) -> Result<Option<OptionsFixDone>> {
    let path = game_dir.join(OPTIONS_FILE);
    let content = match tokio::fs::read(&path).await {
        Ok(content) => content,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(Error::io(&path, error)),
    };
    let Some((changed, count)) = fixed(&content, fix) else {
        return Ok(None);
    };
    let backup = super::keys::save_backup(game_dir, &content).await?;
    write_options(&path, changed).await?;
    tracing::info!(?fix, count, "crash repair changed options.txt");
    Ok(Some(OptionsFixDone { fix, backup, count }))
}

/// Undoes an [`apply_options_fix`] from its copy: the whole copy while the file is as the fix left
/// it, else only the fix's keys (the game's other changes stay); then deletes the copy. `false`
/// when that copy no longer exists (nothing changes then). The game must not be running.
pub async fn undo_options_fix(game_dir: &Path, backup: &str) -> Result<bool> {
    let Some(saved) = super::keys::read_backup(game_dir, backup).await? else {
        return Ok(false);
    };
    let path = game_dir.join(OPTIONS_FILE);
    let (current, restored) = match tokio::fs::read(&path).await {
        Ok(current) => {
            let restored = undone(&current, &saved);
            (Some(current), restored)
        }
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => (None, saved),
        Err(error) => return Err(Error::io(&path, error)),
    };
    if current.as_deref() != Some(restored.as_slice()) {
        write_options(&path, restored).await?;
    }
    super::keys::remove_backup(game_dir, backup).await;
    tracing::info!(backup = %backup, "crash repair of options.txt undone");
    Ok(true)
}

fn read_crash_options(content: &[u8]) -> CrashOptions {
    let mut options = CrashOptions::default();
    for (text, _) in split_lines(content) {
        match key_value(text) {
            Some((PACKS, value)) => {
                options.packs =
                    pack_list(value).map_or(0, |list| player_packs(&list).count() as u32);
            }
            Some((MIPMAPS, value)) => {
                options.mipmaps = std::str::from_utf8(value)
                    .ok()
                    .and_then(|v| v.trim().parse().ok())
                    .unwrap_or(0);
            }
            _ => {}
        }
    }
    options
}

fn pack_list(value: &[u8]) -> Option<Vec<String>> {
    serde_json::from_slice(value).ok()
}

/// The packs of the player's own in a pack list: `file/...` since 1.13 (the list also holds the
/// game's `vanilla` and the loaders' packs); before, the list holds only the player's.
fn player_packs(list: &[String]) -> impl Iterator<Item = &String> {
    let modern = list.iter().any(|id| id == "vanilla" || id.contains('/'));
    list.iter()
        .filter(move |id| !modern || id.starts_with("file/"))
}

/// `content` with `fix` applied and how much it changed; `None` when nothing changes.
fn fixed(content: &[u8], fix: OptionsFix) -> Option<(Vec<u8>, u32)> {
    let mut out = Vec::with_capacity(content.len());
    let mut count = 0;
    let mut removed: Vec<String> = Vec::new();
    // The pack list comes first: the incompatible list loses the same packs.
    if fix == OptionsFix::Packs {
        for (text, _) in split_lines(content) {
            if let Some((PACKS, value)) = key_value(text)
                && let Some(list) = pack_list(value)
            {
                removed = player_packs(&list).cloned().collect();
            }
        }
        count = removed.len() as u32;
        if count == 0 {
            return None;
        }
    }
    for (text, ending) in split_lines(content) {
        let line = match (fix, key_value(text)) {
            (OptionsFix::Packs, Some((key @ (PACKS | INCOMPATIBLE_PACKS), value))) => {
                pack_list(value).map(|list| {
                    let kept: Vec<&String> =
                        list.iter().filter(|id| !removed.contains(id)).collect();
                    let list = serde_json::to_string(&kept).unwrap_or_else(|_| "[]".to_owned());
                    format!("{key}:{list}").into_bytes()
                })
            }
            (OptionsFix::Mipmaps, Some((MIPMAPS, value))) => {
                let levels: u32 = std::str::from_utf8(value)
                    .ok()
                    .and_then(|v| v.trim().parse().ok())
                    .unwrap_or(0);
                (levels > 0).then(|| {
                    count = levels;
                    format!("{MIPMAPS}:0").into_bytes()
                })
            }
            _ => None,
        };
        out.extend_from_slice(line.as_deref().unwrap_or(text));
        out.extend_from_slice(ending);
    }
    (count > 0).then_some((out, count))
}

/// `current` with the fix's keys back at their values in `backup`: `backup` itself while the
/// file is as a fix left it; else only those lines change (a line the fix's copy lacks goes).
fn undone(current: &[u8], backup: &[u8]) -> Vec<u8> {
    let as_fixed = |fix| fixed(backup, fix).map(|(changed, _)| changed);
    if [OptionsFix::Packs, OptionsFix::Mipmaps]
        .into_iter()
        .any(|fix| as_fixed(fix).as_deref() == Some(current))
    {
        return backup.to_vec();
    }
    let mut before: HashMap<&str, &[u8]> = HashMap::new();
    for (text, _) in split_lines(backup) {
        if let Some((key, value)) = key_value(text)
            && FIX_KEYS.contains(&key)
        {
            before.insert(key, value);
        }
    }
    let mut out = Vec::with_capacity(current.len());
    for (text, ending) in split_lines(current) {
        match key_value(text)
            .map(|(key, _)| key)
            .filter(|key| FIX_KEYS.contains(key))
        {
            Some(key) => {
                if let Some(value) = before.get(key) {
                    out.extend_from_slice(key.as_bytes());
                    out.push(b':');
                    out.extend_from_slice(value);
                    out.extend_from_slice(ending);
                }
            }
            None => {
                out.extend_from_slice(text);
                out.extend_from_slice(ending);
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    const OPTIONS: &str = "version:3465\nresourcePacks:[\"vanilla\",\"mod_resources\",\"file/Faithful 64x.zip\",\"file/Fresh Animations\"]\nincompatibleResourcePacks:[\"file/Fresh Animations\"]\nmipmapLevels:4\nrenderDistance:12\n";

    #[test]
    fn reads_the_players_packs_and_the_mipmaps() {
        let options = read_crash_options(OPTIONS.as_bytes());
        assert_eq!(
            options,
            CrashOptions {
                packs: 2,
                mipmaps: 4
            }
        );
        // Before 1.13 the list holds only the player's packs.
        let old = read_crash_options(b"resourcePacks:[\"Faithful 32x.zip\"]\nmipmapLevels:0\n");
        assert_eq!(
            old,
            CrashOptions {
                packs: 1,
                mipmaps: 0
            }
        );
        assert_eq!(
            read_crash_options(b"resourcePacks:[\"vanilla\",\"fabric\"]\n").packs,
            0
        );
    }

    #[test]
    fn turns_off_only_the_players_packs() {
        let (changed, count) = fixed(OPTIONS.as_bytes(), OptionsFix::Packs).expect("a change");
        assert_eq!(count, 2);
        assert_eq!(
            String::from_utf8(changed).unwrap(),
            "version:3465\nresourcePacks:[\"vanilla\",\"mod_resources\"]\nincompatibleResourcePacks:[]\nmipmapLevels:4\nrenderDistance:12\n"
        );
        assert_eq!(
            fixed(b"resourcePacks:[\"vanilla\"]\n", OptionsFix::Packs),
            None
        );
    }

    #[test]
    fn turns_the_mipmaps_off() {
        let (changed, count) = fixed(OPTIONS.as_bytes(), OptionsFix::Mipmaps).expect("a change");
        assert_eq!(count, 4);
        assert!(
            String::from_utf8(changed)
                .unwrap()
                .contains("\nmipmapLevels:0\n")
        );
        assert_eq!(fixed(b"mipmapLevels:0\n", OptionsFix::Mipmaps), None);
    }

    #[test]
    fn undo_keeps_what_the_game_changed_since() {
        let (changed, _) = fixed(OPTIONS.as_bytes(), OptionsFix::Packs).expect("a change");
        assert_eq!(undone(&changed, OPTIONS.as_bytes()), OPTIONS.as_bytes());
        // The game saved the file meanwhile, with another render distance.
        let saved = String::from_utf8(changed)
            .unwrap()
            .replace("renderDistance:12", "renderDistance:8");
        let restored = String::from_utf8(undone(saved.as_bytes(), OPTIONS.as_bytes())).unwrap();
        assert_eq!(
            restored,
            OPTIONS.replace("renderDistance:12", "renderDistance:8")
        );
    }

    #[test]
    fn offers_what_answers_the_crash() {
        let both = CrashOptions {
            packs: 2,
            mipmaps: 4,
        };
        let mipmaps = CrashOptions {
            packs: 0,
            mipmaps: 4,
        };
        let fix = |kind, options, more_memory, repeated, other| {
            options_fix_for(kind, options, more_memory, repeated, other).map(|o| (o.fix, o.count))
        };
        assert_eq!(
            fix(CrashKind::TexturesTooLarge, both, false, 1, false),
            Some((OptionsFix::Packs, 2))
        );
        assert_eq!(
            fix(CrashKind::TexturesTooLarge, mipmaps, false, 1, false),
            Some((OptionsFix::Mipmaps, 4))
        );
        assert_eq!(
            fix(
                CrashKind::TexturesTooLarge,
                CrashOptions::default(),
                false,
                1,
                false
            ),
            None
        );
        // Memory first while the machine has more to give.
        assert_eq!(fix(CrashKind::OutOfMemory, both, true, 1, false), None);
        assert_eq!(
            fix(CrashKind::OutOfMemory, both, false, 1, false),
            Some((OptionsFix::Packs, 2))
        );
        // A crash nothing explains: from the second time, when nothing else is offered.
        assert_eq!(fix(CrashKind::Unknown, both, false, 1, false), None);
        assert_eq!(fix(CrashKind::Unknown, both, false, 2, true), None);
        assert_eq!(
            fix(CrashKind::Unknown, both, false, 2, false),
            Some((OptionsFix::Packs, 2))
        );
        assert_eq!(fix(CrashKind::Unknown, mipmaps, false, 3, false), None);
        assert_eq!(fix(CrashKind::JavaTooOld, both, false, 3, false), None);
    }

    #[tokio::test]
    async fn applies_and_undoes_in_the_folder() {
        // An instance folder with its game folder: the copies go next to it.
        let dir = tempfile::tempdir().unwrap();
        let game = dir.path().join("minecraft");
        std::fs::create_dir_all(&game).unwrap();
        let path = game.join(OPTIONS_FILE);
        std::fs::write(&path, OPTIONS).unwrap();
        assert_eq!(
            crash_options(&game).await,
            CrashOptions {
                packs: 2,
                mipmaps: 4
            }
        );
        let done = apply_options_fix(&game, OptionsFix::Packs)
            .await
            .unwrap()
            .expect("a change");
        assert_eq!(done.count, 2);
        assert_eq!(crash_options(&game).await.packs, 0);
        assert!(undo_options_fix(&game, &done.backup).await.unwrap());
        assert_eq!(std::fs::read_to_string(&path).unwrap(), OPTIONS);
        // The copy is gone once used.
        assert!(!undo_options_fix(&game, &done.backup).await.unwrap());
    }
}
