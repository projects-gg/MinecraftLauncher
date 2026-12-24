//! A crash over a class that is not there: which library mod has it, so the dialog can install it
//! (or update an installed one that lacks it), and the ways old Forge versions report such a crash.
//!
//! - Minecraft 1.12.2 and older run through LaunchWrapper, whose class loader throws a bare
//!   `NullPointerException` of its own under the `ClassNotFoundException` that says what was missing
//!   ([`loader_echo`]), and which only logs "Unable to launch" with the failure's stack when a
//!   core mod stops the start ([`wrapper_failure`]).
//! - FML's crash reports list every mod with the states it went through; the one with an `E`
//!   failed ([`errored_mods`]).

use std::sync::LazyLock;

use regex::Regex;

use super::{CrashDiagnosis, CrashKind, CrashSuspect, SuspectReason, trace};
use crate::loaders::LoaderKind;
use crate::mods::check::CheckEnvironment;
use crate::mods::repair::display_name_for_id;
use crate::mods::scan::{ModSnapshot, ScannedJar};

/// The loaders a library is a mod of.
#[derive(Clone, Copy, PartialEq, Eq)]
enum On {
    Any,
    /// Fabric and Quilt.
    Fabric,
    /// Forge and NeoForge.
    Forge,
}

impl On {
    fn runs_on(self, loader: LoaderKind) -> bool {
        match self {
            Self::Any => loader != LoaderKind::Vanilla,
            Self::Fabric => matches!(loader, LoaderKind::Fabric | LoaderKind::Quilt),
            Self::Forge => matches!(loader, LoaderKind::Forge | LoaderKind::NeoForge),
        }
    }
}

/// Library mods many mods need, all on Modrinth: how their classes start, and their mod id.
const LIBRARIES: &[(&str, &str, On)] = &[
    ("net.fabricmc.fabric.", "fabric-api", On::Fabric),
    (
        "net.fabricmc.language.kotlin.",
        "fabric-language-kotlin",
        On::Fabric,
    ),
    ("kotlin.", "fabric-language-kotlin", On::Fabric),
    ("kotlinx.", "fabric-language-kotlin", On::Fabric),
    ("kotlin.", "kotlinforforge", On::Forge),
    ("kotlinx.", "kotlinforforge", On::Forge),
    ("thedarkcolour.kotlinforforge.", "kotlinforforge", On::Forge),
    ("me.shedaniel.clothconfig2.", "cloth-config", On::Any),
    ("me.shedaniel.autoconfig.", "cloth-config", On::Any),
    ("dev.architectury.", "architectury", On::Any),
    ("software.bernie.geckolib.", "geckolib", On::Any),
    ("dev.isxander.yacl3.", "yet_another_config_lib_v3", On::Any),
    ("com.terraformersmc.modmenu.", "modmenu", On::Fabric),
    ("dev.emi.trinkets.", "trinkets", On::Fabric),
    ("org.ladysnake.cca.", "cardinal-components-base", On::Fabric),
    (
        "dev.onyxstudios.cca.",
        "cardinal-components-base",
        On::Fabric,
    ),
    ("eu.pb4.placeholders.", "placeholder-api", On::Fabric),
    ("io.wispforest.owo.", "owo", On::Any),
    ("fi.dy.masa.malilib.", "malilib", On::Any),
    ("eu.midnightdust.", "midnightlib", On::Any),
    ("net.blay09.mods.balm.", "balm", On::Any),
    ("com.natamus.collective.", "collective", On::Any),
    ("fuzs.puzzleslib.", "puzzleslib", On::Any),
    ("fuzs.forgeconfigapiport.", "forgeconfigapiport", On::Fabric),
    ("team.creative.creativecore.", "creativecore", On::Any),
    (
        "com.teamresourceful.resourcefullib.",
        "resourcefullib",
        On::Any,
    ),
    ("top.theillusivec4.curios.", "curios", On::Forge),
    ("net.mehvahdjukaar.moonlight.", "moonlight", On::Any),
    ("terrablender.", "terrablender", On::Any),
    ("net.darkhax.bookshelf.", "bookshelf", On::Any),
    ("com.anthonyhilyard.iceberg.", "iceberg", On::Any),
    (
        "com.supermartijn642.core.",
        "supermartijn642corelib",
        On::Any,
    ),
];

/// The mod id is one of [`LIBRARIES`].
pub(crate) fn is_library(mod_id: &str) -> bool {
    LIBRARIES.iter().any(|(_, id, _)| *id == mod_id)
}

/// The library mod a class belongs to, on this loader.
fn library_of(class: &str, loader: LoaderKind) -> Option<&'static str> {
    LIBRARIES
        .iter()
        .find(|(prefix, _, on)| class.starts_with(prefix) && on.runs_on(loader))
        .map(|(_, id, _)| *id)
}

static NOT_FOUND: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"(?m)^\s*(?:Caused by: )?java\.lang\.(?:ClassNotFoundException|NoClassDefFoundError): ([\w$./]+)[ \t]*\r?$",
    )
    .expect("valid regex")
});

