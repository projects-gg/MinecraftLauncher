import type { TFunction } from "i18next";
import type { CrashAdvice, CrashStep } from "@/bindings";
import type {
  CrashKind,
  GraphicsVendor,
  OptionsFix,
  OptionsFixDone,
  OptionsFixOffer,
  RepairStep,
} from "@/lib/api/modhealth-types";

/**
 * CRASH-ENDS: the crash dialog's next step. A crash told before the launcher said it (an older
 * view) offers what it offered then: its change to the game's options, the search, else playing
 * again. A crash the launcher could not answer by itself (`cover`, cover.ts) offers the same thing
 * as a button.
 */
export function crashStep(crash: {
  step?: CrashStep | null;
  optionsFix?: OptionsFixOffer | null;
  search?: boolean;
}): CrashStep {
  if (crash.step?.kind === "cover") {
    if (crash.step.by === "repair") return { kind: "repair" };
    if (crash.optionsFix) return { kind: "options", ...crash.optionsFix };
    return { kind: "playAgain", left: null };
  }
  if (crash.step) return crash.step;
  if (crash.optionsFix) return { kind: "options", ...crash.optionsFix };
  if (crash.search) return { kind: "search" };
  return { kind: "playAgain", left: null };
}

/** The card makers' own driver pages: each finds the driver of the player's card. */
export const DRIVER_PAGES: Record<GraphicsVendor, { name: string; url: string }> = {
  nvidia: { name: "NVIDIA", url: "https://www.nvidia.com/en-us/drivers/" },
  amd: { name: "AMD", url: "https://www.amd.com/en/support/download/drivers.html" },
  intel: { name: "Intel", url: "https://www.intel.com/content/www/us/en/support/detect.html" },
};

/** The dialog tells the player to update the graphics driver, with nothing else to press first. */
export function saysDriver(
  kind: CrashKind | undefined,
  step: CrashStep,
  advice: CrashAdvice | null | undefined,
): boolean {
  if (step.kind !== "playAgain") return false;
  if (step.left) return step.left === "driver";
  return kind === "graphicsDriver" || advice === "driverCrash" || advice === "driverOrOverlay";
}

/** A repair turned `file` off or put another version in its place: it cannot go off any more. */
export function repairChanged(file: string | undefined, steps: RepairStep[] | undefined): boolean {
  return Boolean(
    file &&
      steps?.some(
        (s) =>
          s.status === "done" &&
          (s.kind === "disable" || s.kind === "disableOld" || s.kind === "update") &&
          s.key.endsWith(`:${file}`),
      ),
  );
}

/** The repair tried and nothing came through: it must not say the mods are repaired. */
export function repairFailed(steps: RepairStep[] | undefined): boolean {
  return Boolean(
    steps?.some((s) => s.status === "failed") && !steps.some((s) => s.status === "done"),
  );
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
    case "soundDevice":
      return t("crashEnds.soundOff");
    case "splash":
      return t("crashEnds.splashOff");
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
    case "soundDevice":
      return t("crashEnds.soundDone");
    case "splash":
      return t("crashEnds.splashDone");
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
  /** Whose driver it is, when known: the line says where to get it. */
  vendor?: string | null,
): string | null {
  switch (step.kind) {
    case "playAgain": {
      if (!step.left) return null;
      const left =
        step.left === "driver" && vendor
          ? t("crashEnds.driverHow", { vendor })
          : t(`crashEnds.left.${step.left}`);
      // A crash with no name of its own that ended in the drawing says why the driver.
      return kind === "unknown" && (step.left === "driver" || step.left === "macUpdate")
        ? `${t("crashEnds.drawing")} ${left}`
        : left;
    }
    case "files":
      return t("crashEnds.filesLead");
    case "turnOff":
      // The kind's own words say to make the graphics lighter.
      return kind === "notResponding" ? t("crashEnds.frozenLead") : null;
    case "options": {
      // Their own words (`crashNative`) lead to them.
      if (step.fix === "soundDevice" || step.fix === "splash") return null;
      // Memory that ran out: what this change saves. A freeze or a driver crash: the game was too
      // heavy.
      const lighter = t(`crashEnds.memoryLead.${step.fix}`);
      if (kind === "outOfMemory") return `${t("crashEnds.noMoreMemory")} ${lighter}`;
      if (kind === "memoryReserve") return lighter;
      // The driver failed on the shader's own programs, or while one was on.
      if (kind === "graphicsDriver" && step.fix === "shader") return t("crashEnds.shaderLead");
      if (kind === "notResponding" || kind === "graphicsDriver") return t("crashEnds.heavyLead");
      if (step.fix === "mipmaps" && kind !== "texturesTooLarge") return t("crashEnds.mipmapsLead");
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
