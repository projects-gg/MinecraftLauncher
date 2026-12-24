//! What the mods folder says about a crash: which one-press fixes the crash dialog can offer for
//! it. Read from the diagnosis [`attribute_crash`](super::attribute_crash) went through, so the
//! whole way from a crash's output to the dialog's step ([`super::next_step`]) is this crate's.

use std::collections::HashSet;

use super::{CrashDiagnosis, CrashKind, CrashSuspect, SuspectReason, trace};
use crate::mods::apply::step_key;
use crate::mods::check::ModCheckReport;
use crate::mods::repair::{RepairAction, RepairContext, RepairPlan, plan_repair};
use crate::mods::scan::{ModSnapshot, RelationKind};

/// The fixes the crash's mods allow.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ModAnswer {
    /// "Onarın" has something to do.
    pub repair: bool,
    /// ... for this crash, and only brings back what is missing or damaged: a library the launcher
    /// knows, the very version of a file whose download broke. Nothing the player chose changes.
    pub repair_sure: bool,
    /// The file "Bu Modu Kapatın" turns off: the mod the crash itself names, never one other mods
    /// need.
    pub turn_off: Option<String>,
    /// Other mods need every mod the crash itself names: with one alone off, the game would not
    /// start, so nothing goes off.
    pub turn_off_needed: bool,
    /// The mod only the crash's stack points at: it goes off when the crash comes back. Never a
    /// mod other mods need, and never one that only carries their code.
    pub turn_off_weak: Option<String>,
    /// "Yeniden Yükleyin" makes sense.
    pub reinstall: bool,
}

impl ModAnswer {
    /// The file "Bu Modu Kapatın" names for a crash that came `repeated` times in a row: the mod
    /// the crash itself names, from the second time the one only its stack points at, else
    /// `changed` (a mod that changed since the last game that worked and cannot go back). Never
    /// one other mods need, and none at all when the crash names only such mods.
    pub fn turns_off(
        &self,
        repeated: u32,
        changed: Option<&str>,
        mods: &ModSnapshot,
    ) -> Option<String> {
        if self.turn_off_needed {
            return None;
        }
        self.turn_off
            .clone()
            .or_else(|| self.turn_off_weak.clone().filter(|_| repeated >= 2))
            .or_else(|| {
                changed
                    .filter(|file| !needed(file, mods))
                    .map(str::to_owned)
            })
    }
}

/// Steps worth a button: anything beyond the plain pack check, not all tried already.
pub fn repairable(plan: &RepairPlan, tried: &HashSet<String>) -> bool {
    plan.steps.iter().any(|s| {
        !matches!(s.action, RepairAction::VerifyPackFiles) && !tried.contains(&step_key(&s.action))
    })
}

/// The crash itself asks for the repair, and every step only brings back what is missing or damaged.
fn sure(plan: &RepairPlan) -> bool {
    plan.steps.iter().any(|s| s.from_crash)
        && plan.steps.iter().all(|s| s.action.only_brings_back())
}

/// Reasons strong enough to offer "Bu modu kapat" for the mod. A mod that needs one that is not
/// installed goes off too (CRASH-HEAL: when "Onar" cannot fetch what it needs, the game still opens
/// without it).
fn turn_off_reason(reason: SuspectReason) -> bool {
    matches!(
        reason,
        SuspectReason::RequiresMissing
            | SuspectReason::MixinFailed
            | SuspectReason::LoadingFailed
            | SuspectReason::NamedInReport
            | SuspectReason::Incompatible
            | SuspectReason::DeclaresIncompatible
            | SuspectReason::IncompatibleMinecraft
            | SuspectReason::CorruptFile
            | SuspectReason::SkipsLoading
    )
}

fn mod_crash(kind: CrashKind) -> bool {
    matches!(
        kind,
        CrashKind::IncompatibleMods
            | CrashKind::MissingDependency
            | CrashKind::DuplicateMods
            | CrashKind::ModError
            | CrashKind::ModCrash
    )
}

/// Another mod that is on needs one of the jar's: without it the game would not start.
fn needed(file: &str, mods: &ModSnapshot) -> bool {
    let Some(jar) = mods.by_file(file) else {
        return false;
    };
    mods.enabled()
        .filter(|other| other.file_name != jar.file_name)
        .flat_map(|other| other.contents.all_mods())
        .flat_map(|m| &m.relations)
        .filter(|relation| relation.kind == RelationKind::Depends)
        .any(|relation| jar.contents.all_mods().any(|m| m.answers_to(&relation.id)))
}

/// The mod only carries other mods' code (Fabric API's events, a config screen library).
fn carrier(suspect: &CrashSuspect) -> bool {
    suspect
        .mod_id
        .as_deref()
        .is_some_and(|id| trace::StackMod::Id(id.to_owned()).carrier())
}

/// The fixes an attributed crash's mods allow (see the module). `tried`: repair steps that failed
/// before.
pub fn mods_answer(
    diagnosis: &CrashDiagnosis,
    mods: &ModSnapshot,
    report: &ModCheckReport,
    ctx: &RepairContext<'_>,
    tried: &HashSet<String>,
) -> ModAnswer {
    let plan = plan_repair(ctx, Some(report), Some(diagnosis));
    let repair = repairable(&plan, tried);
    let enabled = |suspect: &CrashSuspect| {
        let jar = mods
            .by_file(suspect.file.as_deref()?)
            .filter(|j| j.enabled)?;
        Some(jar.file_name.clone())
    };
    let named: Vec<String> = diagnosis
        .suspects
        .iter()
        .filter(|s| turn_off_reason(s.reason))
        .filter_map(enabled)
        .collect();
    let alone = named.iter().find(|file| !needed(file, mods));
    ModAnswer {
        repair,
        repair_sure: repair && sure(&plan),
        turn_off_needed: alone.is_none() && !named.is_empty(),
        turn_off: alone.cloned(),
        turn_off_weak: diagnosis
            .suspects
            .iter()
            .filter(|s| s.reason == SuspectReason::InStackTrace && !carrier(s))
            .filter_map(enabled)
            .find(|file| !needed(file, mods)),
        reinstall: !mods.jars.is_empty()
            && (mod_crash(diagnosis.kind)
                || (matches!(
                    diagnosis.kind,
                    CrashKind::Unknown | CrashKind::CorruptedFiles
                ) && !diagnosis.suspects.is_empty())),
    }
}