/// The class the crash's own stack says was not there: the innermost one (`None` for "Could not
/// initialize class X", which was there and failed).
fn missing_class(stack: &str) -> Option<String> {
    let found = NOT_FOUND.captures_iter(stack).last()?;
    let class = found[1].replace('/', ".");
    (class.contains('.') && class.len() <= 200).then_some(class)
}

/// A row of [`LIBRARIES`]: all the diagnosis keeps of a class that was not there.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MissingLibrary(u8);

impl MissingLibrary {
    fn on(self, loader: LoaderKind) -> Option<&'static str> {
        let (prefix, ..) = LIBRARIES.get(usize::from(self.0))?;
        library_of(prefix, loader)
    }
}

/// The library whose class the crash's own stack says was not there ([`missing_class`]).
pub(super) fn missing_library(stack: &str) -> Option<MissingLibrary> {
    let class = missing_class(stack)?;
    let row = LIBRARIES
        .iter()
        .position(|(prefix, ..)| class.starts_with(prefix))?;
    u8::try_from(row).ok().map(MissingLibrary)
}

const NULL_POINTER: &str = "java.lang.NullPointerException";
const NOT_FOUND_CLASS: &str = "java.lang.ClassNotFoundException";

/// LaunchWrapper's class loader looks a class up in a jar it did not find and throws a
/// `NullPointerException`, which it hangs under its `ClassNotFoundException`: that one is the failure.
/// `after`: the stack below the root exception's line.
pub(super) fn loader_echo(root: &str, after: &str, stack: &str) -> Option<&'static str> {
    let first = after.lines().find(|line| !line.trim().is_empty())?;
    (root == NULL_POINTER
        && first
            .trim_start()
            .starts_with("at net.minecraft.launchwrapper.LaunchClassLoader.")
        && stack.contains(NOT_FOUND_CLASS))
    .then_some(NOT_FOUND_CLASS)
}

/// What LaunchWrapper printed when it could not start the game (a core mod or a tweaker failed):
/// the failure's stack.
pub(super) fn wrapper_failure(output: &str) -> Option<&str> {
    const SAID: &str = "[LaunchWrapper]: Unable to launch";
    let at = output.find(SAID)?;
    Some(&output[at + SAID.len()..])
}

static ERRORED_ROW: LazyLock<Regex> = LazyLock::new(|| {
    // 1.12: `| UCHE | foo | 1.0 | foo-1.0.jar | None |`.
    Regex::new(
        r"(?m)^\s*\|\s*[ULCHIJAD]*E\s*\|\s*([\w.\-]+)\s*\|\s*([^|\r\n]*?)\s*\|\s*([^|\r\n]+?)\s*\|",
    )
    .expect("valid regex")
});
static ERRORED_LINE: LazyLock<Regex> = LazyLock::new(|| {
    // 1.7 to 1.11: `UCHE\tfoo{1.0} [Foo Mod] (foo-1.0.jar)`.
    Regex::new(
        r"(?m)^\s*[ULCHIJAD]*E\s+([\w.\-]+)\{([^}\r\n]*)\}\s+\[([^\]\r\n]*)\]\s+\(([^)\r\n]+)\)",
    )
    .expect("valid regex")
});

/// The mods FML's crash report marks as failed in its list of mods.
pub(super) fn errored_mods(text: &str) -> Vec<CrashSuspect> {
    let suspect = |id: &str, name: Option<&str>, version: &str, file: &str| {
        let mut suspect = CrashSuspect::new(SuspectReason::LoadingFailed)
            .id(id)
            .named(name)
            .version(Some(version));
        suspect.file = file
            .to_ascii_lowercase()
            .ends_with(".jar")
            .then(|| super::file_name_of(file));
        suspect
    };
    // The list's own header: other tables of a log are not it.
    if !text.contains("Forge Mod Loader") && !text.contains("FML:") {
        return Vec::new();
    }
    ERRORED_ROW
        .captures_iter(text)
        .map(|c| suspect(&c[1], None, &c[2], &c[3]))
        .chain(
            ERRORED_LINE
                .captures_iter(text)
                .map(|c| suspect(&c[1], Some(&c[3]), &c[2], &c[4])),
        )
        .collect()
}

/// The mods of a start LaunchWrapper gave up, by the classes of its stack.
pub(super) fn wrapper_mods(text: &str) -> Vec<trace::StackMod> {
    wrapper_failure(text)
        .map(trace::stack_mods)
        .unwrap_or_default()
}

