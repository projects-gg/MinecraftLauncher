//! One-press repairs of a crash in the game's options (CRASH-JAVA, CRASH-ENDS; TELEM-219): the
//! player's resource packs off, the mipmap levels down, a shorter view distance (`options.txt`)
//! and Iris's shader off (`config/iris.properties`), the system's own sound device, and Forge's own
//! loading screen off (`config/splash.properties`; CRASH-2220). A change to `options.txt` keeps a copy of
//! the file first, so "Geri Alın" brings back what was there; the copies share the key fixes'
//! folder and its limit. "Geri Alın" of the shader and of the loading screen turns it back on: only
//! that switch changes.
//! Which one a crash gets is [`crate::launch::crash::next_step`]'s choice.

use std::collections::HashMap;
use std::path::Path;

use serde::{Deserialize, Serialize};

use super::options::{key_value, split_lines, write_options};
use super::shaders::{set_shaders, shader_state};
use crate::error::{Error, Result};

const OPTIONS_FILE: &str = "options.txt";
const PACKS: &str = "resourcePacks";
const INCOMPATIBLE_PACKS: &str = "incompatibleResourcePacks";
const MIPMAPS: &str = "mipmapLevels";
const VIEW: &str = "renderDistance";
const SIMULATION: &str = "simulationDistance";
/// The sound device picked in the game (1.18 and newer), `""` for the system's own.
const SOUND: &str = "soundDevice";
const SYSTEM_SOUND: &[u8] = b"\"\"";
/// Forge's settings of its own loading screen (1.12.2 and older), read before the window opens.
const SPLASH_FILE: &str = "config/splash.properties";
const SPLASH: &str = "enabled";
/// The view distances a crash repair steps down to, one per press: "Akıcı"'s, then the shortest
/// the dialog goes. The simulation distance follows when it is longer.
const VIEW_STEPS: [u32; 2] = [8, 6];

/// What a crash repair could change in an instance's options.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct CrashOptions {
    /// Resource packs of the player's own that are on (not the game's or the mod loader's).
    pub packs: u32,
    /// The mipmap levels (0 when off or not set).
    pub mipmaps: u32,
    /// The view distance in chunks (0 when not set).
    pub view: u32,
    /// Iris draws a shader pack ([`shader_state`]).
    pub shader: bool,
    /// A sound device is picked in the game instead of the system's own.
    pub sound: bool,
    /// Forge draws its own loading screen (1.12.2 and older).
    pub splash: bool,
}

impl CrashOptions {
    /// `fix` with how much it changes here; `None` when it changes nothing.
    pub fn offer(&self, fix: OptionsFix) -> Option<OptionsFixOffer> {
        let count = match fix {
            OptionsFix::Packs => self.packs,
            OptionsFix::Mipmaps => self.mipmaps,
            OptionsFix::ViewDistance => shorter_view(self.view).unwrap_or(0),
            OptionsFix::Shader => u32::from(self.shader),
            OptionsFix::SoundDevice => u32::from(self.sound),
            OptionsFix::Splash => u32::from(self.splash),
        };
        (count > 0).then_some(OptionsFixOffer { fix, count })
    }
}

/// A change to the game's options the crash dialog offers.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub enum OptionsFix {
    /// Turn the player's resource packs off.
    Packs,
    /// Set the mipmap levels to 0.
    Mipmaps,
    /// A shorter view distance, one step of [`VIEW_STEPS`] (CRASH-ENDS).
    ViewDistance,
    /// Iris's shader off (CRASH-ENDS).
    Shader,
    /// The system's own sound device instead of the one picked in the game, which does not answer
    /// (CRASH-2220).
    SoundDevice,
    /// Forge's own loading screen off (1.12.2 and older): it hands the window between two threads
    /// while the game loads, which LWJGL 2 on macOS may crash in (CRASH-2220).
    Splash,
}

impl OptionsFix {
    /// The `options.txt` keys the fix changes, the only ones its undo touches once the game saved
    /// the file again.
    fn keys(self) -> &'static [&'static str] {
        match self {
            Self::Packs => &[PACKS, INCOMPATIBLE_PACKS],
            Self::Mipmaps => &[MIPMAPS],
            Self::ViewDistance => &[VIEW, SIMULATION],
            Self::SoundDevice => &[SOUND],
            Self::Shader | Self::Splash => &[],
        }
    }
}

/// The change the crash dialog offers, and how much it changes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct OptionsFixOffer {
    pub fix: OptionsFix,
    /// The player's packs that go off, the mipmap levels there are, the view distance it sets (1
    /// for the shader).
    pub count: u32,
}

