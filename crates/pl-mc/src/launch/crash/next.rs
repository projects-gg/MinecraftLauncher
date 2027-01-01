//! The crash dialog's next step (CRASH-ENDS, TELEM-219): what its main button does, for every
//! crash. A fix the crash's own evidence found comes first (a mod's earlier version, the mod
//! check's repair, a mod to turn off, the player's JVM arguments, more or less memory, the right
//! Java), then what the crash's kind can change in the game's options (packs, mipmaps, the shader,
//! the view distance). From the second time in a row the same crash climbs a ladder: the game
//! files, the graphics driver, "Sorunlu Modu Bul", and at its end a line that says plainly what is
//! left. A step once taken is not offered again while the same crash keeps coming back: the
//! options it changed stay changed, and the crash's streak keeps the rest ([`CrashTried`]).
//!
//! A mod's crash ends in two (CRASH-2220): "Onarın" that ran and did not help gives way to "Bu
//! Modu Kapatın" for the same mod, and a mod only the crash's stack points at can go off from the
//! second time. What is safe, can be undone and is sure to be the answer the launcher does by
//! itself, once until a game works again ([`CrashStep::Cover`]).

use serde::{Deserialize, Serialize};

use super::{CrashAdvice, CrashKind};
use crate::instance::crash_options::{CrashOptions, OptionsFix};

/// What the crash dialog offers first.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, specta::Type)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum CrashStep {
    /// "Önceki Sürüme Dön": a mod the crash points at changed since the last game that worked.
    Rollback,
    /// "Onarın": the mod check's repair answers the crash.
    Repair,
    /// "Bu Modu Kapatın".
    TurnOff,
    /// The launcher answers the crash itself and starts the game again, saying so in one line.
    /// Only for a start, and once until a game works again; when it cannot, the dialog comes with
    /// what `by` stands for.
    Cover { by: CoverBy },
    /// "Argümanları Sıfırlayın": the player's own JVM arguments stopped the JVM.
    ResetArgs,
    /// "Belleği Artırın/Düşürün".
    Memory,
    /// "Kur ve Oyna": a Java crash on a Java of the player's choosing; the one that fits is set up.
    InstallJava,
    /// A change in the game's options: the player's packs off, the mipmaps off, the shader off, a
    /// shorter view distance. `count`: packs, mipmap levels, 1, the new distance.
    Options { fix: OptionsFix, count: u32 },
    /// "Dosyaları Onarın": the next start checks every game and Java file by its hash.
    Files,
    /// "Sorunlu Modu Bulun".
    Search,
    /// Nothing the launcher can change: playing again, and what is left to the player. `None` only
    /// the first time, when the crash's own words say what to do.
    PlayAgain { left: Option<CrashLeft> },
}

/// How the launcher answers a crash by itself ([`CrashStep::Cover`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub enum CoverBy {
    /// Starting again is enough: a crash of luck, or damaged game files the next start repairs.
    Again,
    /// The mod check's repair, when it only brings back what is missing or damaged.
    Repair,
    /// Forge's own loading screen off ([`OptionsFix::Splash`]).
    Splash,
}

/// What is left to the player when the launcher has nothing more to change.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub enum CrashLeft {
    /// Update the graphics driver (said once per streak).
    Driver,
    /// Update macOS, which brings the graphics drivers (said once per streak).
    MacUpdate,
    /// The computer's memory is short: other programs closed while playing.
    Memory,
    /// Too many mods for this computer (memory, textures): play with fewer.
    FewerMods,
    /// One of the player's own mods, which the search cannot judge (a crash in game): turn them
    /// off one by one.
    OwnMods,
    /// A program drawing over the game: close it.
    Programs,
    /// A security program: the launcher in its exceptions.
    Security,
    /// The sound device does not answer: unplug it, or pick another one.
    Sound,
    /// Nothing left the launcher can try: the troubleshooter's summary to support.
    Support,
}

/// Steps the crash's streak already took (`crash-streak.json`): none is offered again while the
/// same crash keeps coming back.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CrashTried {
    /// The game files were checked ("Dosyaları Onarın").
    #[serde(default)]
    pub files: bool,
    /// The dialog said to update the graphics driver (or macOS).
    #[serde(default)]
    pub driver: bool,
    /// "Sorunlu Modu Bul" reached its end.
    #[serde(default)]
    pub search: bool,
    /// "Onarın" ran for this crash.
    #[serde(default)]
    pub repair: bool,
    /// The launcher answered a crash by itself ([`CrashStep::Cover`]) and no game worked since.
    #[serde(default)]
    pub covered: bool,
}

