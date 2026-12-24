import { beforeEach, describe, expect, it, vi } from "vitest";
import type { CrashInfo } from "@/stores/launch";

const { repair, scan, remove, optionsFix, optionsUndo, toast, showError } = vi.hoisted(() => ({
  repair: vi.fn(),
  scan: vi.fn(),
  remove: vi.fn(async (..._args: unknown[]) => {}),
  optionsFix: vi.fn(),
  optionsUndo: vi.fn(async (..._args: unknown[]) => true),
  toast: Object.assign(vi.fn(), { success: vi.fn(), dismiss: vi.fn() }),
  showError: vi.fn(),
}));
vi.mock("@/lib/api", () => ({
  api: {
    content: { scan, remove },
    modHealth: { repair, crashOptionsFix: optionsFix, crashOptionsUndo: optionsUndo },
  },
}));
vi.mock("@pl/ui", () => ({ toast }));
vi.mock("@/features/content/jobs", () => ({ newJobId: () => "job", showError }));
vi.mock("@/lib/i18n", () => ({
  default: {
    t: (key: string, values?: Record<string, unknown>) =>
      values ? `${key} ${JSON.stringify(values)}` : key,
  },
}));

const { coverCrash } = await import("./cover");

const crash = (by: "again" | "repair" | "splash", more: Partial<CrashInfo> = {}) =>
  ({
    instanceId: "i1",
    kind: "missingDependency",
    repairable: by === "repair",
    turnOff: null,
    step: { kind: "cover", by },
    ...more,
  }) as unknown as CrashInfo;

/** The mods folder; a name that starts with "pack/" is the official pack's. */
const files = (...names: string[]) => ({
  entries: names.map((name) => ({
    fileName: name.replace("pack/", ""),
    fromPack: name.startsWith("pack/"),
  })),
});
const host = () => ({ stop: vi.fn(async () => {}), refresh: vi.fn() });
/** The last toast's line and its button. */
const told = () => {
  const [line, options] = toast.mock.calls.at(-1) as [string, { action?: { onClick(): void } }];
  return { line, action: options.action };
};

beforeEach(() => {
  vi.clearAllMocks();
  scan.mockReset();
});

describe("coverCrash", () => {
  it("installs the missing library, says it in one line and takes it back on Geri Alın", async () => {
    scan.mockResolvedValueOnce(files("foo.jar"));
    scan.mockResolvedValueOnce(files("foo.jar", "cloth-config.jar", "pack/fabric-api.jar"));
    repair.mockResolvedValueOnce({
      steps: [
        { key: "pack", kind: "verifyPack", name: "", status: "done" },
        { key: "fetch", kind: "fetch", name: "Cloth Config", status: "done" },
      ],
      check: { blocking: 0 },
      cancelled: false,
    });
    const at = host();
    expect(await coverCrash(crash("repair"), at)).toBeNull();
    expect(repair.mock.calls[0]?.[1]).toEqual({ kind: "cover" });
    expect(told().line).toBe('crashEnds.cover.installed {"names":"Cloth Config"}');
    expect(at.refresh).toHaveBeenCalled();
    told().action?.onClick();
    await vi.waitFor(() => expect(toast.success).toHaveBeenCalledWith("crashEnds.cover.undone"));
    expect(at.stop).toHaveBeenCalled();
    expect(remove.mock.calls).toEqual([["i1", "mod", "cloth-config.jar"]]);
  });

  it("offers no way back when a file took another's place", async () => {
    scan.mockResolvedValueOnce(files("foo.jar", "cloth-config-1.jar"));
    scan.mockResolvedValueOnce(files("foo.jar", "cloth-config-2.jar"));
    repair.mockResolvedValueOnce({
      steps: [{ key: "fetch", kind: "fetch", name: "Cloth Config", status: "done" }],
      check: { blocking: 0 },
      cancelled: false,
    });
    expect(await coverCrash(crash("repair"), host())).toBeNull();
    expect(told().action).toBeUndefined();
  });

  it("hands a repair that did not help to the dialog, with the mod off when one is named", async () => {
    scan.mockResolvedValue(files("foo.jar"));
    repair.mockResolvedValue({
      steps: [{ key: "fetch", kind: "fetch", name: "Cloth Config", status: "failed" }],
      check: { blocking: 1 },
      cancelled: false,
    });
    const named = await coverCrash(
      crash("repair", { turnOff: { file: "foo.jar", name: "Foo" } }),
      host(),
    );
    expect(named).toMatchObject({ repairable: false, step: { kind: "turnOff" } });
    expect(toast.dismiss).toHaveBeenCalledWith("crash-cover");
    expect(await coverCrash(crash("repair"), host())).toMatchObject({
      repairable: true,
      step: { kind: "repair" },
    });
    // One file came and another did not: the dialog tells it, whatever the check says.
    repair.mockResolvedValueOnce({
      steps: [
        { key: "fetch:a", kind: "fetch", name: "A", status: "done" },
        { key: "redownload:b", kind: "redownload", name: "B", status: "failed" },
      ],
      check: { blocking: 0 },
      cancelled: false,
    });
    expect(await coverCrash(crash("repair"), host())).not.toBeNull();
    // No internet: the same.
    repair.mockRejectedValueOnce(new Error("offline"));
    expect(await coverCrash(crash("repair"), host())).toMatchObject({ step: { kind: "repair" } });
  });

  it("turns Forge's loading screen off with its way back", async () => {
    optionsFix.mockResolvedValueOnce({ fix: "splash", backup: "b", count: 1 });
    expect(await coverCrash(crash("splash", { kind: "unknown" }), host())).toBeNull();
    expect(told().line).toBe("crashEnds.cover.splash");
    told().action?.onClick();
    await vi.waitFor(() => expect(optionsUndo).toHaveBeenCalledWith("i1", "splash", "b"));
  });

  it("only starts again with nothing to undo", async () => {
    expect(await coverCrash(crash("again", { kind: "unknown" }), host())).toBeNull();
    expect(told()).toEqual({ line: "crashEnds.cover.again", action: undefined });
    await coverCrash(crash("again", { kind: "corruptedFiles" }), host());
    expect(told().line).toBe("crashEnds.cover.files");
  });
});