/// What [`apply_options_fix`] did.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct OptionsFixDone {
    pub fix: OptionsFix,
    /// The copy of `options.txt` from before, for [`undo_options_fix`] (empty for the shader).
    pub backup: String,
    /// The packs turned off, the mipmap levels there were, the view distance set (1 for the
    /// shader).
    pub count: u32,
}

/// The view distance one step shorter than `view` ([`VIEW_STEPS`]); `None` at the shortest.
fn shorter_view(view: u32) -> Option<u32> {
    VIEW_STEPS.into_iter().find(|&step| view > step)
}

/// The instance's options as a crash repair sees them; nothing when there is no file.
pub async fn crash_options(game_dir: &Path) -> CrashOptions {
    let mut options = match tokio::fs::read(game_dir.join(OPTIONS_FILE)).await {
        Ok(content) => read_crash_options(&content),
        Err(_) => CrashOptions::default(),
    };
    options.shader = matches!(shader_state(game_dir).await, Ok(Some(state)) if state.on);
    options.splash = tokio::fs::read(game_dir.join(SPLASH_FILE))
        .await
        .is_ok_and(|content| splash_set(&content, false).is_some());
    options
}

/// Applies `fix` to `<game_dir>/options.txt` after keeping a copy (Iris's settings for the
/// shader). `None` when it changes nothing (no packs of the player's on, mipmaps already off, the
/// shortest view distance, no shader on, no file). The game must not be running: it writes its
/// own copy back.
pub async fn apply_options_fix(game_dir: &Path, fix: OptionsFix) -> Result<Option<OptionsFixDone>> {
    if fix == OptionsFix::Shader {
        if !matches!(shader_state(game_dir).await?, Some(state) if state.on) {
            return Ok(None);
        }
        set_shaders(game_dir, false).await?;
        tracing::info!("crash repair turned the shader off");
        return Ok(Some(OptionsFixDone {
            fix,
            backup: String::new(),
            count: 1,
        }));
    }
    if fix == OptionsFix::Splash {
        let changed = switch_splash(game_dir, false).await?;
        tracing::info!(changed, "crash repair turned Forge's loading screen off");
        return Ok(changed.then_some(OptionsFixDone {
            fix,
            backup: String::new(),
            count: 1,
        }));
    }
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

/// Undoes an [`apply_options_fix`]: the shader back on; else from its copy, the whole copy while
/// the file is as the fix left it, else only the fix's keys (the game's other changes stay), then
/// the copy goes. `false` when there is nothing to undo (the copy or the shader is gone). The
/// game must not be running.
pub async fn undo_options_fix(game_dir: &Path, fix: OptionsFix, backup: &str) -> Result<bool> {
    if fix == OptionsFix::Shader {
        let back = set_shaders(game_dir, true).await?.is_some();
        tracing::info!(back, "crash repair of the shader undone");
        return Ok(back);
    }
    if fix == OptionsFix::Splash {
        let back = switch_splash(game_dir, true).await?;
        tracing::info!(back, "crash repair of Forge's loading screen undone");
        return Ok(back);
    }
    let Some(saved) = super::keys::read_backup(game_dir, backup).await? else {
        return Ok(false);
    };
    let path = game_dir.join(OPTIONS_FILE);
    let (current, restored) = match tokio::fs::read(&path).await {
        Ok(current) => {
            let restored = undone(&current, &saved, fix);
            (Some(current), restored)
        }
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => (None, saved),
        Err(error) => return Err(Error::io(&path, error)),
    };
    if current.as_deref() != Some(restored.as_slice()) {
        write_options(&path, restored).await?;
    }
    super::keys::remove_backup(game_dir, backup).await;
    tracing::info!(?fix, backup = %backup, "crash repair of options.txt undone");
    Ok(true)
}

/// `splash.properties` with Forge's loading screen on or off; `None` when it is so already, or the
/// file does not say.
fn splash_set(content: &[u8], on: bool) -> Option<Vec<u8>> {
    let mut changed = false;
    let mut out = Vec::with_capacity(content.len() + 1);
    for (text, ending) in split_lines(content) {
        let value = std::str::from_utf8(text)
            .ok()
            .and_then(|line| line.split_once('='))
            .filter(|(key, _)| key.trim() == SPLASH)
            .map(|(_, value)| value.trim());
        if value.is_some_and(|value| value.eq_ignore_ascii_case(if on { "false" } else { "true" }))
        {
            changed = true;
            out.extend_from_slice(format!("{SPLASH}={on}").as_bytes());
        } else {
            out.extend_from_slice(text);
        }
        out.extend_from_slice(ending);
    }
    changed.then_some(out)
}

/// Turns Forge's loading screen on or off; `false` when nothing changed.
async fn switch_splash(game_dir: &Path, on: bool) -> Result<bool> {
    let path = game_dir.join(SPLASH_FILE);
    let content = match tokio::fs::read(&path).await {
        Ok(content) => content,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(false),
        Err(error) => return Err(Error::io(&path, error)),
    };
    let Some(changed) = splash_set(&content, on) else {
        return Ok(false);
    };
    write_options(&path, changed).await?;
    Ok(true)
}

/// A whole number option's value (0 when it is not one).
fn number(value: &[u8]) -> u32 {
    std::str::from_utf8(value)
        .ok()
        .and_then(|v| v.trim().parse().ok())
        .unwrap_or(0)
}

fn read_crash_options(content: &[u8]) -> CrashOptions {
    let mut options = CrashOptions::default();
    for (text, _) in split_lines(content) {
        match key_value(text) {
            Some((PACKS, value)) => {
                options.packs =
                    pack_list(value).map_or(0, |list| player_packs(&list).count() as u32);
            }
            Some((MIPMAPS, value)) => options.mipmaps = number(value),
            Some((VIEW, value)) => options.view = number(value),
            Some((SOUND, value)) => options.sound = picked_sound(value),
            _ => {}
        }
    }
    options
}

/// The `soundDevice` option names a device.
fn picked_sound(value: &[u8]) -> bool {
    let value = value.trim_ascii();
    !value.is_empty() && value != SYSTEM_SOUND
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

/// `content` with `fix` applied and how much it changed; `None` when nothing changes (and for the
/// shader, which is not in this file).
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
    // The view distance one step shorter; the simulation distance follows it down.
    let view_to = if fix == OptionsFix::ViewDistance {
        let view = split_lines(content)
            .into_iter()
            .find_map(|(text, _)| match key_value(text) {
                Some((VIEW, value)) => Some(number(value)),
                _ => None,
            })
            .unwrap_or(0);
        count = shorter_view(view)?;
        count
    } else {
        0
    };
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
                let levels = number(value);
                (levels > 0).then(|| {
                    count = levels;
                    format!("{MIPMAPS}:0").into_bytes()
                })
            }
            (OptionsFix::SoundDevice, Some((SOUND, value))) => picked_sound(value).then(|| {
                count = 1;
                [SOUND.as_bytes(), b":", SYSTEM_SOUND].concat()
            }),
            (OptionsFix::ViewDistance, Some((key @ (VIEW | SIMULATION), value))) => {
                (number(value) > view_to).then(|| format!("{key}:{view_to}").into_bytes())
            }
            _ => None,
        };
        out.extend_from_slice(line.as_deref().unwrap_or(text));
        out.extend_from_slice(ending);
    }
    (count > 0).then_some((out, count))
}

