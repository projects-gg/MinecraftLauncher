//! CRASH-HEAL: "Sorunlu Modu Bul". When the same crash keeps coming back and its report names no
//! mod (or the fixes offered did not help), the launcher finds the mod behind it by starting the
//! game with some of the player's own mods set aside, halving the suspects with each start:
//!
//! - the suspects ([`units`]) are the player's own enabled jars, never the official pack's (its
//!   sync owns them) nor a jar a kept one needs (setting it aside would only make a new crash), in
//!   dependency order: a library before the mods that need it;
//! - the first start goes without all of them: crashing all the same, the crash is not in them;
//! - then each start sets aside the second half of the suspects and every mod that needs one of
//!   them: crashing again, the culprit is among the mods that stayed; opening, among those set
//!   aside;
//! - one suspect left is the culprit ([`Outcome::Found`]).
//!
//! Files are only renamed (`x.jar` ↔ `x.jar.disabled`), never deleted or replaced. The state file
//! is written before any rename and lists every file the search set aside, so everything comes
//! back at the end, when the player stops, and after a launcher that stopped halfway
//! ([`Search::restore`]); a file the player renamed, moved or deleted meanwhile is left as it is.

use std::collections::{BTreeSet, HashMap, HashSet};
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::error::{Error, Result};
use crate::mods::check::{FileOrigin, FileOrigins};
use crate::mods::scan::{ModSnapshot, RelationKind, ScannedJar};
use crate::mods::set_enabled;

/// The state file of a search, beside the instance's mod history.
pub const SEARCH_FILE: &str = "crash-search.json";
const SCHEMA: u32 = 1;
const DISABLED: &str = ".disabled";

/// Where an instance keeps its search.
pub fn search_path(instance_dir: &Path) -> PathBuf {
    instance_dir.join(".launcher").join(SEARCH_FILE)
}

/// One of the player's own jars the search may set aside.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Unit {
    /// The file name, without `.disabled`.
    pub file: String,
    /// The name players read.
    pub name: String,
    /// The units this one needs (places in [`Search::units`]).
    pub needs: Vec<usize>,
}

/// How a search ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", tag = "kind")]
pub enum Outcome {
    /// The game opens without this unit and crashes with it.
    Found { unit: usize },
    /// It crashes without any of the player's own mods: the crash is not in them.
    NotInMods,
    /// The starts did not agree (the crash needs two mods together, or came and went).
    Unclear,
}

/// A search in progress or ended (its state file).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Search {
    pub schema: u32,
    /// The Minecraft version whose mods folder this is.
    pub minecraft: String,
    /// The mods folder the files are renamed in.
    pub mods_dir: PathBuf,
    /// The crash looked for, in the launcher's closed words (its kind, trace and place).
    pub signature: String,
    pub units: Vec<Unit>,
    /// Units that may still be the culprit, in order.
    pub suspects: Vec<usize>,
    /// Units the next start goes without.
    pub test: Vec<usize>,
    /// Files this search set aside (`.disabled`) and has not put back.
    pub off: Vec<String>,
    /// Starts whose result counted.
    pub starts: u32,
    /// The last counted start crashed (`false`: it opened).
    #[serde(default)]
    pub last_crashed: Option<bool>,
    pub outcome: Option<Outcome>,
}

/// The jars a search may set aside: the player's own enabled jars (not the official pack's, not
/// those `excluded` names: the launcher's own), except the ones a kept jar needs, in dependency
/// order (a jar's needs first, else by file name).
pub fn units(
    snapshot: &ModSnapshot,
    origins: &FileOrigins,
    excluded: &dyn Fn(&str) -> bool,
) -> Vec<Unit> {
    let enabled: Vec<&ScannedJar> = snapshot.enabled().collect();
    let own = |jar: &ScannedJar| {
        !matches!(origins.get(jar.base_name()), Some(FileOrigin::Pack { .. }))
            && !excluded(jar.base_name())
    };
    // The jars that answer to an id (their own mods, nested ones and provided ids).
    let mut providers: HashMap<&str, Vec<usize>> = HashMap::new();
    for (place, jar) in enabled.iter().enumerate() {
        for declared in jar.contents.all_mods() {
            providers
                .entry(declared.id.as_str())
                .or_default()
                .push(place);
            for id in &declared.provides {
                providers.entry(id.as_str()).or_default().push(place);
            }
        }
    }
    let needs: Vec<BTreeSet<usize>> = enabled
        .iter()
        .enumerate()
        .map(|(place, jar)| {
            jar.contents
                .all_mods()
                .flat_map(|declared| declared.relations.iter())
                .filter(|relation| relation.kind == RelationKind::Depends && relation.client)
                .filter_map(|relation| providers.get(relation.id.as_str()))
                .flatten()
                .copied()
                .filter(|&other| other != place)
                .collect()
        })
        .collect();
    // What a kept jar needs is kept too.
    let mut kept: HashSet<usize> = (0..enabled.len())
        .filter(|&place| !own(enabled[place]))
        .collect();
    let mut open: Vec<usize> = kept.iter().copied().collect();
    while let Some(place) = open.pop() {
        for &need in &needs[place] {
            if kept.insert(need) {
                open.push(need);
            }
        }
    }
    let candidates: Vec<usize> = (0..enabled.len())
        .filter(|place| !kept.contains(place))
        .collect();
    let order = dependency_order(&candidates, &needs, |place| {
        enabled[place].file_name.as_str()
    });
    let unit_of: HashMap<usize, usize> = order
        .iter()
        .enumerate()
        .map(|(unit, &place)| (place, unit))
        .collect();
    order
        .iter()
        .map(|&place| Unit {
            file: enabled[place].base_name().to_owned(),
            name: enabled[place].readable_name(),
            needs: needs[place]
                .iter()
                .filter_map(|need| unit_of.get(need).copied())
                .collect(),
        })
        .collect()
}