/// What [`next_step`] decides from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StepFacts {
    pub kind: CrashKind,
    pub advice: Option<CrashAdvice>,
    /// The crash is near the graphics ([`super::CrashTrace::near_graphics`]).
    pub graphics: bool,
    /// ... in the shader mod's own drawing ([`super::CrashTrace::in_shaders`]).
    pub shaders: bool,
    /// A texture was asked for with more mipmap levels than it has room for
    /// ([`super::CrashTrace::mipmaps`]).
    pub mipmaps: bool,
    /// The game's own Java crash report (`java/…`): its resources may be in it.
    pub java_report: bool,
    /// The game's window had not shown: it failed while it opened.
    pub opening: bool,
    /// It came before the game got to play (it never left its loading).
    pub startup: bool,
    /// Times in a row (1 for a first one).
    pub repeated: u32,
    pub macos: bool,
    /// The instance runs a mod loader.
    pub modded: bool,
    /// The player has mods of their own (what "Sorunlu Modu Bul" looks through).
    pub own_mods: bool,
    /// "Sorunlu Modu Bul" is on (the signed config's `features.crashSearch`).
    pub search_on: bool,
    /// One-press fixes the crash's evidence found.
    pub rollback: bool,
    pub repair: bool,
    /// The repair only brings back what is missing or damaged: nothing of the player's changes.
    pub repair_sure: bool,
    /// The launch went on past the mod check's problems ("Yine de Başlatın"): the player left
    /// them as they are, so no repair comes unasked.
    pub issues_ignored: bool,
    pub turn_off: bool,
    /// Other mods need every mod the crash names ([`super::ModAnswer::turn_off_needed`]): none
    /// goes off.
    pub turn_off_needed: bool,
    /// A mod only the crash's stack points at can go off ([`super::ModAnswer::turn_off_weak`]).
    pub turn_off_weak: bool,
    /// Mostly a crash of luck, or one the next start repairs by itself.
    pub one_off: bool,
    /// Nothing says the game itself failed ([`super::CrashTrace::closed`]): the player may have
    /// closed it, so it does not start again by itself.
    pub closed: bool,
    pub reset_args: bool,
    /// More or less memory would help, and the computer allows it.
    pub memory: bool,
    /// The instance runs a Java of the player's choosing.
    pub custom_java: bool,
    pub options: CrashOptions,
    pub tried: CrashTried,
}

/// Crashes "Sorunlu Modu Bul" can answer, when they came before the game got to play: mods
/// stopping the game (an in-game crash would let every start "open" at the title screen).
pub fn search_answers(kind: CrashKind) -> bool {
    matches!(
        kind,
        CrashKind::ModError
            | CrashKind::ModCrash
            | CrashKind::Unknown
            | CrashKind::IncompatibleMods
            | CrashKind::MissingDependency
            | CrashKind::TexturesTooLarge
    )
}

/// Kinds whose crash a mod caused: the search comes before the game files.
fn mods_kind(kind: CrashKind) -> bool {
    matches!(
        kind,
        CrashKind::ModError
            | CrashKind::ModCrash
            | CrashKind::IncompatibleMods
            | CrashKind::MissingDependency
            | CrashKind::DuplicateMods
            | CrashKind::TexturesTooLarge
    )
}

/// Kinds a damaged game or Java file can be behind. Damaged files themselves are checked at the
/// next start without asking (CRASH-DIAG).
fn files_answer(kind: CrashKind) -> bool {
    matches!(
        kind,
        CrashKind::Unknown
            | CrashKind::GraphicsDriver
            | CrashKind::ModError
            | CrashKind::ModCrash
            | CrashKind::IncompatibleMods
            | CrashKind::MissingDependency
            | CrashKind::DuplicateMods
            | CrashKind::InvalidJvmArgument
            | CrashKind::JavaTooOld
            | CrashKind::JavaTooNew
            | CrashKind::AccessDenied
            | CrashKind::NoOutput
    )
}

/// The crash's first words already said to update the graphics driver (or macOS).
fn said_driver(f: &StepFacts) -> bool {
    f.tried.driver
        || f.kind == CrashKind::GraphicsDriver
        || matches!(
            f.advice,
            Some(
                CrashAdvice::DriverCrash
                    | CrashAdvice::MacDriverCrash
                    | CrashAdvice::MacGraphics
                    | CrashAdvice::DriverOrOverlay
            )
        )
}

fn driver_left(f: &StepFacts) -> CrashLeft {
    if f.macos {
        CrashLeft::MacUpdate
    } else {
        CrashLeft::Driver
    }
}

