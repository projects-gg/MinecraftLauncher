//! Updates that would stop the game (UPD-PAIR).
//!
//! Modrinth says which versions fit the game and the loader, not which fit the mods beside them:
//! Sodium 0.9.4 refuses every Iris made for Minecraft 26.1.2, so updating Sodium alone leaves a
//! game that does not start. The new jars are read before they take the old ones' place, and the
//! updates that would break a mod that worked stay out.

use std::collections::HashSet;

use super::check::{
    CheckEnvironment, FileOrigins, IssueKind, ModIssue, ModRef, Severity, check_mods,
};
use super::scan::{ModSnapshot, ScannedJar, strip_disabled};

/// A downloaded jar about to take its place in the mods folder.
#[derive(Debug, Clone)]
pub struct IncomingJar {
    pub jar: ScannedJar,
    /// The files it replaces; empty for a mod that is new here (never held).
    pub replaces: Vec<String>,
}

/// An update that stays out.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Held {
    /// Its place in the list given.
    pub index: usize,
    /// The mod it does not work with, as players know it.
    pub because: String,
    /// That mod's file.
    pub with: String,
}

/// What tells an issue that was there before from a new one: never a file name or a version, an
/// update changes both.
fn key(issue: &ModIssue) -> (IssueKind, Vec<String>, String) {
    let mut ids: Vec<String> = issue
        .mods
        .iter()
        .map(|m| m.mod_id.clone().unwrap_or_else(|| m.name.clone()))
        .collect();
    ids.sort();
    let target = issue.target.as_ref().map(|t| t.id.clone());
    (issue.kind, ids, target.unwrap_or_default())
}

fn same_file(a: &str, b: &str) -> bool {
    strip_disabled(a).eq_ignore_ascii_case(strip_disabled(b))
}

/// The folder once the updates in `taken` are in place.
fn after(before: &ModSnapshot, incoming: &[IncomingJar], taken: &[usize]) -> ModSnapshot {
    let gone: Vec<&String> = taken.iter().flat_map(|&i| &incoming[i].replaces).collect();
    let mut jars: Vec<ScannedJar> = before
        .jars
        .iter()
        .filter(|jar| !gone.iter().any(|file| same_file(file, &jar.file_name)))
        .cloned()
        .collect();
    jars.extend(taken.iter().map(|&i| incoming[i].jar.clone()));
    ModSnapshot::new(before.dir.clone(), jars)
}

/// A mod that would stop working: the updates behind it and the other side.
struct Broken {
    updates: Vec<usize>,
    because: String,
    with: String,
}

/// The mods `taken` would break: an update and another mod that refuse each other, or a mod that
/// does not accept the update's version. An update that itself needs a newer mod is not one: the
/// check before the next start updates that mod.
fn broken(
    snapshot: &ModSnapshot,
    incoming: &[IncomingJar],
    taken: &[usize],
    known: &HashSet<(IssueKind, Vec<String>, String)>,
    env: &CheckEnvironment,
) -> Vec<Broken> {
    let update_of = |file: &str| {
        taken
            .iter()
            .copied()
            .find(|&i| same_file(&incoming[i].jar.file_name, file))
            .filter(|&i| !incoming[i].replaces.is_empty())
    };
    let name_of = |m: &ModRef| m.name.clone();
    check_mods(snapshot, env, &FileOrigins::new())
        .issues
        .iter()
        .filter(|issue| issue.severity == Severity::Blocking && !known.contains(&key(issue)))
        .filter_map(|issue| {
            let target = issue.target.as_ref();
            let target_file = target.and_then(|t| t.file.as_deref());
            match issue.kind {
                IssueKind::Breaks => {
                    // Both sides are in `mods`, or the second one is the target.
                    let mut sides: Vec<(String, String)> = issue
                        .mods
                        .iter()
                        .map(|m| (m.file.clone(), name_of(m)))
                        .collect();
                    if let (Some(target), Some(file)) = (target, target_file)
                        && !sides.iter().any(|(side, _)| same_file(side, file))
                    {
                        let name = target.name.clone().unwrap_or_else(|| target.id.clone());
                        sides.push((file.to_owned(), name));
                    }
                    let updates: Vec<usize> = sides
                        .iter()
                        .filter_map(|(file, _)| update_of(file))
                        .collect();
                    let first = *updates.first()?;
                    let (with, because) = sides
                        .into_iter()
                        .find(|(file, _)| !same_file(file, &incoming[first].jar.file_name))?;
                    Some(Broken {
                        updates,
                        because,
                        with,
                    })
                }
                IssueKind::DependencyVersion => {
                    let update = update_of(target_file?)?;
                    let other = issue.mods.first()?;
                    Some(Broken {
                        updates: vec![update],
                        because: name_of(other),
                        with: other.file.clone(),
                    })
                }
                _ => None,
            }
        })
        .collect()
}