/// `places` with every place after the places it needs (Kahn's order, ties by name); places in a
/// cycle follow by name.
fn dependency_order<'a>(
    places: &[usize],
    needs: &[BTreeSet<usize>],
    name: impl Fn(usize) -> &'a str,
) -> Vec<usize> {
    let wanted: HashSet<usize> = places.iter().copied().collect();
    let mut waiting: HashMap<usize, usize> = places
        .iter()
        .map(|&place| {
            let count = needs[place].iter().filter(|n| wanted.contains(n)).count();
            (place, count)
        })
        .collect();
    let mut ready: BTreeSet<(String, usize)> = waiting
        .iter()
        .filter(|(_, count)| **count == 0)
        .map(|(&place, _)| (name(place).to_lowercase(), place))
        .collect();
    let mut order = Vec::with_capacity(places.len());
    while let Some(first) = ready.iter().next().cloned() {
        ready.remove(&first);
        let place = first.1;
        waiting.remove(&place);
        order.push(place);
        for (&other, count) in waiting.iter_mut() {
            if needs[other].contains(&place) {
                *count -= 1;
                if *count == 0 {
                    ready.insert((name(other).to_lowercase(), other));
                }
            }
        }
    }
    let mut rest: Vec<usize> = waiting.into_keys().collect();
    rest.sort_by_key(|&place| name(place).to_lowercase());
    order.extend(rest);
    order
}

impl Search {
    /// A search for `signature` over `units` ([`units`]); `None` without any. Its first start
    /// goes without all of them.
    pub fn new(
        minecraft: &str,
        mods_dir: &Path,
        signature: &str,
        units: Vec<Unit>,
    ) -> Option<Self> {
        if units.is_empty() {
            return None;
        }
        let all: Vec<usize> = (0..units.len()).collect();
        Some(Self {
            schema: SCHEMA,
            minecraft: minecraft.to_owned(),
            mods_dir: mods_dir.to_path_buf(),
            signature: signature.to_owned(),
            units,
            suspects: all.clone(),
            test: all,
            off: Vec::new(),
            starts: 0,
            last_crashed: None,
            outcome: None,
        })
    }

    /// The units of `set` and every unit that needs one of them.
    fn with_dependents(&self, set: &[usize]) -> Vec<usize> {
        let mut out: BTreeSet<usize> = set.iter().copied().collect();
        loop {
            let before = out.len();
            for (place, unit) in self.units.iter().enumerate() {
                if !out.contains(&place) && unit.needs.iter().any(|need| out.contains(need)) {
                    out.insert(place);
                }
            }
            if out.len() == before {
                break;
            }
        }
        out.into_iter().collect()
    }

    /// The next start's set-aside units: the second half of the suspects with what needs them,
    /// else the first half's; `None` when neither splits the suspects.
    fn next_test(&self) -> Option<Vec<usize>> {
        let half = self.suspects.len() / 2;
        let splits = |test: &Vec<usize>| {
            let inside = self.suspects.iter().filter(|s| test.contains(s)).count();
            inside > 0 && inside < self.suspects.len()
        };
        let second = self.with_dependents(&self.suspects[half..]);
        if splits(&second) {
            return Some(second);
        }
        let first = self.with_dependents(&self.suspects[..half]);
        splits(&first).then_some(first)
    }

    /// The most starts a search of this size takes: the first, one per halving, and a few for
    /// what needs another mod.
    pub fn max_starts(&self) -> u32 {
        let halvings = usize::BITS - self.units.len().leading_zeros();
        1 + 2 * halvings + 2
    }

