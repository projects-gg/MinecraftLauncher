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

/// Plays a search to its end with one culprit: a start crashes while the culprit is on.
fn play(search: &mut Search, culprit: usize) {
    while search.outcome.is_none() {
        let crashed = !search.test.contains(&culprit);
        search.record(crashed);
        assert!(search.starts <= search.max_starts(), "{search:?}");
    }
}

fn search_of(units: Vec<Unit>) -> Search {
    Search::new(
        "26.3",
        Path::new("mods"),
        "modError|java/RuntimeException/none",
        units,
    )
    .unwrap()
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
        search.test.len(),
        6,
        "the first start goes without all of them"
    );
    assert!(search.starts_left() >= 3);
    search.record(true);
    assert_eq!(search.outcome, Some(Outcome::NotInMods));
    assert!(search.wanted_off().is_empty());
}

#[test]
fn a_library_goes_aside_with_the_mods_that_need_it() {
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
}

#[test]
fn suspects_that_cannot_be_split_end_unclear() {
    // Two mods that need each other go aside together: no start tells them apart.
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
    search.record(false);
    assert_eq!(search.outcome, Some(Outcome::Unclear));
    assert!(search.wanted_off().is_empty(), "everything comes back");
    // A search that already ended counts nothing more.
    search.record(true);
    assert_eq!(search.starts, 1);
}

#[tokio::test]
async fn files_are_set_aside_and_come_back() {
    let dir = tempfile::tempdir().unwrap();
    let mods = dir.path().join("mods");
    tokio::fs::create_dir_all(&mods).await.unwrap();
    for file in ["m0.jar", "m1.jar", "m2.jar", "m3.jar"] {
        tokio::fs::write(mods.join(file), b"jar").await.unwrap();
    }
    // The player's own disabled jar is no business of the search.
    tokio::fs::write(mods.join("old.jar.disabled"), b"jar")
        .await
        .unwrap();
    let path = search_path(dir.path());
    let mut search = Search::new(
        "26.3",
        &mods,
        "modError|java/RuntimeException/none",
        plain(4),
    )
    .unwrap();
    search.apply(&path).await.unwrap();
    for file in ["m0.jar", "m1.jar", "m2.jar", "m3.jar"] {
        assert!(mods.join(format!("{file}.disabled")).is_file(), "{file}");
    }
    assert_eq!(Search::load(&path).await.unwrap().off.len(), 4);
    // It opened without them: the next start sets aside the second half only.
    search.record(false);
    search.apply(&path).await.unwrap();
    assert!(mods.join("m0.jar").is_file());
    assert!(mods.join("m1.jar").is_file());
    assert!(mods.join("m2.jar.disabled").is_file());
    assert!(mods.join("m3.jar.disabled").is_file());
    // The player keeps one off; everything else comes back and the state file goes.
    let ended = Search::restore(&path, Some("m3.jar"))
        .await
        .unwrap()
        .unwrap();
    assert_eq!(ended.off.len(), 2);
    assert!(mods.join("m2.jar").is_file());
    assert!(mods.join("m3.jar.disabled").is_file());
    assert!(mods.join("old.jar.disabled").is_file());
    assert!(!path.exists());
    assert!(Search::restore(&path, None).await.unwrap().is_none());
}

#[tokio::test]
async fn a_file_the_player_moved_meanwhile_is_left_alone() {
    let dir = tempfile::tempdir().unwrap();
    let mods = dir.path().join("mods");
    tokio::fs::create_dir_all(&mods).await.unwrap();
    tokio::fs::write(mods.join("m0.jar"), b"jar").await.unwrap();
    tokio::fs::write(mods.join("m1.jar"), b"jar").await.unwrap();
    let path = search_path(dir.path());
    let mut search = Search::new("26.3", &mods, "sig", plain(2)).unwrap();
    search.apply(&path).await.unwrap();
    // The player put m0 back by hand and deleted m1's disabled copy.
    tokio::fs::rename(mods.join("m0.jar.disabled"), mods.join("m0.jar"))
        .await
        .unwrap();
    tokio::fs::remove_file(mods.join("m1.jar.disabled"))
        .await
        .unwrap();
    Search::restore(&path, None).await.unwrap();
    assert!(mods.join("m0.jar").is_file());
    assert!(!mods.join("m1.jar").exists());
}
