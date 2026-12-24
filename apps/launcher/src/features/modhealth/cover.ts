// CRASH-2220: a crash the launcher answers by itself. Only for a game that failed to start, once
// until a game works again (`crash-streak.json` keeps it), and only with what is sure and can be
// undone: a library mod that was missing or a damaged file brought back, Forge's loading screen off
// (Mac), or just another start. The player sees one line instead of the crash dialog; when it does
// not work out, the dialog comes with what is left. The line goes while that next game is on screen
// (its files are in use) and is back with "Geri Alın" when it ends.
import { toast } from "@pl/ui";
import { newJobId, showError } from "@/features/content/jobs";
import { api, type RepairStep } from "@/lib/api";
import i18n from "@/lib/i18n";
import type { CrashInfo } from "@/stores/launch";
import { repairPercent } from "./use-repair";

/** One line at a time, in the same place. */
const COVER_TOAST = "crash-cover";
/** Long enough to be read and undone while the game prepares and opens. */
const COVER_TOAST_MS = 20_000;
/** A game that "Geri Alın" stops needs a moment to end before its files can change. */
const UNDO_TRIES = 8;
const UNDO_WAIT_MS = 700;

/** What the launcher did, for its line. */
export type Covered =
  | { by: "again"; files: boolean }
  | { by: "splash"; undo: () => Promise<void> }
  | { by: "repair"; installed: string[]; undo: (() => Promise<void>) | null };

/** The launch the crash came from, as the launch store follows it. */
export interface CoverHost {
  /** The game's window had shown before it crashed. */
  shown: boolean;
  /** The launch still goes on: "İptal", or another launch, ends it. */
  going: () => boolean;
  /** Calls `then` once it does not; returns how to stop listening. */
  whenStopped: (then: () => void) => () => void;
  /** How far the change is, 0–100, for the bar. */
  progress: (percent: number) => void;
  /** Stops a start of the instance that is on its way ("Geri Alın"). */
  stop: () => Promise<void>;
  /** The mods folder may have changed: the pages that show it read it again. */
  refresh: () => void;
}

/** The line of an answered crash, for the game that starts next. */
export interface CoverLine {
  /** That game is on screen: its files are in use, so the line goes, with its "Geri Alın". */
  onScreen: () => void;
  /** It ended, or never came (stopped, failed): what the launcher changed can still be undone. */
  ended: () => void;
}

/** The mods a repair installed, by name, once each. */
export function installedNames(steps: RepairStep[]): string[] {
  return [
    ...new Set(
      steps.filter((s) => s.kind === "fetch" && s.status === "done" && s.name).map((s) => s.name),
    ),
  ];
}

/** The one line of what the launcher did. `shown`: the game had been on screen. */
export function coverLine(covered: Covered, shown: boolean): string {
  const t = i18n.t.bind(i18n);
  switch (covered.by) {
    case "again":
      if (covered.files) return t("crashEnds.cover.files");
      return t(shown ? "crashEnds.cover.closed" : "crashEnds.cover.again");
    case "splash":
      return t("crashEnds.cover.splash");
    case "repair":
      return covered.installed.length > 0
        ? t("crashEnds.cover.installed", { names: covered.installed.join(", ") })
        : t("crashEnds.cover.repaired");
  }
}

/** The same once no game starts by itself any more; empty when nothing changed. */
function changeLine(covered: Covered): string {
  switch (covered.by) {
    case "again":
      return "";
    case "splash":
      return i18n.t("crashEnds.splashDone");
    case "repair":
      return covered.installed.length > 0
        ? i18n.t("crashEnds.cover.added", { names: covered.installed.join(", ") })
        : "";
  }
}

/**
 * What the dialog offers when the repair did not work out: the mod off when one is named, but
 * "Onarın" again when the same repair may work `later` (`repairable`: it was never really tried).
 */
export function afterFailedRepair(crash: CrashInfo, later: boolean): CrashInfo {
  return crash.turnOff && !later
    ? { ...crash, repairable: false, step: { kind: "turnOff" } }
    : { ...crash, step: { kind: "repair" } };
}

/** The crash is over a mod that is not there, not over a damaged file. */
function missesMod(crash: CrashInfo): boolean {
  return (
    crash.kind === "missingDependency" ||
    crash.suspects.some((s) => s.reason === "missing" || s.reason === "requiresMissing")
  );
}

/** A repair that did not help. `later`: the same one may work in a moment. */
interface Failed {
  later: boolean;
}

/** Why a step only failed for now (Rust: `StepNote::passes`): no network, a file in use, a full disk. */
const PASSES = new Set<RepairStep["note"]>(["offline", "busy"]);