/// The updates to leave out so that no mod that works now stops working, in the order found.
pub fn updates_to_hold(
    before: &ModSnapshot,
    incoming: &[IncomingJar],
    env: &CheckEnvironment,
) -> Vec<Held> {
    let known: HashSet<_> = check_mods(before, env, &FileOrigins::new())
        .issues
        .iter()
        .map(key)
        .collect();
    let mut taken: Vec<usize> = (0..incoming.len()).collect();
    let mut held = Vec::new();
    loop {
        let found = broken(
            &after(before, incoming, &taken),
            incoming,
            &taken,
            &known,
            env,
        );
        let Some(first) = found.into_iter().next() else {
            return held;
        };
        // When both sides are updates, the one whose absence leaves fewer mods broken.
        let without = |index: usize| -> Vec<usize> {
            taken.iter().copied().filter(|&i| i != index).collect()
        };
        let Some(index) = first.updates.iter().copied().min_by_key(|&index| {
            let rest = without(index);
            broken(
                &after(before, incoming, &rest),
                incoming,
                &rest,
                &known,
                env,
            )
            .len()
        }) else {
            return held;
        };
        taken = without(index);
        let other_is_held = same_file(&first.with, &incoming[index].jar.file_name);
        let (because, with) = if other_is_held {
            // The update named first stays; this one is the other side.
            let kept = first.updates.iter().copied().find(|&i| i != index);
            kept.map_or((first.because, first.with), |i| {
                let jar = &incoming[i].jar;
                (jar.readable_name(), jar.file_name.clone())
            })
        } else {
            (first.because, first.with)
        };
        held.push(Held {
            index,
            because,
            with,
        });
    }
}

#[cfg(test)]
mod tests {
    use super::super::scan::test_jars::fabric_jar;
    use super::*;
    use crate::loaders::LoaderKind;

    fn env() -> CheckEnvironment {
        CheckEnvironment {
            minecraft: "26.1.2".to_owned(),
            loader: LoaderKind::Fabric,
            loader_version: Some("0.19.5".to_owned()),
            java_major: Some(25),
        }
    }

    fn jar(file: &str, id: &str, version: &str, extra: &str) -> ScannedJar {
        ScannedJar::from_bytes(file, &fabric_jar(id, version, extra))
    }

    fn update(file: &str, id: &str, version: &str, extra: &str, replaces: &str) -> IncomingJar {
        IncomingJar {
            jar: jar(file, id, version, extra),
            replaces: vec![replaces.to_owned()],
        }
    }

    fn folder(jars: Vec<ScannedJar>) -> ModSnapshot {
        ModSnapshot::new("mods", jars)
    }

    const IRIS: &str = r#""depends":{"sodium":"0.9.x"}"#;
    const REFUSES_IRIS: &str = r#""breaks":{"iris":"<=1.11.4"}"#;

