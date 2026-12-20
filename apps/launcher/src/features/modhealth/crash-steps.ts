import type { TFunction } from "i18next";
import type { CrashStep } from "@/bindings";
import type {
  CrashKind,
  OptionsFix,
  OptionsFixDone,
  OptionsFixOffer,
} from "@/lib/api/modhealth-types";

/**
 * CRASH-ENDS: the crash dialog's next step. A crash told before the launcher said it (an older
 * view) offers what it offered then: its change to the game's options, the search, else playing
 * again.
 */
export function crashStep(crash: {
  step?: CrashStep | null;
  optionsFix?: OptionsFixOffer | null;
  search?: boolean;
}): CrashStep {
  if (crash.step) return crash.step;
  if (crash.optionsFix) return { kind: "options", ...crash.optionsFix };
  if (crash.search) return { kind: "search" };
  return { kind: "playAgain", left: null };
}

/** The button that makes a change to the game's options. */
export function optionsLabel(t: TFunction, fix: OptionsFix, count: number): string {
  switch (fix) {
    case "packs":
      return t("crashJava.packsOff", { count });
    case "mipmaps":
      return t("crashJava.mipmapsOff");
    case "shader":
      return t("crashEnds.shaderOff");
    case "viewDistance":
      return t("crashEnds.viewOff");
  }
}

/** What the dialog says once the change is made. */
export function optionsDoneText(t: TFunction, done: OptionsFixDone): string {
  switch (done.fix) {
    case "packs":
      return t("crashJava.packsDone", { count: done.count });
    case "mipmaps":
      return t("crashJava.mipmapsDone");
    case "shader":
      return t("crashEnds.shaderDone");
    case "viewDistance":
      return t("crashEnds.viewDone", { count: done.count });
  }
}

/**
 * The line the step says in place of the crash's hint, when the kind's own words do not lead to
 * it: what is left to the player, a damaged file behind a crash that keeps coming back, the packs
 * behind one that named nothing, what a lighter game saves of the memory that ran out, a game too
 * heavy for the computer.
 * `null`: the kind's (or its advice's) own words.
 */
export function stepHint(
  t: TFunction,
  kind: CrashKind | undefined,
  step: CrashStep,
): string | null {
  switch (step.kind) {
    case "playAgain": {
      if (!step.left) return null;
      const left = t(`crashEnds.left.${step.left}`);
      // A crash with no name of its own that ended in the drawing says why the driver.
      return kind === "unknown" && (step.left === "driver" || step.left === "macUpdate")
        ? `${t("crashEnds.drawing")} ${left}`
        : left;
    }
    case "files":
      return t("crashEnds.filesLead");
    case "options": {
      // Memory that ran out: what this change saves. A freeze or a driver crash: the game was too
      // heavy.
      const lighter = t(`crashEnds.memoryLead.${step.fix}`);
      if (kind === "outOfMemory") return `${t("crashEnds.noMoreMemory")} ${lighter}`;
      if (kind === "memoryReserve") return lighter;
      if (kind === "notResponding" || kind === "graphicsDriver") return t("crashEnds.heavyLead");
      if (
        step.fix === "packs" &&
        (kind === "unknown" || kind === "modCrash" || kind === "modError")
      )
        return t("crashEnds.packsLead");
      return null;
    }
    default:
      return null;
  }
}
