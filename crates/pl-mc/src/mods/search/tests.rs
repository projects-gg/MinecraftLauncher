use std::collections::HashMap;

use super::*;
use crate::mods::scan::{ModSnapshot, ScannedJar};
use crate::mods::test_support::zip_bytes;

/// A Fabric jar declaring `id`, needing `depends`.
fn jar(file: &str, id: &str, depends: &[&str]) -> ScannedJar {
    let mut needs = vec!["\"fabricloader\": \">=0.15\"".to_owned()];
    needs.extend(depends.iter().map(|d| format!("\"{d}\": \"*\"")));
    let json = format!(
        "{{\"schemaVersion\": 1, \"id\": \"{id}\", \"version\": \"1.0.0\", \"name\": \"{id}\", \"depends\": {{{}}}}}",
        needs.join(", ")
    );
    ScannedJar::from_bytes(file, &zip_bytes(&[("fabric.mod.json", json.as_bytes())]))
}

fn snapshot(jars: Vec<ScannedJar>) -> ModSnapshot {
    ModSnapshot::new("mods", jars)
}

fn files(units: &[Unit]) -> Vec<&str> {
    units.iter().map(|unit| unit.file.as_str()).collect()
}

#[test]
fn units_are_the_players_own_jars_libraries_first() {
    let mods = snapshot(vec![
        jar("zoom.jar", "zoom", &["clothlib"]),
        jar("clothlib.jar", "clothlib", &[]),
        jar("beta.jar", "beta", &[]),
        jar("sodium.jar", "sodium", &["shared"]),
        jar("shared.jar", "shared", &[]),
        jar("overlay.jar", "overlay", &[]),
        jar("off.jar.disabled", "off", &[]),
    ]);
    let origins: FileOrigins = HashMap::from([(
        "sodium.jar".to_owned(),
        FileOrigin::Pack {
            path: "mods/sodium.jar".to_owned(),
        },
    )]);
    let found = units(&mods, &origins, &|file| file == "overlay.jar");
    // The pack's jar, what it needs, the launcher's own and a disabled jar are never suspects.
    assert_eq!(files(&found), ["beta.jar", "clothlib.jar", "zoom.jar"]);
    assert_eq!(found[2].needs, [1]);
    assert_eq!(found[0].name, "beta");
}

/// Plays a search to its end with one culprit: a start crashes the same way while it is in.
fn play(search: &mut Search, culprit: usize) {
    while search.outcome.is_none() {
        let crashed = !search.test.contains(&culprit);
        search.record(if crashed { Said::Crashed } else { Said::Opened });
        assert!(search.starts <= search.max_starts(), "{search:?}");
    }
}

const SHAPE: &str = "modError|java/RuntimeException|Rendering overlay";

fn search_of(units: Vec<Unit>) -> Search {
    Search::new("26.3", SHAPE, 34, units).unwrap()
}

fn plain(count: usize) -> Vec<Unit> {
    (0..count)
        .map(|place| Unit {
            file: format!("m{place}.jar"),
            name: format!("Mod {place}"),
            needs: Vec::new(),
        })
        .collect()
}

#[test]
fn halving_finds_the_one_mod_behind_the_crash() {
    for count in 1..=13 {
        for culprit in 0..count {
            let mut search = search_of(plain(count));
            play(&mut search, culprit);
            assert_eq!(
                search.outcome,
                Some(Outcome::Found { unit: culprit }),
                "{count} mods, culprit {culprit}"
            );
            assert_eq!(
                search.found().map(|u| u.name.clone()),
                Some(format!("Mod {culprit}"))
            );
        }
    }
}

#[test]
fn a_crash_without_any_of_them_is_not_in_them() {
    let mut search = search_of(plain(6));
    assert_eq!(
        search.left_out().len(),
        6,
        "the first start goes without all of them"
    );
    assert!(search.starts_left() >= 3);
    search.record(Said::Crashed);
    assert_eq!(search.outcome, Some(Outcome::NotInMods));
    assert!(search.left_out().is_empty());
}

