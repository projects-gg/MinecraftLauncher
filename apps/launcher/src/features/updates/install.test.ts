import { describe, expect, it, vi } from "vitest";

// Only the pure rules are tested here; their surroundings are stubbed.
vi.mock("@pl/ui", () => ({ toast: Object.assign(vi.fn(), { success: vi.fn(), error: vi.fn() }) }));
vi.mock("@/lib/api", () => ({ api: { afkAccounts: vi.fn(async () => []) } }));
vi.mock("@/lib/i18n", () => ({ default: { t: (key: string) => key } }));
vi.mock("@/stores/launch", () => ({
  useLaunch: { getState: () => ({ phase: { kind: "idle" } }) },
}));
vi.mock("@/stores/update", () => ({ useUpdate: { getState: vi.fn(), setState: vi.fn() } }));

const { canRetry, checkNow, installDecision, isAfkOpen, isGameBusy, pillView } = await import(
  "./install"
);
const { toast } = await import("@pl/ui");
const { useUpdate } = await import("@/stores/update");
type PillInput = Parameters<typeof pillView>[0];

const base: PillInput = {
  phase: "idle",
  version: "2.5.0",
  mandatory: false,
  manual: false,
  percent: 0,
  step: null,
  gameBusy: false,
};
const view = (change: Partial<PillInput>) => pillView({ ...base, ...change });

describe("pillView", () => {
  it("restarts into a downloaded update, but never under a game", () => {
    expect(view({ phase: "ready" })).toEqual({ kind: "ready" });
    expect(view({ phase: "ready", gameBusy: true })).toEqual({ kind: "afterGame" });
  });

  it("names the step while installing", () => {
    expect(view({ phase: "applying", step: "stoppingAfk" })).toEqual({
      kind: "installing",
      step: "stoppingAfk",
    });
    expect(view({ phase: "applying" })).toEqual({ kind: "installing", step: "installing" });
  });

  it("shows only the downloads the player asked for", () => {
    expect(view({ phase: "downloading", percent: 41.6 })).toEqual({ kind: "hidden" });
    expect(view({ phase: "downloading", manual: true, percent: 41.6 })).toEqual({
      kind: "downloading",
      percent: 42,
    });
    // "Güncelleme var" pressed: no gap while the download is looked up.
    expect(view({ phase: "checking", manual: true })).toEqual({ kind: "downloading", percent: 0 });
    expect(view({ phase: "checking", manual: true, version: null })).toEqual({ kind: "hidden" });
  });

  it("offers an update that is not downloaded, also after a failed download", () => {
    expect(view({ phase: "available" })).toEqual({ kind: "available" });
    expect(view({ phase: "error" })).toEqual({ kind: "available" });
    expect(view({ phase: "error", version: null })).toEqual({ kind: "hidden" });
  });

  it("stays out of the way otherwise and under the mandatory screen", () => {
    expect(view({ phase: "idle" })).toEqual({ kind: "hidden" });
    expect(view({ phase: "checking" })).toEqual({ kind: "hidden" });
    expect(view({ phase: "ready", mandatory: true })).toEqual({ kind: "hidden" });
  });
});

describe("installDecision", () => {
  const ready = { phase: "ready" as const, asking: false, gameBusy: false, openAfk: 0 };

  it("installs at once without open AFK accounts", () => {
    expect(installDecision(ready)).toBe("install");
  });

  it("asks first when AFK accounts are open", () => {
    expect(installDecision({ ...ready, openAfk: 2 })).toBe("ask");
  });

  it("does nothing while a game is open, a question is open or nothing is ready", () => {
    expect(installDecision({ ...ready, gameBusy: true })).toBe("ignore");
    expect(installDecision({ ...ready, asking: true, openAfk: 1 })).toBe("ignore");
    expect(installDecision({ ...ready, phase: "applying" })).toBe("ignore");
    expect(installDecision({ ...ready, phase: "available" })).toBe("ignore");
  });
});

describe("helpers", () => {
  it("count a game being prepared as busy", () => {
    expect(["working", "launching", "running"].every(isGameBusy)).toBe(true);
    expect(["idle", "error"].some(isGameBusy)).toBe(false);
  });

  it("count queued and reconnecting AFK accounts as open", () => {
    const afk = (kind: string) => ({ state: { kind } }) as Parameters<typeof isAfkOpen>[0];
    expect(isAfkOpen(afk("connected"))).toBe(true);
    expect(isAfkOpen(afk("queued"))).toBe(true);
    expect(isAfkOpen(afk("reconnecting"))).toBe(true);
    expect(isAfkOpen(afk("stopped"))).toBe(false);
    expect(isAfkOpen(afk("stopping"))).toBe(false);
    expect(isAfkOpen(afk("error"))).toBe(false);
  });
});

describe("a failed update (UPD-RETRY)", () => {
  const lastToast = () => vi.mocked(toast.error).mock.calls.at(-1) ?? [];

  it("offers Tekrar Deneyin only where trying again can help", () => {
    for (const code of [
      "GUNCELLEME",
      "GUNCELLEME-YOK",
      "GUNCELLEME-INDIR",
      "GUNCELLEME-DOGRULAMA",
      "GUNCELLEME-KURULUM",
    ]) {
      expect(canRetry(code)).toBe(true);
    }
    // A game is open: the update waits for it. A lost download is offered again by the pill.
    expect(canRetry("GUNCELLEME-OYUN")).toBe(false);
    expect(canRetry("GUNCELLEME-HAZIR-DEGIL")).toBe(false);
    expect(canRetry(null)).toBe(false);
  });

  it("says why in one line and tries again from the toast", async () => {
    const check = vi.fn(async () => "unavailable");
    vi.mocked(useUpdate.getState).mockReturnValue({
      check,
      error: "Güncelleme indirilirken bağlantı koptu.",
      errorCode: "GUNCELLEME-INDIR",
    } as never);
    await checkNow("settings");
    const [message, options] = lastToast();
    expect(message).toBe("Güncelleme indirilirken bağlantı koptu.");
    expect(options).toMatchObject({ id: "update-failed", action: { label: "common.retry" } });
    (options as unknown as { action: { onClick: () => void } }).action.onClick();
    expect(check).toHaveBeenCalledTimes(2);
  });

  it("only says it when trying again cannot help", async () => {
    vi.mocked(useUpdate.getState).mockReturnValue({
      check: async () => "unavailable",
      error: "Oyun açıkken güncelleme kurulamaz. Oyundan çıkınca tekrar deneyin.",
      errorCode: "GUNCELLEME-OYUN",
    } as never);
    await checkNow("pill");
    expect(lastToast()[1]).toEqual({ id: "update-failed" });
    // The channel did not answer: the general line, and trying again can help.
    vi.mocked(useUpdate.getState).mockReturnValue({
      check: async () => "unavailable",
      error: null,
      errorCode: null,
    } as never);
    await checkNow("settings");
    expect(lastToast()[0]).toBe("settings.updates.unavailable");
    expect(lastToast()[1]).toMatchObject({ action: { label: "common.retry" } });
  });
});