/// `current` with `fix`'s keys back at their values in `backup`: `backup` itself while the file is
/// as the fix left it; else only those lines change (a line the fix's copy lacks goes).
fn undone(current: &[u8], backup: &[u8], fix: OptionsFix) -> Vec<u8> {
    if fixed(backup, fix).map(|(changed, _)| changed).as_deref() == Some(current) {
        return backup.to_vec();
    }
    let keys = fix.keys();
    let mut before: HashMap<&str, &[u8]> = HashMap::new();
    for (text, _) in split_lines(backup) {
        if let Some((key, value)) = key_value(text)
            && keys.contains(&key)
        {
            before.insert(key, value);
        }
    }
    let mut out = Vec::with_capacity(current.len());
    for (text, ending) in split_lines(current) {
        match key_value(text)
            .map(|(key, _)| key)
            .filter(|key| keys.contains(key))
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

    const OPTIONS: &str = "version:3465\nresourcePacks:[\"vanilla\",\"mod_resources\",\"file/Faithful 64x.zip\",\"file/Fresh Animations\"]\nincompatibleResourcePacks:[\"file/Fresh Animations\"]\nmipmapLevels:4\nrenderDistance:12\nsimulationDistance:10\n";

    #[test]
    fn reads_the_players_packs_the_mipmaps_and_the_view() {
        let options = read_crash_options(OPTIONS.as_bytes());
        assert_eq!(
            options,
            CrashOptions {
                packs: 2,
                mipmaps: 4,
                view: 12,
                ..CrashOptions::default()
            }
        );
        // Before 1.13 the list holds only the player's packs.
        let old = read_crash_options(b"resourcePacks:[\"Faithful 32x.zip\"]\nmipmapLevels:0\n");
        assert_eq!(
            old,
            CrashOptions {
                packs: 1,
                ..CrashOptions::default()
            }
        );
        assert_eq!(
            read_crash_options(b"resourcePacks:[\"vanilla\",\"fabric\"]\n").packs,
            0
        );
    }

    #[test]
    fn offers_only_what_changes_something() {
        let options = read_crash_options(OPTIONS.as_bytes());
        let offer = |fix| options.offer(fix).map(|o| o.count);
        assert_eq!(offer(OptionsFix::Packs), Some(2));
        assert_eq!(offer(OptionsFix::Mipmaps), Some(4));
        assert_eq!(offer(OptionsFix::ViewDistance), Some(8));
        assert_eq!(offer(OptionsFix::Shader), None);
        let light = CrashOptions {
            view: 6,
            shader: true,
            ..CrashOptions::default()
        };
        assert_eq!(light.offer(OptionsFix::Packs), None);
        assert_eq!(light.offer(OptionsFix::ViewDistance), None);
        assert_eq!(light.offer(OptionsFix::Shader).map(|o| o.count), Some(1));
    }

    #[test]
    fn turns_off_only_the_players_packs() {
        let (changed, count) = fixed(OPTIONS.as_bytes(), OptionsFix::Packs).expect("a change");
        assert_eq!(count, 2);
        assert_eq!(
            String::from_utf8(changed).unwrap(),
            "version:3465\nresourcePacks:[\"vanilla\",\"mod_resources\"]\nincompatibleResourcePacks:[]\nmipmapLevels:4\nrenderDistance:12\nsimulationDistance:10\n"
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
    fn the_view_distance_steps_down_with_the_simulation_distance() {
        let (changed, count) =
            fixed(OPTIONS.as_bytes(), OptionsFix::ViewDistance).expect("a change");
        assert_eq!(count, 8);
        let changed = String::from_utf8(changed).unwrap();
        assert_eq!(
            changed,
            OPTIONS
                .replace("renderDistance:12", "renderDistance:8")
                .replace("simulationDistance:10", "simulationDistance:8")
        );
        // The next press goes to the shortest; a shorter simulation distance stays.
        let (shorter, count) = fixed(
            b"renderDistance:8\nsimulationDistance:5\n",
            OptionsFix::ViewDistance,
        )
        .expect("a change");
        assert_eq!(count, 6);
        assert_eq!(
            String::from_utf8(shorter).unwrap(),
            "renderDistance:6\nsimulationDistance:5\n"
        );
        // At the shortest, or with no view distance written, nothing changes.
        assert_eq!(fixed(b"renderDistance:6\n", OptionsFix::ViewDistance), None);
        assert_eq!(fixed(b"version:3465\n", OptionsFix::ViewDistance), None);
        assert_eq!(fixed(OPTIONS.as_bytes(), OptionsFix::Shader), None);
    }

    #[test]
    fn undo_keeps_what_the_game_changed_since() {
        let (changed, _) = fixed(OPTIONS.as_bytes(), OptionsFix::Packs).expect("a change");
        assert_eq!(
            undone(&changed, OPTIONS.as_bytes(), OptionsFix::Packs),
            OPTIONS.as_bytes()
        );
        // The game saved the file meanwhile, with another render distance.
        let saved = String::from_utf8(changed)
            .unwrap()
            .replace("renderDistance:12", "renderDistance:8");
        let restored = String::from_utf8(undone(
            saved.as_bytes(),
            OPTIONS.as_bytes(),
            OptionsFix::Packs,
        ))
        .unwrap();
        assert_eq!(
            restored,
            OPTIONS.replace("renderDistance:12", "renderDistance:8")
        );
        // A view distance undone after the player changed the mipmaps in the game: only the
        // distances come back.
        let (changed, _) = fixed(OPTIONS.as_bytes(), OptionsFix::ViewDistance).expect("a change");
        let saved = String::from_utf8(changed)
            .unwrap()
            .replace("mipmapLevels:4", "mipmapLevels:2");
        let restored = String::from_utf8(undone(
            saved.as_bytes(),
            OPTIONS.as_bytes(),
            OptionsFix::ViewDistance,
        ))
        .unwrap();
        assert_eq!(
            restored,
            OPTIONS.replace("mipmapLevels:4", "mipmapLevels:2")
        );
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
                mipmaps: 4,
                view: 12,
                ..CrashOptions::default()
            }
        );
        let done = apply_options_fix(&game, OptionsFix::Packs)
            .await
            .unwrap()
            .expect("a change");
        assert_eq!(done.count, 2);
        assert_eq!(crash_options(&game).await.packs, 0);
        assert!(
            undo_options_fix(&game, OptionsFix::Packs, &done.backup)
                .await
                .unwrap()
        );
        assert_eq!(std::fs::read_to_string(&path).unwrap(), OPTIONS);
        // The copy is gone once used.
        assert!(
            !undo_options_fix(&game, OptionsFix::Packs, &done.backup)
                .await
                .unwrap()
        );
        let done = apply_options_fix(&game, OptionsFix::ViewDistance)
            .await
            .unwrap()
            .expect("a change");
        assert_eq!(done.count, 8);
        assert_eq!(crash_options(&game).await.view, 8);
        assert!(
            undo_options_fix(&game, OptionsFix::ViewDistance, &done.backup)
                .await
                .unwrap()
        );
        assert_eq!(std::fs::read_to_string(&path).unwrap(), OPTIONS);
    }

    #[test]
    fn a_picked_sound_device_goes_back_to_the_systems() {
        let options = b"version:4440\nsoundDevice:\"OpenAL Soft on Headset (Bluetooth)\"\nrenderDistance:12\n";
        assert!(read_crash_options(options).sound);
        let (changed, count) = fixed(options, OptionsFix::SoundDevice).unwrap();
        assert_eq!(count, 1);
        assert_eq!(
            changed,
            b"version:4440\nsoundDevice:\"\"\nrenderDistance:12\n"
        );
        assert_eq!(undone(&changed, options, OptionsFix::SoundDevice), options);
        // The system's own already.
        assert!(!read_crash_options(&changed).sound);
        assert!(fixed(&changed, OptionsFix::SoundDevice).is_none());
    }

    #[tokio::test]
    async fn turns_forges_loading_screen_off_and_back_on() {
        let dir = tempfile::tempdir().unwrap();
        let game = dir.path();
        // No Forge that has one: nothing to offer, nothing written.
        assert!(!crash_options(game).await.splash);
        assert_eq!(
            apply_options_fix(game, OptionsFix::Splash).await.unwrap(),
            None
        );
        assert!(!game.join(SPLASH_FILE).exists());

        std::fs::create_dir_all(game.join("config")).unwrap();
        let file = game.join(SPLASH_FILE);
        let before = "#Splash screen properties\r\n#Mon Dec 21\r\nenabled=true\r\nrotate=false\r\nlogoOffset=0\r\n";
        std::fs::write(&file, before).unwrap();
        assert!(crash_options(game).await.splash);
        let done = apply_options_fix(game, OptionsFix::Splash)
            .await
            .unwrap()
            .unwrap();
        assert_eq!((done.count, done.backup.as_str()), (1, ""));
        assert_eq!(
            std::fs::read_to_string(&file).unwrap(),
            before.replace("enabled=true", "enabled=false")
        );
        assert!(!crash_options(game).await.splash);
        assert!(
            undo_options_fix(game, OptionsFix::Splash, &done.backup)
                .await
                .unwrap()
        );
        assert_eq!(std::fs::read_to_string(&file).unwrap(), before);
    }

    #[tokio::test]
    async fn turns_the_shader_off_and_back_on() {
        let dir = tempfile::tempdir().unwrap();
        let game = dir.path();
        for folder in ["config", "mods", "shaderpacks"] {
            std::fs::create_dir_all(game.join(folder)).unwrap();
        }
        let iris = "shaderPack=BSL_v8.4.zip\nenableShaders=true\n";
        std::fs::write(game.join(super::super::IRIS_PROPERTIES), iris).unwrap();
        std::fs::write(game.join("shaderpacks/BSL_v8.4.zip"), b"zip").unwrap();
        // No Iris: no shader to turn off.
        assert!(!crash_options(game).await.shader);
        assert_eq!(
            apply_options_fix(game, OptionsFix::Shader).await.unwrap(),
            None
        );
        std::fs::write(
            game.join("mods/iris.jar"),
            crate::mods::scan::test_jars::fabric_jar("iris", "1.8.0", ""),
        )
        .unwrap();
        assert!(crash_options(game).await.shader);
        let done = apply_options_fix(game, OptionsFix::Shader)
            .await
            .unwrap()
            .expect("a change");
        assert_eq!((done.fix, done.count), (OptionsFix::Shader, 1));
        assert!(!crash_options(game).await.shader);
        assert!(
            undo_options_fix(game, OptionsFix::Shader, &done.backup)
                .await
                .unwrap()
        );
        assert!(crash_options(game).await.shader);
        assert_eq!(
            std::fs::read_to_string(game.join(super::super::IRIS_PROPERTIES)).unwrap(),
            iris
        );
    }
}