async function repair(crash: CrashInfo, host: CoverHost): Promise<Covered | Failed> {
  const id = crash.instanceId;
  // "Oyun açılamadı" only for a game whose window never came.
  const missing = missesMod(crash) && !host.shown;
  toast(i18n.t(missing ? "crashEnds.cover.repairing" : "crashEnds.cover.repairingFiles"), {
    id: COVER_TOAST,
    duration: Number.POSITIVE_INFINITY,
  });
  const job = newJobId();
  const stop = () => void api.modHealth.cancel(job).catch(() => {});
  // "İptal" may have come before anyone listened.
  if (!host.going()) return { later: true };
  const unwatch = host.whenStopped(stop);
  let percent = 0;
  try {
    // Only what the repair brought is its own to take back (`added`): not the pack's files, not one
    // in a damaged file's place, not a jar the player put there meanwhile.
    const { added, ...result } = await api.modHealth.repair(id, { kind: "cover" }, job, (p) => {
      // A stop the launcher heard before it knew the job.
      if (!host.going()) return stop();
      percent = Math.max(percent, repairPercent(p));
      host.progress(percent);
    });
    const done = result.steps.some((s) => s.status === "done" && s.kind !== "verifyPack");
    const failed = result.steps.filter((s) => s.status === "failed");
    if (!done || failed.length > 0 || result.cancelled || result.check.blocking > 0) {
      // The repair takes back what it added by itself; what it could not is tried once more.
      for (const file of added) await api.content.remove(id, "mod", file);
      return { later: failed.length > 0 && failed.every((s) => PASSES.has(s.note)) };
    }
    return {
      by: "repair",
      installed: installedNames(result.steps),
      undo:
        added.length === 0
          ? null
          : async () => {
              for (const file of added) await api.content.remove(id, "mod", file);
            },
    };
  } catch {
    // It did not run to its end (no internet, a file in use): nothing says it would not help.
    return { later: true };
  } finally {
    unwatch();
    host.refresh();
  }
}

async function splashOff(crash: CrashInfo): Promise<Covered | null> {
  const id = crash.instanceId;
  try {
    const done = await api.modHealth.crashOptionsFix(id, "splash");
    if (!done) return { by: "again", files: false };
    return {
      by: "splash",
      undo: async () => {
        await api.modHealth.crashOptionsUndo(id, done.fix, done.backup);
      },
    };
  } catch {
    return null;
  }
}

/** "Geri Alın": the start it began stops, then the change goes. */
async function undoCover(undo: () => Promise<void>, stop: () => Promise<void>) {
  await stop();
  for (let left = UNDO_TRIES; ; left -= 1) {
    try {
      await undo();
      toast.success(i18n.t("crashEnds.cover.undone"));
      return;
    } catch (error) {
      if (left <= 1) {
        showError(error);
        return;
      }
      await new Promise((resolve) => setTimeout(resolve, UNDO_WAIT_MS));
    }
  }
}

/**
 * Answers `crash` (its step is `cover`, its game has ended) and tells it in one line, for the game
 * the host starts next. Else what the dialog should show instead. Once the launch no longer goes on
 * ("İptal"), the line only tells what changed.
 */
export async function coverCrash(
  crash: CrashInfo,
  host: CoverHost,
): Promise<{ line: CoverLine } | { dialog: CrashInfo }> {
  const by = crash.step?.kind === "cover" ? crash.step.by : "again";
  const covered: Covered | Failed | null =
    by === "repair"
      ? await repair(crash, host)
      : by === "splash"
        ? await splashOff(crash)
        : { by: "again", files: crash.kind === "corruptedFiles" };
  if (!covered || "later" in covered) {
    toast.dismiss(COVER_TOAST);
    return { dialog: covered ? afterFailedRepair(crash, covered.later) : crash };
  }
  const change = covered.by === "again" ? null : covered.undo;
  let undone = false;
  const undo =
    change &&
    (() => {
      undone = true;
      void undoCover(change, host.stop).finally(host.refresh);
    });
  const tell = (line: string) =>
    toast(line, {
      id: COVER_TOAST,
      duration: COVER_TOAST_MS,
      action: undo ? { label: i18n.t("crashEnds.cover.undo"), onClick: undo } : undefined,
    });
  const changed = changeLine(covered);
  if (host.going()) tell(coverLine(covered, host.shown));
  else if (changed) tell(changed);
  else toast.dismiss(COVER_TOAST);
  return {
    line: {
      onScreen: () => toast.dismiss(COVER_TOAST),
      ended: () => {
        if (undone) return;
        if (undo && changed) tell(changed);
        else toast.dismiss(COVER_TOAST);
      },
    },
  };
}
