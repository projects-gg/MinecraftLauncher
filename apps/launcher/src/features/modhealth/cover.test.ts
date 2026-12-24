import { beforeEach, describe, expect, it, vi } from "vitest";
import type { CrashInfo } from "@/stores/launch";

const { repair, remove, stopRepair, optionsFix, optionsUndo, toast, showError } = vi.hoisted(
  () => ({
    stopRepair: vi.fn(async (..._args: unknown[]) => {}),
    repair: vi.fn(),
    remove: vi.fn(async (..._args: unknown[]) => {}),
    optionsFix: vi.fn(),
    optionsUndo: vi.fn(async (..._args: unknown[]) => true),
    toast: Object.assign(vi.fn(), { success: vi.fn(), dismiss: vi.fn() }),
    showError: vi.fn(),
  }),
);
vi.mock("@/lib/api", () => ({
  api: {
    content: { remove },
    modHealth: {
      repair,
      cancel: stopRepair,
      crashOptionsFix: optionsFix,
      crashOptionsUndo: optionsUndo,
    },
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
type CoverHost = import("./cover").CoverHost;

const crash = (by: "again" | "repair" | "splash", more: Partial<CrashInfo> = {}) =>
  ({
    instanceId: "i1",
    kind: "missingDependency",
    repairable: by === "repair",
    suspects: [],
    turnOff: null,
    step: { kind: "cover", by },
    ...more,
  }) as unknown as CrashInfo;

/** The launch the crash came from; `stop()` is the player's "İptal". */
function host(shown = false) {
  let going = true;
  let then: (() => void) | null = null;
  return {
    shown,
    going: () => going,
    whenStopped: (f: () => void) => {
      then = f;
      return () => {
        then = null;
      };
    },
    stop: vi.fn(async () => {}),
    refresh: vi.fn(),
    progress: vi.fn((_percent: number) => {}),
    cancel() {
      going = false;
      then?.();
    },
  } satisfies CoverHost & { cancel(): void };
}
/** What the dialog shows, or null when the launcher answered the crash. */
async function left(crash: CrashInfo, at: CoverHost) {
  const answer = await coverCrash(crash, at);
  return "dialog" in answer ? answer.dialog : null;
}
/** The line of an answered crash. */
async function answered(crash: CrashInfo, at: CoverHost) {
  const answer = await coverCrash(crash, at);
  if ("dialog" in answer) throw new Error("not answered");
  return answer.line;
}
/** The last toast's line and its button. */
const told = () => {
  const [line, options] = toast.mock.calls.at(-1) as [string, { action?: { onClick(): void } }];
  return { line, action: options.action };
};

beforeEach(() => {
  vi.clearAllMocks();
});

describe("coverCrash", () => {
  it("installs the missing library, says it in one line and takes it back on Geri Alın", async () => {
    repair.mockResolvedValueOnce({
      steps: [
        { key: "pack", kind: "verifyPack", name: "", status: "done" },
        { key: "fetch", kind: "fetch", name: "Cloth Config", status: "done" },
      ],
      check: { blocking: 0 },
      cancelled: false,
      added: ["cloth-config.jar"],
    });
    const at = host();
    expect(await left(crash("repair"), at)).toBeNull();
    expect(repair.mock.calls[0]?.[1]).toEqual({ kind: "cover" });
    expect(toast.mock.calls[0]?.[0]).toBe("crashEnds.cover.repairing");
    expect(told().line).toBe('crashEnds.cover.installed {"names":"Cloth Config"}');
    expect(at.refresh).toHaveBeenCalled();
    told().action?.onClick();
    await vi.waitFor(() => expect(toast.success).toHaveBeenCalledWith("crashEnds.cover.undone"));
    expect(at.stop).toHaveBeenCalled();
    expect(remove.mock.calls).toEqual([["i1", "mod", "cloth-config.jar"]]);
  });

  it("offers no way back when nothing new came, only a file in another's place", async () => {
    repair.mockResolvedValueOnce({
      steps: [{ key: "fetch", kind: "fetch", name: "Cloth Config", status: "done" }],
      check: { blocking: 0 },
      cancelled: false,
      added: [],
    });
    expect(await left(crash("repair"), host())).toBeNull();
    expect(told().action).toBeUndefined();
  });

  it("hands a repair that did not help to the dialog, with the mod off when one is named", async () => {
    repair.mockResolvedValue({
      steps: [{ key: "fetch", kind: "fetch", name: "Cloth Config", status: "failed" }],
      check: { blocking: 1 },
      cancelled: false,
      added: [],
    });
    const named = await left(
      crash("repair", { turnOff: { file: "foo.jar", name: "Foo" } }),
      host(),
    );
    expect(named).toMatchObject({ repairable: false, step: { kind: "turnOff" } });
    expect(toast.dismiss).toHaveBeenCalledWith("crash-cover");
    expect(await left(crash("repair"), host())).toMatchObject({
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
      added: [],
    });
    expect(await left(crash("repair"), host())).not.toBeNull();
  });

  it("keeps Onarın when the repair only failed for now", async () => {
    const named = crash("repair", { turnOff: { file: "foo.jar", name: "Foo" } });
    const step = (note?: string) => ({
      key: "fetch",
      kind: "fetch",
      name: "Cloth Config",
      status: "failed",
      note,
    });
    repair.mockResolvedValueOnce({
      steps: [step("offline")],
      check: { blocking: 1 },
      cancelled: false,
      added: [],
    });
    const offline = { repairable: true, step: { kind: "repair" }, turnOff: { name: "Foo" } };
    expect(await left(named, host())).toMatchObject(offline);
    // The command itself could not go on: nothing says the repair would not help.
    repair.mockRejectedValueOnce(new Error("offline"));
    expect(await left(named, host())).toMatchObject(offline);
    // A file another program holds, a full disk: the same as no network.
    for (const steps of [[step("busy")], [step("offline"), step("busy")]]) {
      repair.mockResolvedValueOnce({
        steps,
        check: { blocking: 1 },
        cancelled: false,
        added: [],
      });
      expect(await left(named, host())).toMatchObject(offline);
    }
    // One of the two is not to be had at all.
    repair.mockResolvedValueOnce({
      steps: [step("busy"), step("notFound")],
      check: { blocking: 1 },
      cancelled: false,
      added: [],
    });
    expect(await left(named, host())).toMatchObject({ repairable: false });
  });

  it("leaves nothing a repair that did not help brought", async () => {
    repair.mockResolvedValueOnce({
      steps: [
        { key: "fetch:a", kind: "fetch", name: "Cloth Config", status: "done" },
        { key: "fetch:b", kind: "fetch", name: "B", status: "failed" },
      ],
      check: { blocking: 1 },
      cancelled: false,
      added: ["cloth-config.jar"],
    });
    expect(await left(crash("repair"), host())).not.toBeNull();
    expect(remove.mock.calls).toEqual([["i1", "mod", "cloth-config.jar"]]);
  });

  it("says Modlar onarılıyor over a damaged file, and never that a game on screen did not open", async () => {
    repair.mockResolvedValue({
      steps: [{ key: "redownload:foo.jar", kind: "redownload", name: "Foo", status: "done" }],
      check: { blocking: 0 },
      cancelled: false,
      added: [],
    });
    await left(crash("repair", { kind: "corruptedFiles" }), host());
    expect(toast.mock.calls[0]?.[0]).toBe("crashEnds.cover.repairingFiles");
    toast.mockClear();
    await left(crash("repair"), host(true));
    expect(toast.mock.calls[0]?.[0]).toBe("crashEnds.cover.repairingFiles");
  });

  it("installs nothing once İptal came before the repair", async () => {
    const at = host();
    at.cancel();
    await coverCrash(crash("repair"), at);
    expect(repair).not.toHaveBeenCalled();
    expect(toast.dismiss).toHaveBeenCalledWith("crash-cover");
  });

  it("tells the bar how far the repair is, and stops it on a stop the launcher missed", async () => {
    const at = host();
    const step = (status: string) => ({ key: status, kind: "fetch", name: "", status });
    repair.mockImplementationOnce(async (_id, _scope, _job, onProgress) => {
      onProgress({ steps: [step("done"), step("running")], percent: 50, checking: false });
      // One more step turned up: the bar never goes back.
      onProgress({ steps: [step("done"), step("pending"), step("pending")], checking: true });
      expect(at.progress.mock.calls.map(([percent]) => Math.round(percent))).toEqual([73, 73]);
      at.cancel();
      stopRepair.mockClear();
      onProgress({ steps: [step("done"), step("running")], percent: 60, checking: false });
      expect(stopRepair).toHaveBeenCalledWith("job");
      return { steps: [], check: { blocking: 1 }, cancelled: true, added: [] };
    });
    await coverCrash(crash("repair"), at);
    expect(at.progress).toHaveBeenCalledTimes(2);
  });

  it("stops with the launch, and tells what changed all the same", async () => {
    const at = host();
    repair.mockImplementationOnce(async () => {
      at.cancel();
      return {
        steps: [{ key: "fetch", kind: "fetch", name: "Cloth Config", status: "done" }],
        check: { blocking: 0 },
        cancelled: false,
        added: ["cloth-config.jar"],
      };
    });
    expect(await left(crash("repair"), at)).toBeNull();
    expect(stopRepair).toHaveBeenCalledWith("job");
    expect(told().line).toBe('crashEnds.cover.added {"names":"Cloth Config"}');
    expect(told().action).toBeDefined();
  });

  it("takes the line away on screen and brings it back, with Geri Alın, when that game ends", async () => {
    const install = async () => {
      repair.mockResolvedValueOnce({
        steps: [{ key: "fetch", kind: "fetch", name: "Cloth Config", status: "done" }],
        check: { blocking: 0 },
        cancelled: false,
        added: ["cloth-config.jar"],
      });
      return answered(crash("repair"), host());
    };
    const line = await install();
    toast.mockClear();
    line.onScreen();
    expect(toast.dismiss).toHaveBeenCalledWith("crash-cover");
    expect(toast).not.toHaveBeenCalled();
    line.ended();
    expect(told().line).toBe('crashEnds.cover.added {"names":"Cloth Config"}');
    told().action?.onClick();
    await vi.waitFor(() => expect(remove).toHaveBeenCalledWith("i1", "mod", "cloth-config.jar"));
    // Undone while the game opened: nothing to tell at its end.
    const undone = await install();
    told().action?.onClick();
    toast.mockClear();
    undone.ended();
    expect(toast).not.toHaveBeenCalled();
    // Only started again: nothing changed, and nothing says it still starts.
    const again = await answered(crash("again", { kind: "unknown" }), host());
    toast.mockClear();
    toast.dismiss.mockClear();
    again.ended();
    expect(toast).not.toHaveBeenCalled();
    expect(toast.dismiss).toHaveBeenCalledWith("crash-cover");
  });

  it("turns Forge's loading screen off with its way back", async () => {
    optionsFix.mockResolvedValueOnce({ fix: "splash", backup: "b", count: 1 });
    expect(await left(crash("splash", { kind: "unknown" }), host())).toBeNull();
    expect(told().line).toBe("crashEnds.cover.splash");
    told().action?.onClick();
    await vi.waitFor(() => expect(optionsUndo).toHaveBeenCalledWith("i1", "splash", "b"));
  });

  it("only starts again with nothing to undo", async () => {
    expect(await left(crash("again", { kind: "unknown" }), host())).toBeNull();
    expect(told()).toEqual({ line: "crashEnds.cover.again", action: undefined });
    await left(crash("again", { kind: "unknown" }), host(true));
    expect(told().line).toBe("crashEnds.cover.closed");
    await left(crash("again", { kind: "corruptedFiles" }), host());
    expect(told().line).toBe("crashEnds.cover.files");
  });
});
