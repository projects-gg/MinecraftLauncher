//! What a crash after the game's resources failed to load stands on (CRASH-JAVA, TELEM-219).
//!
//! When a resource reload fails (a mod's reload work throws, the textures do not fit), the game logs
//! the failure, drops the player's resource packs and loads again. A mod that keeps failing leaves
//! the game without its models, and a later frame dies on them ("Block models not yet
//! initialized"): that crash report names nothing, the failure stands in the output after the line
//! about the reload. A mod that hides the loading screen (Remove Reloading Screen) lets the game
//! draw before its models are made: the same crash, with nothing failing before it.

use std::sync::LazyLock;

use regex::Regex;

use super::trace::{REPORT_HEADER, report_stack, stack_mods};

/// The game gave up a resource reload and drops the player's packs (the game's own line).
static RELOAD_FAILED: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"(?m)^.*Caught error loading resourcepacks, removing all selected resourcepacks.*\n",
    )
    .expect("valid regex")
});
/// A thrown class at the start of a line.
static THROWN: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^(?:[A-Za-z_$][\w$]*\.)+[A-Za-z_$][\w$]*(?::|\s*$)").expect("valid regex")
});
/// The game drew before its models were made: Minecraft 26.1+ says so, the frame names the lookup.
static MODELS_NOT_READY: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"Block models not yet initialized|\.ModelManager\.getBlockStateModelSet\(")
        .expect("valid regex")
});

/// Mods that hide the loading screen, so the game draws while it is still loading.
const LOADING_SKIPPERS: [&str; 1] = ["rrls"];

/// The crash report as the failed reload before it would have written it: the report's own
/// description over the last reload failure in the output. Only for a report whose stack names no
/// mod, after a reload that failed before the game got to a world or that left it without its
/// models, and only when the failure says more: a mod in its stack, or textures that did not fit.
pub(super) fn behind(output: &str, report: &str) -> Option<String> {
    if !report.contains(REPORT_HEADER) || !stack_mods(report).is_empty() {
        return None;
    }
    let stack = report_stack(report);
    if super::entered_world(output) && !MODELS_NOT_READY.is_match(stack) {
        return None;
    }
    // A frame the graphics card never finished is the driver's crash, whatever failed before it
    // (CRASH-ENDS: a reload that failed on the packs must not turn it into theirs).
    let stack = stack.to_lowercase();
    if super::DRIVER_HUNG.iter().any(|hung| stack.contains(hung)) {
        return None;
    }
    let after = RELOAD_FAILED.find_iter(output).last()?.end();
    // The failure's lines: up to the next line the game logs or the report it prints.
    let failure: Vec<&str> = output[after..]
        .lines()
        .skip_while(|line| line.trim().is_empty())
        .take_while(|line| !line.starts_with(['[', '#']) && !line.starts_with("---- "))
        .collect();
    if !failure.first().is_some_and(|line| THROWN.is_match(line)) {
        return None;
    }
    let description = report
        .lines()
        .find(|line| line.starts_with("Description: "))?;
    let behind = format!(
        "{REPORT_HEADER}\n\n{description}\n\n{}\n",
        failure.join("\n")
    );
    (!stack_mods(&behind).is_empty() || textures_did_not_fit(&behind)).then_some(behind)
}

/// The report's own failure is the texture atlas not fitting the graphics card's texture size
/// (`StitcherException: Unable to fit: ...`, Forge 1.20.1 and the game's own loading).
pub(super) fn textures_did_not_fit(report: &str) -> bool {
    let stack = report_stack(report);
    stack.contains("StitcherException") || stack.contains("Unable to fit: ")
}

/// The report's own failure is a texture asked for with more mipmap levels than its size has room
/// for (Minecraft 26.2 and later check it themselves, TELEM-2224): fewer levels are the answer.
pub(super) fn too_many_mipmaps(report: &str) -> bool {
    report_stack(report).contains("mipLevels must be at most")
}

/// The mod that hid the loading screen when the report's crash is the game drawing before its
/// models were made: its id when such a mod is in the mod lists of `text`.
pub(super) fn loading_skipper(report: &str, text: &str) -> Option<&'static str> {
    if !MODELS_NOT_READY.is_match(report_stack(report)) {
        return None;
    }
    LOADING_SKIPPERS.into_iter().find(|id| listed(text, id))
}

/// `id` in a mod list: Fabric's report and loading lines (`rrls: Remove Reloading Screen 5.2.8`,
/// `- rrls 5.2.8`), the "Mod List" table of Forge and NeoForge (`|rrls  |`).
fn listed(text: &str, id: &str) -> bool {
    text.lines().any(|line| {
        let item = line.trim_start();
        let item = item.strip_prefix("- ").unwrap_or(item);
        let fabric = line.starts_with([' ', '\t'])
            && item
                .strip_prefix(id)
                .is_some_and(|rest| rest.starts_with([':', ' ']));
        fabric || (line.contains('|') && line.split('|').any(|cell| cell.trim() == id))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mod_lists_name_the_mod_by_its_id_only() {
        assert!(listed(
            "\tFabric Mods: \n\t\trrls: Remove Reloading Screen 5.2.8\n",
            "rrls"
        ));
        assert!(listed(
            "[main/INFO]: Loading 3 mods:\n\t- rrls 5.2.8+mc.26.3\n",
            "rrls"
        ));
        assert!(listed(
            "\t\trrls-5.0.0.jar |Remove Reloading Screen |rrls |5.0.0 |DONE |Manifest: NOSIGNATURE\n",
            "rrls"
        ));
        assert!(!listed("\t\trrls-compat: Something 1.0\n", "rrls"));
        assert!(!listed("rrls was mentioned in a sentence\n", "rrls"));
    }

    #[test]
    fn a_failure_only_counts_when_it_says_more() {
        let report = format!(
            "{REPORT_HEADER}\n\nDescription: Unexpected error\n\njava.lang.NullPointerException: Block models not yet initialized\n\tat knot//net.minecraft.client.resources.model.ModelManager.getBlockStateModelSet(ModelManager.java:88)\n"
        );
        // A failure whose stack is the game's own says nothing more than the report.
        let output = "[12:46:12] [Render thread/INFO]: Caught error loading resourcepacks, removing all selected resourcepacks\njava.lang.IllegalStateException: boom\n\tat knot//net.minecraft.client.Minecraft.runTick(Minecraft.java:1345)\n[12:46:13] [Render thread/INFO]: next\n";
        assert_eq!(behind(output, &report), None);
        // Textures that did not fit do.
        let output = "[12:46:12] [Render thread/INFO]: Caught error loading resourcepacks, removing all selected resourcepacks\njava.util.concurrent.CompletionException: net.minecraft.client.renderer.texture.StitcherException: Unable to fit: minecraft:block/stone - size: 4096x4096 - Maybe try a lower resolution resourcepack?\n\tat knot//net.minecraft.client.renderer.texture.Stitcher.stitch(Stitcher.java:67)\n[12:46:13] [Render thread/INFO]: next\n";
        let found = behind(output, &report).expect("the failure behind");
        assert!(found.contains("Description: Unexpected error"));
        assert!(textures_did_not_fit(&found));
        // A frame the graphics card never finished stays the driver's.
        let hung = format!(
            "{REPORT_HEADER}\n\nDescription: Unexpected error\n\njava.lang.IllegalStateException: Failed to complete GPU fence: 1285\n\tat com.mojang.renderpearl.backend.opengl.GlCommandEncoder.submit(GlCommandEncoder.java:120)\n"
        );
        assert_eq!(behind(output, &hung), None);
    }
}
