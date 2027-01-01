import type { TFunction } from "i18next";
import { describe, expect, it } from "vitest";
import {
  crashStep,
  optionsDoneText,
  optionsLabel,
  repairChanged,
  repairFailed,
  saysDriver,
  stepHint,
} from "./crash-steps";

// The key and its values, as the dialog would look them up.
const t = ((key: string, values?: Record<string, unknown>) =>
  values ? `${key} ${JSON.stringify(values)}` : key) as unknown as TFunction;

describe("crashStep", () => {
  it("takes the launcher's step, else what an older view offered", () => {
    expect(crashStep({ step: { kind: "files" } })).toEqual({ kind: "files" });
    expect(crashStep({ optionsFix: { fix: "packs", count: 2 } })).toEqual({
      kind: "options",
      fix: "packs",
      count: 2,
    });
    expect(crashStep({ search: true })).toEqual({ kind: "search" });
    expect(crashStep({})).toEqual({ kind: "playAgain", left: null });
  });

  it("offers as a button what the launcher could not do by itself", () => {
    expect(crashStep({ step: { kind: "cover", by: "repair" } })).toEqual({ kind: "repair" });
    expect(
      crashStep({
        step: { kind: "cover", by: "splash" },
        optionsFix: { fix: "splash", count: 1 },
      }),
    ).toEqual({ kind: "options", fix: "splash", count: 1 });
    expect(crashStep({ step: { kind: "cover", by: "again" } })).toEqual({
      kind: "playAgain",
      left: null,
    });
  });
});

describe("options", () => {
  it("names each change and what it did", () => {
    expect(optionsLabel(t, "packs", 3)).toBe('crashJava.packsOff {"count":3}');
    expect(optionsLabel(t, "mipmaps", 4)).toBe("crashJava.mipmapsOff");
    expect(optionsLabel(t, "shader", 1)).toBe("crashEnds.shaderOff");
    expect(optionsLabel(t, "viewDistance", 8)).toBe("crashEnds.viewOff");
    expect(optionsDoneText(t, { fix: "viewDistance", backup: "x", count: 6 })).toBe(
      'crashEnds.viewDone {"count":6}',
    );
    expect(optionsDoneText(t, { fix: "shader", backup: "", count: 1 })).toBe(
      "crashEnds.shaderDone",
    );
  });
});

describe("repairChanged", () => {
  const step = (key: string, kind: "disable" | "update" | "redownload", status = "done") =>
    ({ key, kind, name: "Sodium", status }) as Parameters<typeof repairChanged>[1] extends
      | (infer Step)[]
      | undefined
      ? Step
      : never;

  it("knows the crash's mod by its file once the repair turned it off or updated it", () => {
    const file = "sodium.jar";
    expect(repairChanged(file, [step("disable:sodium.jar", "disable")])).toBe(true);
    expect(repairChanged(file, [step("update:sodium.jar", "update")])).toBe(true);
    expect(repairChanged(file, [step("update:sodium.jar", "update", "failed")])).toBe(false);
    expect(repairChanged(file, [step("redownload:sodium.jar", "redownload")])).toBe(false);
    expect(repairChanged(file, [step("disable:indium.jar", "disable")])).toBe(false);
    expect(repairChanged(undefined, [step("disable:sodium.jar", "disable")])).toBe(false);
  });

  it("failed once a step did and none came through", () => {
    const failed = step("update:sodium.jar", "update", "failed");
    const skipped = step("update:iris.jar", "update", "skipped");
    expect(repairFailed([failed])).toBe(true);
    expect(repairFailed([failed, skipped])).toBe(true);
    expect(repairFailed([failed, step("disable:iris.jar", "disable")])).toBe(false);
    // Nothing had to be done after all.
    expect(repairFailed([skipped])).toBe(false);
    expect(repairFailed(undefined)).toBe(false);
  });
});

describe("the graphics driver", () => {
  it("gets its maker's page where the dialog says to update it", () => {
    const left = { kind: "playAgain", left: "driver" } as const;
    const none = { kind: "playAgain", left: null } as const;
    expect(saysDriver("unknown", left, null)).toBe(true);
    expect(saysDriver("graphicsDriver", none, null)).toBe(true);
    expect(saysDriver("unknown", none, "driverOrOverlay")).toBe(true);
    expect(saysDriver("modCrash", none, null)).toBe(false);
    expect(saysDriver("graphicsDriver", { kind: "files" }, null)).toBe(false);
    expect(stepHint(t, "unknown", left, "AMD")).toBe(
      'crashEnds.drawing crashEnds.driverHow {"vendor":"AMD"}',
    );
  });
});

describe("stepHint", () => {
  it("says what is left in place of the kind's words", () => {
    expect(stepHint(t, "unknown", { kind: "playAgain", left: "support" })).toBe(
      "crashEnds.left.support",
    );
    expect(stepHint(t, "texturesTooLarge", { kind: "playAgain", left: "driver" })).toBe(
      "crashEnds.left.driver",
    );
    // A crash with no name says why the driver.
    expect(stepHint(t, "unknown", { kind: "playAgain", left: "driver" })).toBe(
      "crashEnds.drawing crashEnds.left.driver",
    );
    expect(stepHint(t, "unknown", { kind: "playAgain", left: "ownMods" })).toBe(
      "crashEnds.left.ownMods",
    );
    // The first time the kind's own words say it.
    expect(stepHint(t, "unknown", { kind: "playAgain", left: null })).toBeNull();
  });

  it("leads to a step the kind's words do not name", () => {
    expect(stepHint(t, "unknown", { kind: "files" })).toBe("crashEnds.filesLead");
    // TELEM-2224: the shader's own failure, too many mipmap levels, a freeze in one mod.
    expect(stepHint(t, "graphicsDriver", { kind: "options", fix: "shader", count: 1 })).toBe(
      "crashEnds.shaderLead",
    );
    expect(stepHint(t, "unknown", { kind: "options", fix: "mipmaps", count: 4 })).toBe(
      "crashEnds.mipmapsLead",
    );
    expect(stepHint(t, "notResponding", { kind: "turnOff" })).toBe("crashEnds.frozenLead");
    expect(stepHint(t, "modCrash", { kind: "turnOff" })).toBeNull();
    expect(stepHint(t, "modCrash", { kind: "options", fix: "packs", count: 1 })).toBe(
      "crashEnds.packsLead",
    );
    expect(stepHint(t, "memoryReserve", { kind: "options", fix: "shader", count: 1 })).toBe(
      "crashEnds.memoryLead.shader",
    );
    expect(stepHint(t, "outOfMemory", { kind: "options", fix: "viewDistance", count: 8 })).toBe(
      "crashEnds.noMoreMemory crashEnds.memoryLead.viewDistance",
    );
    expect(stepHint(t, "notResponding", { kind: "options", fix: "shader", count: 1 })).toBe(
      "crashEnds.heavyLead",
    );
    // The textures' own words already say it.
    expect(stepHint(t, "texturesTooLarge", { kind: "options", fix: "packs", count: 1 })).toBeNull();
    expect(stepHint(t, "modError", { kind: "search" })).toBeNull();
  });
});