/// What the game loads that a crash of this kind can lighten, in order.
fn lighter(f: &StepFacts, again: bool) -> &'static [OptionsFix] {
    use OptionsFix::{Mipmaps, Packs, Shader, SoundDevice, Splash, ViewDistance};
    match f.kind {
        // The crash's own words: fewer mipmap levels, else the pack whose textures are that small.
        _ if f.mipmaps => &[Mipmaps, Packs],
        // Memory the computer cannot give more of: the game loads less. The view distance only
        // counts in a world.
        CrashKind::OutOfMemory if f.startup => &[Packs, Shader],
        CrashKind::OutOfMemory => &[Packs, Shader, ViewDistance],
        // The computer ran out of memory while the game played (the JVM's own allocations): a
        // smaller heap would only trade it for the game's (TELEM-219: the same 8 GB computer went
        // back and forth).
        CrashKind::MemoryReserve if !f.opening => &[Packs, Shader, ViewDistance],
        CrashKind::TexturesTooLarge => &[Packs, Mipmaps],
        // The sound device, not what the game draws: back to the system's own.
        CrashKind::NotResponding if f.advice == Some(CrashAdvice::SoundDevice) => &[SoundDevice],
        CrashKind::Unknown if f.advice == Some(CrashAdvice::Sound) => &[SoundDevice],
        CrashKind::Unknown if f.advice == Some(CrashAdvice::MacWindow) => &[Splash],
        CrashKind::NotResponding if again => &[Packs, Shader, ViewDistance],
        CrashKind::NotResponding => &[Shader, ViewDistance],
        // The driver failed on the shader mod's own work: without the shader pack there is none
        // (TELEM-2224: Intel's compiler on Iris' programs). The player's packs come after it.
        CrashKind::GraphicsDriver if f.shaders && !again => &[Shader],
        CrashKind::GraphicsDriver if f.shaders && !f.opening => &[Shader, Packs, ViewDistance],
        CrashKind::GraphicsDriver if f.shaders => &[Shader, Packs],
        CrashKind::GraphicsDriver if again && !f.opening => &[Packs, Shader, ViewDistance],
        // A crash in the game's own Java code or near the graphics that keeps coming back: the
        // player's packs (a reload that failed on them is the most common one, CRASH-JAVA).
        CrashKind::Unknown
        | CrashKind::ModCrash
        | CrashKind::ModError
        | CrashKind::GraphicsDriver
            if again && (f.java_report || f.graphics) =>
        {
            &[Packs]
        }
        _ => &[],
    }
}

/// The first time, with nothing to change: what is left when the crash is sure to come back,
/// else nothing (its own words say what to do, and playing again may well work).
fn first_left(f: &StepFacts) -> Option<CrashLeft> {
    match f.kind {
        CrashKind::TexturesTooLarge if f.modded => Some(CrashLeft::FewerMods),
        // No mods and no packs: a graphics card that reports a small texture size.
        CrashKind::TexturesTooLarge => Some(driver_left(f)),
        CrashKind::OutOfMemory | CrashKind::MemoryReserve => Some(memory_left(f)),
        _ => None,
    }
}

fn memory_left(f: &StepFacts) -> CrashLeft {
    if f.modded && !f.opening {
        CrashLeft::FewerMods
    } else {
        CrashLeft::Memory
    }
}

/// The end of the ladder: what is left to the player.
fn last_left(f: &StepFacts) -> CrashLeft {
    match f.kind {
        CrashKind::OutOfMemory | CrashKind::MemoryReserve => memory_left(f),
        CrashKind::NotResponding if f.advice == Some(CrashAdvice::FreezeMemory) => {
            CrashLeft::Memory
        }
        CrashKind::TexturesTooLarge if f.modded => CrashLeft::FewerMods,
        CrashKind::OtherProgram if f.advice == Some(CrashAdvice::SecurityProgram) => {
            CrashLeft::Security
        }
        CrashKind::OtherProgram => CrashLeft::Programs,
        CrashKind::AccessDenied | CrashKind::NoOutput | CrashKind::CorruptedFiles => {
            CrashLeft::Security
        }
        CrashKind::Unknown
        | CrashKind::ModCrash
        | CrashKind::ModError
        | CrashKind::IncompatibleMods
        | CrashKind::MissingDependency
        | CrashKind::DuplicateMods
            if f.own_mods && !f.tried.search =>
        {
            CrashLeft::OwnMods
        }
        _ => CrashLeft::Support,
    }
}

/// The dialog's next step for the crash (see the module).
pub fn next_step(f: &StepFacts) -> CrashStep {
    let step = dialog_step(f);
    if !f.startup || f.closed || f.tried.covered {
        return step;
    }
    match step {
        CrashStep::Repair if f.repair_sure && !f.issues_ignored => CrashStep::Cover {
            by: CoverBy::Repair,
        },
        CrashStep::Options {
            fix: OptionsFix::Splash,
            ..
        } => CrashStep::Cover {
            by: CoverBy::Splash,
        },
        CrashStep::PlayAgain { left: None } if f.one_off => CrashStep::Cover { by: CoverBy::Again },
        step => step,
    }
}