#[test]
fn a_library_goes_with_the_mods_that_need_it() {
    let units = vec![
        Unit {
            file: "lib.jar".into(),
            name: "Lib".into(),
            needs: vec![],
        },
        Unit {
            file: "a.jar".into(),
            name: "A".into(),
            needs: vec![0],
        },
        Unit {
            file: "b.jar".into(),
            name: "B".into(),
            needs: vec![],
        },
        Unit {
            file: "c.jar".into(),
            name: "C".into(),
            needs: vec![1],
        },
    ];
    let search = search_of(units.clone());
    assert_eq!(search.with_dependents(&[0]), [0, 1, 3]);
    // Every one of them, a library included, can be the one.
    for culprit in 0..units.len() {
        let mut search = search_of(units.clone());
        play(&mut search, culprit);
        assert_eq!(search.outcome, Some(Outcome::Found { unit: culprit }));
    }
    // A library found goes off with the mods that cannot run without it, itself first.
    let mut search = search_of(units);
    play(&mut search, 0);
    let names: Vec<&str> = search
        .found_with_dependents()
        .iter()
        .map(|unit| unit.name.as_str())
        .collect();
    assert_eq!(names, ["Lib", "A", "C"]);
}

#[test]
fn suspects_that_cannot_be_split_end_unclear() {
    // Two mods that need each other go out together: no start tells them apart.
    let units = vec![
        Unit {
            file: "a.jar".into(),
            name: "A".into(),
            needs: vec![1],
        },
        Unit {
            file: "b.jar".into(),
            name: "B".into(),
            needs: vec![0],
        },
    ];
    let mut search = search_of(units);
    search.record(Said::Opened);
    assert_eq!(search.outcome, Some(Outcome::Unclear));
    assert!(search.left_out().is_empty());
    // A search that ended counts nothing more.
    search.record(Said::Crashed);
    assert_eq!(search.starts, 1);
}

#[test]
fn a_start_that_says_nothing_is_played_again() {
    let mut search = search_of(plain(4));
    let first = search.left_out();
    search.record(Said::Early);
    assert_eq!(search.starts, 0);
    assert_eq!(search.left_out(), first);
    assert_eq!(search.last, Some(Said::Early));
    // Another crash once is played again; twice in a row ends it (the starts no longer test it).
    search.record(Said::Other);
    assert!(search.outcome.is_none());
    assert_eq!(search.left_out(), first);
    search.record(Said::Opened);
    assert_eq!(search.other_crashes, 0, "a start that counted forgets them");
    search.record(Said::Other);
    search.record(Said::Other);
    assert_eq!(search.outcome, Some(Outcome::Unclear));
}

#[test]
fn a_start_opens_once_it_stays_past_the_crash() {
    let search = search_of(plain(3));
    assert!(search.same_crash(SHAPE));
    assert!(!search.same_crash("outOfMemory|java/OutOfMemoryError|Rendering overlay"));
    assert_eq!(search.open_after_secs(), 49);
    let before_window = Search::new("26.3", SHAPE, 0, plain(3)).unwrap();
    assert_eq!(before_window.open_after_secs(), 20);
}

#[tokio::test]
async fn the_state_file_round_trips_and_an_older_one_is_ignored() {
    let dir = tempfile::tempdir().unwrap();
    let path = search_path(dir.path());
    let mut search = search_of(plain(5));
    search.record(Said::Opened);
    search.save(&path).await.unwrap();
    assert_eq!(Search::load(&path).await, Some(search));
    // CRASH-HEAL's first state files renamed jars: their plan does not fit; nothing reads them.
    tokio::fs::write(&path, br#"{"schema":1,"minecraft":"26.3"}"#)
        .await
        .unwrap();
    assert!(Search::load(&path).await.is_none());
    Search::remove(&path).await.unwrap();
    assert!(!path.exists());
    Search::remove(&path).await.unwrap();
}
