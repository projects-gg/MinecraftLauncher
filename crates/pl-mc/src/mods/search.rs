//! CRASH-HEAL: "Sorunlu Modu Bul". When the same crash keeps coming back before the game gets to
//! play and nothing names its mod, the launcher finds the mod behind it by starting the game
//! without some of the player's own mods, halving the suspects with each start:
//!
//! - the suspects ([`units`]) are the player's own enabled jars, never the official pack's (its
//!   sync owns them) nor a jar a kept one needs (leaving it out would only make another crash), in
//!   dependency order: a library before the mods that need it;
//! - the first start goes without all of them: crashing all the same, the crash is not in them;
//! - then each start leaves out the second half of the suspects and every mod that needs one of
//!   them: crashing the same way again, the culprit is among the mods that stayed; opening, among
//!   those left out;
//! - one suspect left is the culprit ([`Outcome::Found`]).
//!
//! A start never touches the player's own folders: it plays in a folder of its own that the
//! launcher makes for it and deletes after (the game folder without its worlds, its mods without
//! the ones left out). The state file keeps only the plan and what the starts said, so a version
//! switch, a data folder move or a launcher that stopped halfway leaves nothing to put back.

use std::collections::{BTreeSet, HashMap, HashSet};
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::error::{Error, Result};
use crate::mods::check::{FileOrigin, FileOrigins};
use crate::mods::scan::{ModSnapshot, RelationKind, ScannedJar};

/// The state file of a search, beside the instance's mod history.
pub const SEARCH_FILE: &str = "crash-search.json";
/// 2: starts play in a folder of their own (1 renamed jars in the player's mods folder).
const SCHEMA: u32 = 2;
/// A start that stays on screen this long past the moment the crash came, without crashing, got
/// past it.
const PAST_THE_CRASH_SECS: u64 = 15;
/// ...and this long at least.
const MIN_OPEN_SECS: u64 = 20;
/// Starts in a row that crash another way end the search: they no longer test the crash.
const OTHER_CRASHES: u32 = 2;

/// Where an instance keeps its search.
pub fn search_path(instance_dir: &Path) -> PathBuf {
    instance_dir.join(".launcher").join(SEARCH_FILE)
}

/// One of the player's own jars the search may leave out.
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
    /// The starts did not agree (the crash needs two mods together, came and went, or the starts
    /// crashed another way).
    Unclear,
}

/// What one start said.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Said {
    /// It crashed the same way again.
    Crashed,
    /// It got past the moment the crash came and closed without one.
    Opened,
    /// It closed (or froze) before it got that far: the same start again.
    Early,
    /// It crashed another way: the same start again; [`OTHER_CRASHES`] in a row end the search.
    Other,
}

/// A search in progress or ended (its state file).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Search {
    pub schema: u32,
    /// The Minecraft version whose mods these are.
    pub minecraft: String,
    /// The crash looked for, in the launcher's closed words (its kind, its error and where the
    /// game was): a start's crash counts only when it is the same ([`Search::same_crash`]).
    pub shape: String,
    /// How long the crashing game had been on screen when it crashed (seconds; 0 before its
    /// window showed).
    pub crashed_after_secs: u64,
    pub units: Vec<Unit>,
    /// Units that may still be the culprit, in order.
    pub suspects: Vec<usize>,
    /// Units the next start goes without.
    pub test: Vec<usize>,
    /// Starts whose result counted.
    pub starts: u32,
    /// What the last start said.
    #[serde(default)]
    pub last: Option<Said>,
    /// Starts in a row that crashed another way.
    #[serde(default)]
    pub other_crashes: u32,
    pub outcome: Option<Outcome>,
}

/// The jars a search may leave out: the player's own enabled jars (not the official pack's, not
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
    /// A search for the crash `shape` over `units` ([`units`]); `None` without any. Its first
    /// start goes without all of them.
    pub fn new(
        minecraft: &str,
        shape: &str,
        crashed_after_secs: u64,
        units: Vec<Unit>,
    ) -> Option<Self> {
        if units.is_empty() {
            return None;
        }
        let all: Vec<usize> = (0..units.len()).collect();
        Some(Self {
            schema: SCHEMA,
            minecraft: minecraft.to_owned(),
            shape: shape.to_owned(),
            crashed_after_secs,
            units,
            suspects: all.clone(),
            test: all,
            starts: 0,
            last: None,
            other_crashes: 0,
            outcome: None,
        })
    }

    /// The units of `set` and every unit that needs one of them.
    pub fn with_dependents(&self, set: &[usize]) -> Vec<usize> {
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

    /// The next start's left-out units: the second half of the suspects with what needs them,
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

    /// How long a start has to stay on screen without crashing to count as opened: a while past
    /// the moment the crash came.
    pub fn open_after_secs(&self) -> u64 {
        (self.crashed_after_secs + PAST_THE_CRASH_SECS).max(MIN_OPEN_SECS)
    }

    /// Whether a start's crash (its shape, as for [`Search::shape`]) is the one looked for.
    pub fn same_crash(&self, shape: &str) -> bool {
        self.shape.is_empty() || self.shape == shape
    }

    /// A start's result. A crash the same way or a start that opened narrows the suspects and
    /// picks the next test, or ends the search; a start that said nothing is played again, and
    /// starts that keep crashing another way end it as unclear.
    pub fn record(&mut self, said: Said) {
        if self.outcome.is_some() {
            return;
        }
        self.last = Some(said);
        let crashed = match said {
            Said::Early => return,
            Said::Other => {
                self.other_crashes += 1;
                if self.other_crashes >= OTHER_CRASHES {
                    self.outcome = Some(Outcome::Unclear);
                }
                return;
            }
            Said::Crashed => true,
            Said::Opened => false,
        };
        self.other_crashes = 0;
        self.starts += 1;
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
    pub fn left_out(&self) -> HashSet<String> {
        if self.outcome.is_some() {
            return HashSet::new();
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

    /// The unit the search found and every unit that needs it (they cannot run without it), the
    /// found one first.
    pub fn found_with_dependents(&self) -> Vec<&Unit> {
        let Some(Outcome::Found { unit }) = self.outcome else {
            return Vec::new();
        };
        let mut places = self.with_dependents(&[unit]);
        places.sort_by_key(|&place| place != unit);
        places
            .into_iter()
            .filter_map(|place| self.units.get(place))
            .collect()
    }

    /// The search at `path`; `None` when there is none or it cannot be read (another schema).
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

    /// Removes the search at `path` (nothing to put back: its starts touched no file of the
    /// player's).
    pub async fn remove(path: &Path) -> Result<()> {
        match tokio::fs::remove_file(path).await {
            Ok(()) => Ok(()),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(()),
            Err(error) => Err(Error::io(path, error)),
        }
    }
}

#[cfg(test)]
mod tests;