    /// Starts still to come, about (shown as "about N more").
    pub fn starts_left(&self) -> u32 {
        if self.outcome.is_some() {
            return 0;
        }
        if self.starts == 0 {
            // Without all of them, then one per halving.
            return 1 + (usize::BITS - self.units.len().saturating_sub(1).leading_zeros());
        }
        let halvings = usize::BITS - self.suspects.len().saturating_sub(1).leading_zeros();
        halvings.max(1)
    }

    /// A start's result: `crashed` again with the test's units set aside, or opened. Narrows the
    /// suspects and picks the next test, or ends the search.
    pub fn record(&mut self, crashed: bool) {
        if self.outcome.is_some() {
            return;
        }
        self.starts += 1;
        self.last_crashed = Some(crashed);
        let tested: HashSet<usize> = self.test.iter().copied().collect();
        if self.starts == 1 && tested.len() == self.units.len() && crashed {
            self.outcome = Some(Outcome::NotInMods);
            return;
        }
        self.suspects
            .retain(|suspect| tested.contains(suspect) != crashed);
        self.outcome = match self.suspects.len() {
            0 => Some(Outcome::Unclear),
            1 => Some(Outcome::Found {
                unit: self.suspects[0],
            }),
            _ if self.starts >= self.max_starts() => Some(Outcome::Unclear),
            _ => match self.next_test() {
                Some(test) => {
                    self.test = test;
                    None
                }
                None => Some(Outcome::Unclear),
            },
        };
    }

    /// The files the next start goes without (none once the search ended).
    pub fn wanted_off(&self) -> Vec<String> {
        if self.outcome.is_some() {
            return Vec::new();
        }
        self.test
            .iter()
            .filter_map(|&unit| self.units.get(unit))
            .map(|unit| unit.file.clone())
            .collect()
    }

    /// The unit the search found.
    pub fn found(&self) -> Option<&Unit> {
        match self.outcome {
            Some(Outcome::Found { unit }) => self.units.get(unit),
            _ => None,
        }
    }

    /// Puts the mods folder in the state the next start needs: the test's files set aside, the
    /// others this search set aside back. The state is saved before any rename, listing every
    /// file that may be renamed, and again after.
    pub async fn apply(&mut self, path: &Path) -> Result<()> {
        let target = self.wanted_off();
        let mut journal = self.off.clone();
        for file in &target {
            if !journal.contains(file) {
                journal.push(file.clone());
            }
        }
        let staged = Self {
            off: journal.clone(),
            ..self.clone()
        };
        staged.save(path).await?;
        let mut now_off = Vec::new();
        for file in journal {
            let on = self.mods_dir.join(&file);
            let off = self.mods_dir.join(format!("{file}{DISABLED}"));
            if target.contains(&file) {
                if on.is_file() && !off.exists() {
                    set_enabled(&on, false).await?;
                    now_off.push(file);
                } else if off.is_file() && self.off.contains(&file) {
                    now_off.push(file);
                }
            } else if off.is_file() && !on.exists() {
                set_enabled(&off, true).await?;
            }
        }
        self.off = now_off;
        self.save(path).await
    }

    /// Ends the search at `path`: every file it set aside comes back, except `keep_off` (the
    /// culprit the player keeps off). The state file goes. `None` without a search.
    pub async fn restore(path: &Path, keep_off: Option<&str>) -> Result<Option<Self>> {
        let Some(search) = Self::load(path).await else {
            return Ok(None);
        };
        for file in &search.off {
            if keep_off == Some(file.as_str()) {
                continue;
            }
            let on = search.mods_dir.join(file);
            let off = search.mods_dir.join(format!("{file}{DISABLED}"));
            if off.is_file()
                && !on.exists()
                && let Err(error) = set_enabled(&off, true).await
            {
                tracing::warn!(%error, file, "a mod the crash search set aside did not come back");
            }
        }
        match tokio::fs::remove_file(path).await {
            Ok(()) => {}
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
            Err(error) => return Err(Error::io(path, error)),
        }
        Ok(Some(search))
    }

    /// The search at `path`; `None` when there is none or it cannot be read (a newer schema).
    pub async fn load(path: &Path) -> Option<Self> {
        let bytes = tokio::fs::read(path).await.ok()?;
        match serde_json::from_slice::<Self>(&bytes) {
            Ok(search) if search.schema == SCHEMA => Some(search),
            Ok(_) => None,
            Err(error) => {
                tracing::warn!(path = %path.display(), %error, "ignoring an unreadable crash search");
                None
            }
        }
    }

    pub async fn save(&self, path: &Path) -> Result<()> {
        let bytes = serde_json::to_vec(self).map_err(|e| Error::json("crash search", e))?;
        if let Some(parent) = path.parent() {
            tokio::fs::create_dir_all(parent)
                .await
                .map_err(|e| Error::io(parent, e))?;
        }
        crate::paths::write_atomic(path, &bytes).await
    }
}

#[cfg(test)]
mod tests;
