//! The Mojang version an instance's Minecraft version stands for when Mojang's list does not have
//! it as written (VER-MISS): an import kept another launcher's name for it (`Fabric 1.21.4`, a
//! loader's profile id, `1.14 pre-release 1`), which no launch finds (SURUM-YOK). Pure: the list at
//! hand decides, nothing is guessed (a release that is not out yet stays unknown).

use std::sync::LazyLock;

use regex::Regex;

use crate::version::manifest::VersionManifest;

/// Mojang's id shapes: releases and their development versions (`1.21.4`, `1.21-pre1`,
/// `1.14 Pre-Release 1`, `26.4-snapshot-10`, `26.4-pre-2`, `26.4-rc-1`), weekly snapshots
/// (`25w14a`) and the old alpha, beta and classic ids.
static MOJANG_ID: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"(?i)^(?:\d+\.\d+(?:\.\d+)?(?:[-_ ](?:(?:pre|rc|snapshot)-?|pre-release |release candidate )?\d+)?|\d{2}w\d{2}[a-z~]|[abc]\d+\.\d+(?:\.\d+)?(?:_\d+)?[a-z]?|rd-\d+|inf-\d+)$",
    )
    .expect("valid version regex")
});

/// The id in `manifest` that `wanted` names, when exactly one fits:
/// - the same id in other letters or spacing (`1.14 pre-release 1`, `26.4-PRE-2`, `26.4-pre2`);
/// - else, for a name that is no Mojang-style id itself, the longest Mojang id inside it as a whole
///   word (`Fabric 1.21.4`, `fabric-loader-0.16.9-1.21.4`, `1.20.1-forge-47.2.0`).
///
/// `None` when `wanted` is in the list as it is, or nothing (or more than one id) fits: a
/// Mojang-style id the list does not have (`26.4` before its release, a list older than the
/// version) is never moved to another version.
pub fn closest_id(manifest: &VersionManifest, wanted: &str) -> Option<String> {
    let written = wanted;
    let wanted = written.trim();
    if wanted.is_empty() {
        return None;
    }
    if manifest.find(wanted).is_some() {
        return (wanted != written).then(|| wanted.to_owned());
    }
    let key = canonical(wanted);
    let mut same = manifest.versions.iter().filter(|v| canonical(&v.id) == key);
    if let Some(first) = same.next() {
        return same.next().is_none().then(|| first.id.clone());
    }
    if MOJANG_ID.is_match(wanted) {
        return None;
    }
    let name = wanted.to_ascii_lowercase();
    let mut best: Option<&str> = None;
    let mut tied = false;
    for version in &manifest.versions {
        let id = version.id.as_str();
        if id.len() < 3 || !contains_word(&name, &id.to_ascii_lowercase()) {
            continue;
        }
        match best {
            Some(current) if current.len() > id.len() => {}
            Some(current) if current.len() == id.len() => tied = true,
            _ => {
                best = Some(id);
                tied = false;
            }
        }
    }
    best.filter(|_| !tied).map(str::to_owned)
}

/// An id without its spelling: lower case, `pre-release`/`release candidate` as `pre`/`rc`, no
/// separators (`1.14 Pre-Release 1` and `1.14-pre1` read alike, as do `26.4-pre-2` and
/// `26.4-pre2`).
fn canonical(id: &str) -> String {
    id.trim()
        .to_ascii_lowercase()
        .replace("pre-release", "pre")
        .replace("release candidate", "rc")
        .chars()
        .filter(|c| !matches!(c, '-' | '_' | ' '))
        .collect()
}

/// `needle` inside `name` as a whole version: not glued to a letter, a digit or a dot before it,
/// nor to a digit or a dot after it (`1.21` is not in `1.21.4`, `1.7.3` is not in `b1.7.3`).
fn contains_word(name: &str, needle: &str) -> bool {
    name.match_indices(needle).any(|(at, _)| {
        let before = name[..at].chars().next_back();
        let after = name[at + needle.len()..].chars().next();
        before.is_none_or(|c| !c.is_ascii_alphanumeric() && c != '.')
            && after.is_none_or(|c| !c.is_ascii_digit() && c != '.')
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Ids as Mojang's list writes them (piston-meta, 30 Nov 2026).
    fn manifest() -> VersionManifest {
        let ids = [
            ("26.4-pre-2", "snapshot"),
            ("26.4-pre-1", "snapshot"),
            ("26.4-snapshot-10", "snapshot"),
            ("26.3", "release"),
            ("26.1.2", "release"),
            ("1.21.4", "release"),
            ("1.21", "release"),
            ("1.20.1", "release"),
            ("25w14a", "snapshot"),
            ("1.14 Pre-Release 1", "snapshot"),
            ("1.14", "release"),
            ("1.RV-Pre1", "snapshot"),
            ("b1.7.3", "old_beta"),
        ];
        let versions: Vec<String> = ids
            .iter()
            .map(|(id, kind)| {
                format!(
                    r#"{{"id": "{id}", "type": "{kind}", "url": "u", "time": "t", "releaseTime": "2026-01-01T00:00:00+00:00", "sha1": "s"}}"#
                )
            })
            .collect();
        VersionManifest::from_slice(
            format!(
                r#"{{"latest": {{"release": "26.3", "snapshot": "26.4-pre-2"}}, "versions": [{}]}}"#,
                versions.join(",")
            )
            .as_bytes(),
        )
        .unwrap()
    }

    #[test]
    fn other_launchers_names_find_mojangs_id() {
        let m = manifest();
        let closest = |wanted| closest_id(&m, wanted);
        // In the list as written: nothing to repair.
        assert_eq!(closest("1.21.4"), None);
        assert_eq!(closest("26.4-pre-2"), None);
        // The same id spelled otherwise.
        assert_eq!(closest("26.4-pre2").as_deref(), Some("26.4-pre-2"));
        assert_eq!(closest("26.4-PRE-2").as_deref(), Some("26.4-pre-2"));
        assert_eq!(
            closest("1.14 pre-release 1").as_deref(),
            Some("1.14 Pre-Release 1")
        );
        assert_eq!(closest(" 1.20.1 ").as_deref(), Some("1.20.1"));
        // Names other launchers give versions.
        assert_eq!(closest("Fabric 1.21.4").as_deref(), Some("1.21.4"));
        assert_eq!(
            closest("fabric-loader-0.16.9-1.21.4").as_deref(),
            Some("1.21.4")
        );
        assert_eq!(closest("1.20.1-forge-47.2.0").as_deref(), Some("1.20.1"));
        assert_eq!(closest("ForgeOptiFine 1.20.1").as_deref(), Some("1.20.1"));
        assert_eq!(
            closest("fabric-loader-0.17.3-26.4-pre-1").as_deref(),
            Some("26.4-pre-1")
        );
    }

    #[test]
    fn nothing_is_guessed() {
        let m = manifest();
        let closest = |wanted| closest_id(&m, wanted);
        // Not out yet, or newer than the list at hand: left as it is.
        assert_eq!(closest("26.4"), None);
        assert_eq!(closest("26.4-pre-3"), None);
        assert_eq!(closest("1.21.11-rc1"), None);
        // No Mojang id inside, or only a part of one.
        assert_eq!(closest("My Pack"), None);
        assert_eq!(closest("Lunar 1.21.9"), None);
        assert_eq!(closest("b1.7.3x"), None);
        assert_eq!(closest(""), None);
        // Two different versions named: no pick.
        assert_eq!(closest("1.20.1 to 1.21.4 pack"), None);
    }
}
