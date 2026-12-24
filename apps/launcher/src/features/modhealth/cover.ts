// CRASH-2220: a crash the launcher answers by itself. Only for a game that failed to start, once
// until a game works again (`crash-streak.json` keeps it), and only with what is sure and can be
// undone: a library mod that was missing or a damaged file brought back, Forge's loading screen off
// (Mac), or just another start. The player sees one line instead of the crash dialog; when it does
// not work out, the dialog comes with what is left.
import { toast } from "@pl/ui";
import { newJobId, showError } from "@/features/content/jobs";
import { api, type RepairStep } from "@/lib/api";
import i18n from "@/lib/i18n";
import type { CrashInfo } from "@/stores/launch";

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

/** The mods a repair installed, by name, once each. */
export function installedNames(steps: RepairStep[]): string[] {
  return [
    ...new Set(
      steps.filter((s) => s.kind === "fetch" && s.status === "done" && s.name).map((s) => s.name),
    ),
  ];
}

/** The one line of what the launcher did. */
export function coverLine(covered: Covered): string {
  const t = i18n.t.bind(i18n);
  switch (covered.by) {
    case "again":
      return t(covered.files ? "crashEnds.cover.files" : "crashEnds.cover.again");
    case "splash":
      return t("crashEnds.cover.splash");
    case "repair":
      return covered.installed.length > 0
        ? t("crashEnds.cover.installed", { names: covered.installed.join(", ") })
        : t("crashEnds.cover.repaired");
  }
}

async function modFiles(instanceId: string) {
  return (await api.content.scan(instanceId, "mod", false)).entries;
}

/** What the dialog offers when the repair did not work out: the mod off when one is named. */
export function afterFailedRepair(crash: CrashInfo): CrashInfo {
  return crash.turnOff
    ? { ...crash, repairable: false, step: { kind: "turnOff" } }
    : { ...crash, step: { kind: "repair" } };
}

async function repair(crash: CrashInfo, refresh: () => void): Promise<Covered | null> {
  const id = crash.instanceId;
  toast(i18n.t("crashEnds.cover.repairing"), {
    id: COVER_TOAST,
    duration: Number.POSITIVE_INFINITY,
  });
  try {
    const before = new Set((await modFiles(id)).map((entry) => entry.fileName));
    const result = await api.modHealth.repair(id, { kind: "cover" }, newJobId(), () => {});
    const done = result.steps.some((s) => s.status === "done" && s.kind !== "verifyPack");
    const failed = result.steps.some((s) => s.status === "failed");
    if (!done || failed || result.cancelled || result.check.blocking > 0) return null;
    const after = await modFiles(id);
    // The pack's own files stay the pack's (the mod center turns them off).
    const added = after
      .filter((entry) => !before.has(entry.fileName) && !entry.fromPack)
      .map((entry) => entry.fileName);
    // A file that took another's place has no way back by leaving: no "Geri Alın" for it.
    const replaced = [...before].some((file) => !after.some((entry) => entry.fileName === file));
    return {
      by: "repair",
      installed: installedNames(result.steps),
      undo:
        added.length === 0 || replaced
          ? null
          : async () => {
              for (const file of added) await api.content.remove(id, "mod", file);
            },
    };
  } catch {
    return null;
  } finally {
    refresh();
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

/** The game is on screen: its files are in use, so the line goes, with its "Geri Alın". */
export function endCoverLine() {
  toast.dismiss(COVER_TOAST);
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
 * Answers `crash` (its step is `cover`, its game has ended) and tells it in one line. Returns what
 * the dialog should show instead when it could not; `null` when the game can start again.
 */
export async function coverCrash(
  crash: CrashInfo,
  host: {
    /** Stops a start of the instance that is on its way ("Geri Alın"). */
    stop: () => Promise<void>;
    /** The mods folder may have changed: the pages that show it read it again. */
    refresh: () => void;
  },
): Promise<CrashInfo | null> {
  const by = crash.step?.kind === "cover" ? crash.step.by : "again";
  const covered: Covered | null =
    by === "repair"
      ? await repair(crash, host.refresh)
      : by === "splash"
        ? await splashOff(crash)
        : { by: "again", files: crash.kind === "corruptedFiles" };
  if (!covered) {
    toast.dismiss(COVER_TOAST);
    return by === "repair" ? afterFailedRepair(crash) : crash;
  }
  const undo = covered.by === "again" ? null : covered.undo;
  toast(coverLine(covered), {
    id: COVER_TOAST,
    duration: COVER_TOAST_MS,
    action: undo
      ? {
          label: i18n.t("crashEnds.cover.undo"),
          onClick: () => void undoCover(undo, host.stop).finally(host.refresh),
        }
      : undefined,
  });
  return null;
}