/// A crash over a class of a library mod: the library is missing (it gets installed, or turned
/// back on), or installed in a version without that class (it gets updated). The mod that needs it
/// waits for it, instead of being updated or turned off for what it did not do.
pub(super) fn name_library(d: &mut CrashDiagnosis, mods: &ModSnapshot, env: &CheckEnvironment) {
    if !matches!(
        d.kind,
        CrashKind::ModError
            | CrashKind::ModCrash
            | CrashKind::IncompatibleMods
            | CrashKind::Unknown
    ) {
        return;
    }
    let Some(id) = d.missing_library.and_then(|library| library.on(env.loader)) else {
        return;
    };
    let answers = |jar: &ScannedJar| jar.contents.all_mods().any(|m| m.answers_to(id));
    // The library's own crash is no missing library.
    if d.suspects.iter().any(|s| s.mod_id.as_deref() == Some(id)) {
        return;
    }
    let installed = mods.jars.iter().find(|jar| jar.enabled && answers(jar));
    let off = mods.jars.iter().find(|jar| !jar.enabled && answers(jar));
    let mut library = CrashSuspect::new(if installed.is_some() {
        SuspectReason::WrongVersion
    } else {
        SuspectReason::Missing
    })
    .id(id);
    let needing = d
        .suspects
        .iter_mut()
        .find(|s| s.file.is_some() || s.mod_id.is_some());
    if let Some(needing) = needing {
        library.related = needing.mod_id.clone();
        if installed.is_none() {
            needing.reason = SuspectReason::RequiresMissing;
            needing.related = Some(id.to_owned());
        }
    }
    match installed {
        Some(jar) => {
            library.file = Some(jar.file_name.clone());
            d.suspects.push(library);
        }
        None => {
            // Turned off by the player: it comes back on.
            library.file = off.map(|jar| jar.file_name.clone());
            d.suspects.push(library);
            d.kind = CrashKind::MissingDependency;
            super::retitle(d, vec![display_name_for_id(id)]);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_missing_class_names_its_library_by_loader() {
        let class = "me.shedaniel.clothconfig2.api.ConfigBuilder";
        assert_eq!(library_of(class, LoaderKind::Fabric), Some("cloth-config"));
        assert_eq!(
            library_of(class, LoaderKind::NeoForge),
            Some("cloth-config")
        );
        assert_eq!(library_of(class, LoaderKind::Vanilla), None);
        assert_eq!(
            library_of("kotlin.jvm.internal.Intrinsics", LoaderKind::Fabric),
            Some("fabric-language-kotlin")
        );
        assert_eq!(
            library_of("kotlin.jvm.internal.Intrinsics", LoaderKind::Forge),
            Some("kotlinforforge")
        );
        assert_eq!(library_of("com.example.foo.Bar", LoaderKind::Fabric), None);
        // The game's own class: the mod is for another version, no library is missing.
        assert_eq!(
            library_of("net.minecraft.class_9999", LoaderKind::Fabric),
            None
        );
    }

    #[test]
    fn the_innermost_missing_class_is_read() {
        let stack = "java.lang.RuntimeException: x\n\tat a.B.c(B.java:1)\nCaused by: java.lang.NoClassDefFoundError: a/lib/Thing\n\tat a.B.d(B.java:2)\nCaused by: java.lang.ClassNotFoundException: a.lib.Thing\n\t... 9 more\n";
        assert_eq!(missing_class(stack).as_deref(), Some("a.lib.Thing"));
        assert_eq!(
            missing_class("java.lang.NoClassDefFoundError: Could not initialize class a.B\n"),
            None
        );
        assert_eq!(missing_class("java.lang.NullPointerException\n"), None);
        assert_eq!(missing_library(stack), None, "no library of the table");
        let kotlin =
            missing_library("java.lang.ClassNotFoundException: kotlin.jvm.internal.Intrinsics\n")
                .unwrap();
        assert_eq!(kotlin.on(LoaderKind::NeoForge), Some("kotlinforforge"));
        assert_eq!(kotlin.on(LoaderKind::Quilt), Some("fabric-language-kotlin"));
    }

    #[test]
    fn fml_marks_the_mod_that_failed() {
        let table = "-- System Details --\n\tFML: MCP 9.42 Powered by Forge 14.23.5.2860 3 mods loaded\n\tStates: 'U' = Unloaded 'E' = Errored\n\n\t| State | ID        | Version | Source      | Signature |\n\t|:----- |:--------- |:------- |:----------- |:--------- |\n\t| UCHI  | minecraft | 1.12.2  | minecraft.jar | None    |\n\t| UCHE  | foo       | 1.0     | Foo-1.0.jar | None      |\n\t| UCH   | bar       | 2.0     | bar-2.0.jar | None      |\n";
        let found = errored_mods(table);
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].mod_id.as_deref(), Some("foo"));
        assert_eq!(found[0].file.as_deref(), Some("Foo-1.0.jar"));
        assert_eq!(found[0].reason, SuspectReason::LoadingFailed);

        let old = "\tFML: MCP 9.19 Powered by Forge 11.15.1.2318\n\tUCHIJA\tmcp{9.19} [Minecraft Coder Pack] (minecraft.jar) \n\tUCHE\tfoo{1.0} [Foo Mod] (foo-1.0.jar) \n";
        let found = errored_mods(old);
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].name.as_deref(), Some("Foo Mod"));
        assert_eq!(found[0].file.as_deref(), Some("foo-1.0.jar"));

        // A table of something else is not FML's.
        assert!(errored_mods("| E | foo | 1.0 | foo.jar | x |").is_empty());
    }
}