/// A start that failed without a word and has only another try to offer: the next start checks the
/// game files on its way, so the same crash again goes straight on to the mods.
pub fn checks_files_too(f: &StepFacts, step: CrashStep) -> bool {
    f.startup
        && !f.tried.files
        && files_answer(f.kind)
        && f.advice != Some(CrashAdvice::MacWindow)
        && step == CrashStep::PlayAgain { left: None }
}

/// How many times in a row the dialog offers another try for a crash of luck before it sends the
/// player to support.
const LUCK_TRIES: u32 = 4;

/// The step the dialog offers.
fn dialog_step(f: &StepFacts) -> CrashStep {
    let again = f.repeated >= 2;
    if f.rollback {
        return CrashStep::Rollback;
    }
    // A repair that ran and did not end the crash has nothing more to give (Modrinth has no newer
    // version, or that one crashes too): the mod goes off.
    if f.repair && !(again && f.tried.repair) {
        return CrashStep::Repair;
    }
    // Never a mod others need: alone off, it would stop the game for good.
    if !f.turn_off_needed && (f.turn_off || (again && f.turn_off_weak)) {
        return CrashStep::TurnOff;
    }
    if f.reset_args {
        return CrashStep::ResetArgs;
    }
    if f.memory {
        return CrashStep::Memory;
    }
    if f.custom_java && matches!(f.kind, CrashKind::JavaTooOld | CrashKind::JavaTooNew) {
        return CrashStep::InstallJava;
    }
    if let Some(offer) = lighter(f, again)
        .iter()
        .find_map(|&fix| f.options.offer(fix))
    {
        return CrashStep::Options {
            fix: offer.fix,
            count: offer.count,
        };
    }
    if !again {
        return CrashStep::PlayAgain {
            left: first_left(f),
        };
    }
    // Neither files, drivers nor mods are behind these two: another try, and the sound device.
    match f.advice {
        Some(CrashAdvice::MacWindow) if f.repeated < LUCK_TRIES => {
            return CrashStep::PlayAgain { left: None };
        }
        Some(CrashAdvice::SoundDevice | CrashAdvice::Sound) if f.repeated == 2 => {
            return CrashStep::PlayAgain {
                left: Some(CrashLeft::Sound),
            };
        }
        Some(CrashAdvice::MacWindow | CrashAdvice::SoundDevice) => {
            return CrashStep::PlayAgain {
                left: Some(CrashLeft::Support),
            };
        }
        _ => {}
    }
    // The same crash again, and nothing above answers it.
    let files = !f.tried.files && files_answer(f.kind);
    // A freeze, or textures past what the graphics card says it can hold, may be the driver's.
    let driver = (f.graphics
        || matches!(
            f.kind,
            CrashKind::NotResponding | CrashKind::TexturesTooLarge
        ))
        && !said_driver(f);
    let mods_first = mods_kind(f.kind);
    let search =
        f.search_on && f.own_mods && f.startup && !f.tried.search && search_answers(f.kind);
    if mods_first && search {
        return CrashStep::Search;
    }
    if files {
        return CrashStep::Files;
    }
    if driver {
        return CrashStep::PlayAgain {
            left: Some(driver_left(f)),
        };
    }
    if search {
        return CrashStep::Search;
    }
    CrashStep::PlayAgain {
        left: Some(last_left(f)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    use CrashKind as K;
    use OptionsFix::{Mipmaps, Packs, Shader, SoundDevice, Splash, ViewDistance};

    const ALL_KINDS: [CrashKind; 18] = [
        K::MemoryReserve,
        K::OutOfMemory,
        K::InvalidJvmArgument,
        K::JavaTooOld,
        K::JavaTooNew,
        K::GraphicsDriver,
        K::IncompatibleMods,
        K::MissingDependency,
        K::DuplicateMods,
        K::ModError,
        K::CorruptedFiles,
        K::AccessDenied,
        K::NoOutput,
        K::NotResponding,
        K::OtherProgram,
        K::ModCrash,
        K::Unknown,
        K::TexturesTooLarge,
    ];

    /// Where a crash of each kind usually happens: before the game got to play, or in it.
    fn startup_kind(kind: CrashKind) -> bool {
        !matches!(
            kind,
            K::OutOfMemory | K::NotResponding | K::OtherProgram | K::ModCrash | K::Unknown
        )
    }

    /// A crash as it reaches the dialog the first time on a typical computer: one resource pack of
    /// the player's, mipmaps at 4, view distance 12; a modded instance has mods of the player's
    /// and Iris with a shader on. Nothing else the crash's evidence would offer.
    fn cell(kind: CrashKind, modded: bool, macos: bool) -> StepFacts {
        let startup = startup_kind(kind);
        StepFacts {
            kind,
            advice: None,
            graphics: false,
            shaders: false,
            mipmaps: false,
            java_report: !startup,
            opening: startup,
            startup,
            repeated: 1,
            macos,
            modded,
            own_mods: modded,
            search_on: true,
            rollback: false,
            repair: false,
            repair_sure: false,
            issues_ignored: false,
            turn_off: false,
            turn_off_needed: false,
            turn_off_weak: false,
            one_off: false,
            closed: false,
            reset_args: false,
            memory: false,
            custom_java: false,
            options: CrashOptions {
                packs: 1,
                mipmaps: 4,
                view: 12,
                shader: modded,
                ..CrashOptions::default()
            },
            tried: CrashTried::default(),
        }
    }

    /// The player takes `step`; the next crash is the same one again.
    fn take(f: &mut StepFacts, step: CrashStep) {
        match step {
            CrashStep::Rollback => f.rollback = false,
            CrashStep::Repair => f.tried.repair = true,
            CrashStep::TurnOff => (f.turn_off, f.turn_off_weak) = (false, false),
            CrashStep::Cover { .. } => f.tried.covered = true,
            CrashStep::ResetArgs => f.reset_args = false,
            CrashStep::Memory => f.memory = false,
            CrashStep::InstallJava => f.custom_java = false,
            CrashStep::Options { fix, count } => match fix {
                Packs => f.options.packs = 0,
                Mipmaps => f.options.mipmaps = 0,
                Shader => f.options.shader = false,
                ViewDistance => f.options.view = count,
                SoundDevice => f.options.sound = false,
                Splash => f.options.splash = false,
            },
            CrashStep::Files => f.tried.files = true,
            CrashStep::Search => f.tried.search = true,
            CrashStep::PlayAgain {
                left: Some(CrashLeft::Driver | CrashLeft::MacUpdate),
            } => f.tried.driver = true,
            CrashStep::PlayAgain { .. } => {}
        }
        f.repeated += 1;
    }

    /// The steps from the first crash until the dialog has nothing left to change.
    fn walk(mut f: StepFacts) -> Vec<CrashStep> {
        let mut steps = Vec::new();
        loop {
            let step = next_step(&f);
            steps.push(step);
            let end = matches!(step, CrashStep::PlayAgain { left: Some(left) } if !matches!(left, CrashLeft::Driver | CrashLeft::MacUpdate));
            assert!(steps.len() <= 12, "no end for {:?}: {steps:?}", f.kind);
            if end {
                return steps;
            }
            take(&mut f, step);
        }
    }

    fn options(fix: OptionsFix, count: u32) -> CrashStep {
        CrashStep::Options { fix, count }
    }

    fn again(left: Option<CrashLeft>) -> CrashStep {
        CrashStep::PlayAgain { left }
    }

    #[test]
    fn every_cell_ends_with_a_step_or_what_is_left() {
        // Every kind, the first time and in a row, with and without mods, on Windows and macOS,
        // before and in the game, with and without anything to lighten.
        for kind in ALL_KINDS {
            for modded in [false, true] {
                for macos in [false, true] {
                    for startup in [false, true] {
                        for light in [false, true] {
                            let mut f = cell(kind, modded, macos);
                            f.startup = startup;
                            f.opening = startup;
                            if light {
                                f.options = CrashOptions {
                                    view: 6,
                                    ..CrashOptions::default()
                                };
                            }
                            let steps = walk(f);
                            // Only a first crash may end on "Tekrar Oynayın" alone; a step once
                            // taken never comes again.
                            for (at, step) in steps.iter().enumerate() {
                                if at > 0 {
                                    assert_ne!(*step, again(None), "{kind:?} {steps:?}");
                                }
                                assert!(
                                    !steps[..at].contains(step),
                                    "{kind:?} repeats {step:?}: {steps:?}"
                                );
                            }
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn each_kind_walks_its_own_way() {
        use CrashLeft::*;
        use CrashStep::{Files, Search};
        let windows = |kind, modded| walk(cell(kind, modded, false));
        let packs = options(Packs, 1);
        let shader = options(Shader, 1);
        let view8 = options(ViewDistance, 8);
        let view6 = options(ViewDistance, 6);
        let mipmaps = options(Mipmaps, 4);

        // Memory the computer cannot give more of (TELEM-219): lighter until only fewer mods or
        // other programs are left.
        assert_eq!(
            windows(K::OutOfMemory, true),
            [packs, shader, view8, view6, again(Some(FewerMods))]
        );
        assert_eq!(
            windows(K::OutOfMemory, false),
            [packs, view8, view6, again(Some(Memory))]
        );
        // On the loading screen the view distance does not count yet.
        let mut loading = cell(K::OutOfMemory, true, false);
        loading.startup = true;
        assert_eq!(walk(loading), [packs, shader, again(Some(FewerMods))]);
        // While the computer can spare more, memory first.
        let mut spare = cell(K::OutOfMemory, false, false);
        spare.memory = true;
        assert_eq!(walk(spare)[0], CrashStep::Memory);
        // A heap the JVM could not reserve: only a smaller one, else other programs closed.
        let mut reserve = cell(K::MemoryReserve, true, false);
        reserve.memory = true;
        assert_eq!(walk(reserve), [CrashStep::Memory, again(Some(Memory))]);
        // The computer ran out while the game played: lighter, never a smaller heap that would
        // run out of its own.
        let mut native = cell(K::MemoryReserve, true, false);
        (native.opening, native.startup) = (false, false);
        assert_eq!(
            walk(native),
            [packs, shader, view8, view6, again(Some(FewerMods))]
        );

        // Textures that do not fit: the packs, the mipmaps, then the search over the player's
        // mods, then fewer mods; without mods, the graphics card's driver.
        assert_eq!(
            windows(K::TexturesTooLarge, true),
            [
                packs,
                mipmaps,
                Search,
                again(Some(Driver)),
                again(Some(FewerMods))
            ]
        );
        assert_eq!(
            windows(K::TexturesTooLarge, false),
            [packs, mipmaps, again(Some(Driver)), again(Some(Support))]
        );

        // An unexplained crash in the game: playing again, then the packs, the files, and what is
        // left (the player's own mods, which the search cannot judge in game).
        assert_eq!(
            windows(K::Unknown, true),
            [again(None), packs, Files, again(Some(OwnMods))]
        );
        assert_eq!(
            windows(K::Unknown, false),
            [again(None), packs, Files, again(Some(Support))]
        );
        // ... before the game got to play: the search after the files.
        let mut opening = cell(K::Unknown, true, false);
        (opening.startup, opening.opening, opening.java_report) = (true, true, false);
        assert_eq!(
            walk(opening),
            [again(None), Files, Search, again(Some(Support))]
        );
        // ... near the graphics: the driver after the files (macOS: its update).
        let mut graphics = cell(K::Unknown, false, false);
        (graphics.graphics, graphics.java_report) = (true, false);
        assert_eq!(
            walk(graphics),
            [
                again(None),
                packs,
                Files,
                again(Some(Driver)),
                again(Some(Support))
            ]
        );
        graphics.macos = true;
        assert_eq!(walk(graphics)[3], again(Some(MacUpdate)));
        // A native crash of the JVM: the packs have nothing to do with it.
        let mut jvm = cell(K::Unknown, false, false);
        jvm.java_report = false;
        assert_eq!(walk(jvm), [again(None), Files, again(Some(Support))]);

        // The graphics driver: its update said first; in the game then lighter graphics.
        let mut driver = cell(K::GraphicsDriver, true, false);
        (driver.startup, driver.opening) = (false, false);
        driver.advice = Some(CrashAdvice::DriverCrash);
        assert_eq!(
            walk(driver),
            [
                again(None),
                packs,
                shader,
                view8,
                view6,
                Files,
                again(Some(Support))
            ]
        );
        // A window the driver refused: the files, then support.
        assert_eq!(
            windows(K::GraphicsDriver, false),
            [again(None), Files, again(Some(Support))]
        );

        // A freeze: lighter graphics at once, then the driver, then what is left.
        assert_eq!(
            windows(K::NotResponding, true),
            [
                shader,
                packs,
                view8,
                view6,
                again(Some(Driver)),
                again(Some(Support))
            ]
        );
        let mut short = cell(K::NotResponding, false, false);
        short.advice = Some(CrashAdvice::FreezeMemory);
        assert_eq!(
            walk(short),
            [
                view8,
                packs,
                view6,
                again(Some(Driver)),
                again(Some(Memory))
            ]
        );

        // Mods that stop the game: the search over the player's own mods before the files.
        for kind in [K::ModError, K::IncompatibleMods, K::MissingDependency] {
            assert_eq!(
                windows(kind, true),
                [again(None), Search, Files, again(Some(Support))],
                "{kind:?}"
            );
        }
        assert_eq!(
            windows(K::DuplicateMods, true),
            [again(None), Files, again(Some(OwnMods))]
        );
        // A mod that crashed the game in a world: the packs, the files, the player's own mods.
        assert_eq!(
            windows(K::ModCrash, true),
            [again(None), packs, Files, again(Some(OwnMods))]
        );

        // Java and its options: the right Java for a custom one, else the files, then support.
        for kind in [K::JavaTooOld, K::JavaTooNew, K::InvalidJvmArgument] {
            assert_eq!(
                windows(kind, false),
                [again(None), Files, again(Some(Support))],
                "{kind:?}"
            );
        }
        let mut custom = cell(K::JavaTooOld, false, false);
        custom.custom_java = true;
        assert_eq!(walk(custom)[0], CrashStep::InstallJava);
        let mut args = cell(K::InvalidJvmArgument, false, false);
        args.reset_args = true;
        assert_eq!(walk(args)[0], CrashStep::ResetArgs);

        // Outside the launcher: security software and programs over the game.
        for kind in [K::AccessDenied, K::NoOutput] {
            assert_eq!(
                windows(kind, false),
                [again(None), Files, again(Some(Security))],
                "{kind:?}"
            );
        }
        // Damaged files are checked at the next start without asking.
        assert_eq!(
            windows(K::CorruptedFiles, false),
            [again(None), again(Some(Security))]
        );
        assert_eq!(
            windows(K::OtherProgram, false),
            [again(None), again(Some(Programs))]
        );
        let mut security = cell(K::OtherProgram, false, false);
        security.advice = Some(CrashAdvice::SecurityProgram);
        assert_eq!(walk(security), [again(None), again(Some(Security))]);
    }

    #[test]
    fn the_crashs_own_fixes_come_first() {
        let mut f = cell(K::ModCrash, true, false);
        (f.rollback, f.repair, f.turn_off) = (true, true, true);
        assert_eq!(next_step(&f), CrashStep::Rollback);
        f.rollback = false;
        assert_eq!(next_step(&f), CrashStep::Repair);
        f.repair = false;
        assert_eq!(next_step(&f), CrashStep::TurnOff);
        f.turn_off = false;
        f.repeated = 2;
        assert_eq!(next_step(&f), options(Packs, 1));
    }

    #[test]
    fn a_finished_search_or_a_check_is_not_offered_again() {
        let mut f = cell(K::ModError, true, false);
        f.repeated = 3;
        f.tried.search = true;
        assert_eq!(next_step(&f), CrashStep::Files);
        f.tried.files = true;
        // The search ran and found nothing: support, not the player's mods again.
        assert_eq!(next_step(&f), again(Some(CrashLeft::Support)));
        // Off in the signed config, or no mods of the player's: no search.
        let mut off = cell(K::ModError, true, false);
        (off.repeated, off.search_on) = (2, false);
        assert_eq!(next_step(&off), CrashStep::Files);
    }

    /// "Onarın" that ran and did not end the crash gives way to turning the mod off: the same mod's
    /// crash ends in two (it used to offer the repair for ever).
    #[test]
    fn a_repair_that_did_not_help_gives_way_to_turning_the_mod_off() {
        let mut f = StepFacts {
            repair: true,
            turn_off: true,
            ..cell(K::ModError, true, false)
        };
        assert_eq!(next_step(&f), CrashStep::Repair);
        // The player closed the dialog and played again: the repair still waits.
        f.repeated = 2;
        assert_eq!(next_step(&f), CrashStep::Repair);
        f.tried.repair = true;
        assert_eq!(next_step(&f), CrashStep::TurnOff);
        // With no mod to turn off the search answers.
        f.turn_off = false;
        assert_eq!(next_step(&f), CrashStep::Search);
    }

    /// The driver failed on the shader mod's own work: its pack goes first, already the first time
    /// (TELEM-2224).
    #[test]
    fn a_driver_that_fails_on_the_shaders_gets_none() {
        let mut f = cell(K::GraphicsDriver, true, false);
        (f.startup, f.opening, f.shaders) = (false, false, true);
        let steps = walk(f);
        assert_eq!(steps[..2], [options(Shader, 1), options(Packs, 1)]);
        // Before the window opened as well, and with no shader pack on as any other driver crash.
        (f.startup, f.opening) = (true, true);
        assert_eq!(next_step(&f), options(Shader, 1));
        f.options.shader = false;
        assert_eq!(next_step(&f), again(None));
    }

    /// The game says it itself: more mipmap levels than the texture has room for.
    #[test]
    fn too_many_mipmap_levels_go_first() {
        let mut f = cell(K::Unknown, true, false);
        f.mipmaps = true;
        let steps = walk(f);
        assert_eq!(steps[..2], [options(Mipmaps, 4), options(Packs, 1)]);
        f.options.mipmaps = 0;
        assert_eq!(next_step(&f), options(Packs, 1));
    }

    /// A freeze inside one mod's own code, twice in a row: that mod goes off before the graphics
    /// are made lighter for nothing.
    #[test]
    fn a_freeze_that_comes_back_in_one_mod_turns_it_off() {
        let mut f = StepFacts {
            turn_off_weak: true,
            ..cell(K::NotResponding, true, false)
        };
        assert_eq!(next_step(&f), options(Shader, 1));
        f.repeated = 2;
        assert_eq!(next_step(&f), CrashStep::TurnOff);
    }

    #[test]
    fn a_mod_only_the_stack_points_at_goes_off_from_the_second_time() {
        let mut f = StepFacts {
            turn_off_weak: true,
            ..cell(K::ModCrash, true, false)
        };
        assert_eq!(next_step(&f), CrashStep::PlayAgain { left: None });
        f.repeated = 2;
        assert_eq!(next_step(&f), CrashStep::TurnOff);
    }

    /// A mod other mods need never goes off: the next step comes, also in game and once the search
    /// ended, where nothing takes them along.
    #[test]
    fn a_mod_others_need_never_goes_off() {
        let start = StepFacts {
            turn_off: true,
            turn_off_needed: true,
            turn_off_weak: true,
            startup: true,
            ..cell(K::ModError, true, false)
        };
        let in_game = StepFacts {
            startup: false,
            java_report: false,
            ..cell(K::ModCrash, true, false)
        };
        let in_game = StepFacts {
            turn_off: true,
            turn_off_needed: true,
            turn_off_weak: true,
            ..in_game
        };
        assert_eq!(
            walk(start),
            [
                CrashStep::PlayAgain { left: None },
                CrashStep::Search,
                CrashStep::Files,
                CrashStep::PlayAgain {
                    left: Some(CrashLeft::Support)
                },
            ]
        );
        let ended = StepFacts {
            repeated: 2,
            tried: CrashTried {
                search: true,
                ..CrashTried::default()
            },
            ..start
        };
        assert_eq!(next_step(&ended), CrashStep::Files);
        assert_eq!(
            walk(in_game),
            [
                CrashStep::PlayAgain { left: None },
                CrashStep::Files,
                CrashStep::PlayAgain {
                    left: Some(CrashLeft::OwnMods)
                },
            ]
        );
    }

    /// The launcher answers a start by itself once, only with what is sure and changes nothing the
    /// player chose, and never a crash in game.
    #[test]
    fn the_launcher_covers_a_start_once() {
        let mut f = StepFacts {
            repair: true,
            repair_sure: true,
            turn_off: true,
            ..cell(K::MissingDependency, true, false)
        };
        let repair = CrashStep::Cover {
            by: CoverBy::Repair,
        };
        assert_eq!(next_step(&f), repair);
        f.repair_sure = false;
        assert_eq!(next_step(&f), CrashStep::Repair);
        f.repair_sure = true;
        // "Yine de Başlatın": the player left the mods as they are.
        f.issues_ignored = true;
        assert_eq!(next_step(&f), CrashStep::Repair);
        f.issues_ignored = false;
        // Nothing says the game failed: the player may have closed it.
        f.closed = true;
        assert_eq!(next_step(&f), CrashStep::Repair);
        f.closed = false;
        f.startup = false;
        assert_eq!(next_step(&f), CrashStep::Repair);
        f.startup = true;
        f.tried.covered = true;
        assert_eq!(next_step(&f), CrashStep::Repair);

        let mut luck = StepFacts {
            advice: Some(CrashAdvice::MacWindow),
            one_off: true,
            ..cell(K::Unknown, true, true)
        };
        luck.startup = true;
        assert_eq!(next_step(&luck), CrashStep::Cover { by: CoverBy::Again });
        luck.options.splash = true;
        assert_eq!(
            next_step(&luck),
            CrashStep::Cover {
                by: CoverBy::Splash
            }
        );
        // Covered already: the dialog says it, and offers the same change.
        luck.tried.covered = true;
        assert_eq!(
            next_step(&luck),
            CrashStep::Options {
                fix: Splash,
                count: 1
            }
        );
        luck.options.splash = false;
        luck.repeated = 3;
        assert_eq!(next_step(&luck), CrashStep::PlayAgain { left: None });
        luck.repeated = 4;
        assert_eq!(
            next_step(&luck),
            CrashStep::PlayAgain {
                left: Some(CrashLeft::Support)
            }
        );
    }

    #[test]
    fn a_sound_device_that_does_not_answer_is_not_the_graphics() {
        let mut f = StepFacts {
            advice: Some(CrashAdvice::SoundDevice),
            ..cell(K::NotResponding, true, false)
        };
        f.options.sound = true;
        assert_eq!(
            next_step(&f),
            CrashStep::Options {
                fix: SoundDevice,
                count: 1
            }
        );
        f.options.sound = false;
        assert_eq!(next_step(&f), CrashStep::PlayAgain { left: None });
        f.repeated = 2;
        assert_eq!(
            next_step(&f),
            CrashStep::PlayAgain {
                left: Some(CrashLeft::Sound)
            }
        );
    }

    #[test]
    fn a_silent_start_checks_the_files_on_its_way() {
        let mut f = cell(K::Unknown, true, false);
        let again = CrashStep::PlayAgain { left: None };
        assert!(!checks_files_too(&f, next_step(&f)), "a crash in game");
        f.startup = true;
        f.java_report = false;
        assert_eq!(next_step(&f), again);
        assert!(checks_files_too(&f, again));
        // The same crash again goes on to the mods.
        f.tried.files = true;
        f.repeated = 2;
        assert_eq!(next_step(&f), CrashStep::Search);
        assert!(!checks_files_too(&f, again));
    }
}
