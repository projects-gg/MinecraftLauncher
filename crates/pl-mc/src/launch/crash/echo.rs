//! The failure behind "player is null" (TELEM-218).
//!
//! Joining a world, the game sets its level, then makes its player. When a mod fails in between,
//! the game logs the failure with the login packet, starts to disconnect and goes on to its next
//! frame, which dies on the player that was never made. The crash report it writes then is only an
//! echo: its stack is the game's own and names nothing. What failed stands in the output, right
//! after the line about the packet.

use std::sync::LazyLock;

use regex::Regex;

use super::trace::{REPORT_HEADER, report_stack};

/// The report's exception: something was asked of the player while there was none (Mojang's name,
/// Fabric's intermediary and Forge's SRG name of `Minecraft.player`).
static NO_PLAYER: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r#"(?m)^java\.lang\.NullPointerException: Cannot [^\n]* because "[^"\n]*\.(?:player|field_1724|f_91074_)" is null"#,
    )
    .expect("valid regex")
});
/// The game swallowed a failure of a packet, or of a task on its main thread.
static SWALLOWED: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"(?m)^.*/(?:ERROR|FATAL)\].*(?:Failed to handle packet |Error executing task on ).*\n",
    )
    .expect("valid regex")
});
/// A thrown class at the start of a line.
static THROWN: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^(?:[A-Za-z_$][\w$]*\.)+[A-Za-z_$][\w$]*(?::|\s*$)").expect("valid regex")
});

/// The crash report as the failure behind it would have written it: the report's own description
/// over the last failure the game swallowed. `None` when the report is not such an echo, or the
/// output does not have that failure.
pub(super) fn behind(output: &str, report: &str) -> Option<String> {
    if !report.contains(REPORT_HEADER) || !NO_PLAYER.is_match(report_stack(report)) {
        return None;
    }
    let after = SWALLOWED.find_iter(output).last()?.end();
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
    Some(format!(
        "{REPORT_HEADER}\n\n{description}\n\n{}\n",
        failure.join("\n")
    ))
}