    #[test]
    fn an_update_that_refuses_a_mod_stays_out() {
        // The real pair: no Iris newer than 1.11.4 exists for 26.1.2.
        let before = folder(vec![
            jar("iris-1.11.4.jar", "iris", "1.11.4", IRIS),
            jar("sodium-0.9.2.jar", "sodium", "0.9.2", ""),
            jar("zoom-1.jar", "zoomify", "1.0.0", ""),
        ]);
        let incoming = [
            update("zoom-2.jar", "zoomify", "2.0.0", "", "zoom-1.jar"),
            update(
                "sodium-0.9.4.jar",
                "sodium",
                "0.9.4",
                REFUSES_IRIS,
                "sodium-0.9.2.jar",
            ),
        ];
        let held = updates_to_hold(&before, &incoming, &env());
        assert_eq!(held.len(), 1, "{held:?}");
        assert_eq!(held[0].index, 1);
        assert_eq!(held[0].because, "iris name");
        assert_eq!(held[0].with, "iris-1.11.4.jar");
        // Without Iris, or with a newer one coming along, it goes in.
        let alone = folder(vec![jar("sodium-0.9.2.jar", "sodium", "0.9.2", "")]);
        assert!(updates_to_hold(&alone, &incoming[1..], &env()).is_empty());
        let together = [
            incoming[1].clone(),
            update("iris-1.12.0.jar", "iris", "1.12.0", IRIS, "iris-1.11.4.jar"),
        ];
        assert!(updates_to_hold(&before, &together, &env()).is_empty());
    }

    #[test]
    fn of_two_updates_the_one_behind_the_trouble_stays_out() {
        // Iris moves to a version Sodium's update still refuses: Iris goes in, Sodium waits.
        let before = folder(vec![
            jar("iris-1.11.3.jar", "iris", "1.11.3", IRIS),
            jar("sodium-0.9.2.jar", "sodium", "0.9.2", ""),
        ]);
        let incoming = [
            update("iris-1.11.4.jar", "iris", "1.11.4", IRIS, "iris-1.11.3.jar"),
            update(
                "sodium-0.9.4.jar",
                "sodium",
                "0.9.4",
                REFUSES_IRIS,
                "sodium-0.9.2.jar",
            ),
        ];
        let held = updates_to_hold(&before, &incoming, &env());
        assert_eq!(held.iter().map(|h| h.index).collect::<Vec<_>>(), [1]);
        assert_eq!(held[0].because, "iris name");
    }

    #[test]
    fn a_mod_that_accepts_only_the_old_version_holds_the_update() {
        let before = folder(vec![
            jar(
                "extra.jar",
                "sodium-extra",
                "0.9.0",
                r#""depends":{"sodium":"<0.9.4"}"#,
            ),
            jar("sodium-0.9.2.jar", "sodium", "0.9.2", ""),
        ]);
        let incoming = [update(
            "sodium-0.9.4.jar",
            "sodium",
            "0.9.4",
            "",
            "sodium-0.9.2.jar",
        )];
        let held = updates_to_hold(&before, &incoming, &env());
        assert_eq!(held.len(), 1);
        assert_eq!(held[0].because, "sodium-extra name");
    }

    #[test]
    fn what_was_broken_before_or_can_be_repaired_holds_nothing() {
        // They refused each other before: the update changes nothing.
        let before = folder(vec![
            jar("iris-1.11.4.jar", "iris", "1.11.4", IRIS),
            jar("sodium-0.9.3.jar", "sodium", "0.9.3", REFUSES_IRIS),
        ]);
        let incoming = [update(
            "sodium-0.9.4.jar",
            "sodium",
            "0.9.4",
            REFUSES_IRIS,
            "sodium-0.9.3.jar",
        )];
        assert!(updates_to_hold(&before, &incoming, &env()).is_empty());
        // The update needs a newer mod: the check before the next start brings it.
        let before = folder(vec![
            jar("extra-1.jar", "sodium-extra", "0.9.0", ""),
            jar("sodium-0.9.2.jar", "sodium", "0.9.2", ""),
        ]);
        let incoming = [update(
            "extra-2.jar",
            "sodium-extra",
            "0.9.4",
            r#""depends":{"sodium":">=0.9.4"}"#,
            "extra-1.jar",
        )];
        assert!(updates_to_hold(&before, &incoming, &env()).is_empty());
        // A mod the player turned off is no reason either.
        let before = folder(vec![
            jar("iris-1.11.4.jar.disabled", "iris", "1.11.4", IRIS),
            jar("sodium-0.9.2.jar", "sodium", "0.9.2", ""),
        ]);
        let incoming = [update(
            "sodium-0.9.4.jar",
            "sodium",
            "0.9.4",
            REFUSES_IRIS,
            "sodium-0.9.2.jar",
        )];
        assert!(updates_to_hold(&before, &incoming, &env()).is_empty());
    }
}
