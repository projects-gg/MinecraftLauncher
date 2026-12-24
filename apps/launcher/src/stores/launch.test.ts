import { beforeEach, describe, expect, it, vi } from "vitest";
import type { LaunchEvent } from "@/lib/api";

// The launch store with its surroundings stubbed: the backend, the AFK check and the UI bits.
const launch = vi.fn(async (..._args: unknown[]) => {});
const cancelLaunch = vi.fn(async () => {});
const confirm = vi.fn(async () => true);
/** Whether one more game fits in the free memory (PLAY-AGAIN). */
const memoryFits = vi.fn(async () => true);
const flowOpen = vi.fn();
/** The account list as the backend has it: the first one is selected unless a test says. */
const accounts = vi.fn(async () => [
  { id: "a1", username: "EjderAvcisi", kind: "offline", active: true },
  { id: "a2", username: "KorAtesi_", kind: "microsoft", active: false },
]);
vi.mock("@/lib/api", () => ({
  api: {
    launch: (...args: unknown[]) => launch(...args),
    cancelLaunch: () => cancelLaunch(),
    accounts: () => accounts(),
    gameMemoryFits: () => memoryFits(),
  },
}));
vi.mock("@/features/accounts/afk-guard", () => ({
  confirmAfkBeforePlay: () => confirm(),
}));
vi.mock("@pl/ui", () => ({
  toast: Object.assign(vi.fn(), { success: vi.fn(), error: vi.fn(), info: vi.fn() }),
}));
vi.mock("@tauri-apps/api/window", () => ({ getCurrentWindow: vi.fn() }));
vi.mock("@/lib/sound", () => ({ playSound: vi.fn() }));
vi.mock("@/lib/attention", () => ({ notifyWhenAway: vi.fn(), notify: vi.fn() }));
vi.mock("@/lib/platform", () => ({ isTauri: () => false }));
vi.mock("@/lib/i18n", () => ({ default: { t: (key: string) => key } }));
vi.mock("@/features/java/prompt-store", () => ({
  useJavaPrompt: { getState: () => ({ open: vi.fn() }) },
}));
vi.mock("@/features/modcenter/notices", () => ({
  announceModsNotice: vi.fn(),
  announceVersionDropped: vi.fn(),
  announceRollbackEnded: vi.fn(),
}));
vi.mock("@/features/modhealth/flow", () => ({
  announceModWarnings: vi.fn(),
  modsChanged: vi.fn(),
  useModFlow: { getState: () => ({ open: flowOpen, searchChanged: vi.fn() }) },
}));
vi.mock("./prefs", () => ({
  usePrefs: { getState: () => ({ selectInstance: vi.fn(), onGameStart: "keep" }) },
}));

/** What the launcher did about a crash by itself (cover.ts): its line, or the crash for the dialog. */
const line = { onScreen: vi.fn(), ended: vi.fn() };
const cover = vi.fn(async (_crash: unknown, _host: CoverHost): Promise<unknown> => ({ line }));
vi.mock("@/features/modhealth/cover", () => ({
  coverCrash: (crash: unknown, host: CoverHost) => cover(crash, host),
}));
type CoverHost = import("@/features/modhealth/cover").CoverHost;

const { isOpening, useLaunch } = await import("./launch");
const { useGameSwitch } = await import("@/features/game-switch/store");

/** The account the tests' games play with. */
const EJDER = { id: "a1", name: "EjderAvcisi" };
const KOR = { id: "a2", name: "KorAtesi_" };

/** Nothing runs, nothing is on its way. */
function reset() {
  useLaunch.setState({
    phase: { kind: "idle" },
    instanceId: null,
    account: null,
    games: [],
    progress: 0,
    followed: 0,
    crash: null,
  });
}

/** Starts a launch whose backend events the test sends. */
async function startLaunch(instanceId = "projects"): Promise<(event: LaunchEvent) => void> {
  let send: ((event: LaunchEvent) => void) | undefined;
  launch.mockImplementationOnce(async (...args: unknown[]) => {
    send = args[1] as (event: LaunchEvent) => void;
  });
  await useLaunch.getState().play(instanceId);
  if (!send) throw new Error("the launch did not start");
  return send;
}

describe("useLaunch.play", () => {
  beforeEach(() => {
    launch.mockClear();
    confirm.mockClear();
    reset();
  });

  it("starts one launch for a double click on OYNA (CR1-F)", async () => {
    // The second press arrives while the AFK check of the first still waits for the backend.
    await Promise.all([
      useLaunch.getState().play("projects"),
      useLaunch.getState().play("projects"),
    ]);
    expect(confirm).toHaveBeenCalledTimes(1);
    expect(launch).toHaveBeenCalledTimes(1);
  });

  it("starts again once the first launch is over", async () => {
    await useLaunch.getState().play("projects");
    reset();
    await useLaunch.getState().play("projects");
    expect(launch).toHaveBeenCalledTimes(2);
  });

  it("starts nothing when the player cancels the AFK question", async () => {
    confirm.mockResolvedValueOnce(false);
    await useLaunch.getState().play("projects");
    expect(launch).not.toHaveBeenCalled();
    expect(useLaunch.getState().phase.kind).toBe("idle");
  });
});

describe("a crash the launcher answers by itself (CRASH-2220)", () => {
  const crash = (step: unknown) =>
    ({ type: "crashed", instanceId: "projects", title: "", step }) as unknown as LaunchEvent;
  const started = { type: "started", pid: 1, game: 1, firstStart: false, account: EJDER } as const;
  const exited = { type: "exited", code: 1, runtimeSecs: 3 } as const;
  const options = { autoJoin: false };

  beforeEach(() => {
    launch.mockReset();
    launch.mockResolvedValue(undefined);
    cover.mockReset();
    cover.mockResolvedValue({ line });
    line.onScreen.mockClear();
    line.ended.mockClear();
    flowOpen.mockClear();
    reset();
  });

  /** A launch with `options` whose game started; the test sends the rest. */
  async function game(): Promise<(event: LaunchEvent) => void> {
    let send: ((event: LaunchEvent) => void) | undefined;
    launch.mockImplementationOnce(async (...args: unknown[]) => {
      send = args[1] as (event: LaunchEvent) => void;
    });
    await useLaunch.getState().play("projects", options);
    if (!send) throw new Error("the launch did not start");
    send(started);
    return send;
  }

  it("starts the same launch again once its game has ended, without the dialog", async () => {
    const send = await game();
    send(crash({ kind: "cover", by: "again" }));
    await Promise.resolve();
    expect(cover).not.toHaveBeenCalled();
    send(exited);
    await vi.waitFor(() => expect(launch).toHaveBeenCalledTimes(2));
    // With the account the crashed game had.
    expect(launch.mock.calls[1]?.[2]).toEqual({ ...options, account: started.account });
    expect(flowOpen).not.toHaveBeenCalled();
    // Its line, and the way back in it, go while the game is on screen and come back after it.
    const next = launch.mock.calls[1]?.[1] as (event: LaunchEvent) => void;
    next({ ...started, game: 2 });
    expect(line.onScreen).not.toHaveBeenCalled();
    next({ type: "windowShown" } as LaunchEvent);
    expect(line.onScreen).toHaveBeenCalledTimes(1);
    expect(line.ended).not.toHaveBeenCalled();
    next(exited);
    expect(line.ended).toHaveBeenCalledTimes(1);
    expect(useLaunch.getState().phase.kind).toBe("idle");
  });

  /** Every kind the phase had since `from`, as the AFK guard and the update read it. */
  function phases() {
    const seen: string[] = [];
    const stop = useLaunch.subscribe((state, before) => {
      if (state.phase !== before.phase) seen.push(state.phase.kind);
    });
    return { seen, stop };
  }

  it("counts as busy from the crash to the next start, also when the window had shown", async () => {
    for (const shown of [false, true]) {
      launch.mockReset();
      launch.mockResolvedValue(undefined);
      reset();
      const send = await game();
      if (shown) send({ type: "windowShown" } as LaunchEvent);
      let answer = (_: unknown) => {};
      cover.mockImplementationOnce(() => new Promise((resolve) => (answer = resolve)));
      const { seen, stop } = phases();
      send(crash({ kind: "cover", by: "repair" }));
      send(exited);
      await vi.waitFor(() => expect(cover).toHaveBeenCalled());
      expect(cover.mock.calls.at(-1)?.[1].shown).toBe(shown);
      expect(useLaunch.getState().phase).toMatchObject({ kind: "working", stage: "checking" });
      // OYNA meanwhile starts nothing.
      await useLaunch.getState().play("projects");
      expect(launch).toHaveBeenCalledTimes(1);
      answer({ line });
      await vi.waitFor(() => expect(launch).toHaveBeenCalledTimes(2));
      expect(seen).not.toContain("idle");
      expect(seen).not.toContain("error");
      expect(launch.mock.calls[1]?.[2]).toMatchObject({ account: started.account });
      stop();
      cover.mockClear();
    }
  });

  it("starts nothing after İptal, and stops the repair", async () => {
    const send = await game();
    let answer = (_: unknown) => {};
    cover.mockImplementationOnce(() => new Promise((resolve) => (answer = resolve)));
    send(crash({ kind: "cover", by: "repair" }));
    send(exited);
    await vi.waitFor(() => expect(cover).toHaveBeenCalled());
    const host = cover.mock.calls[0]?.[1] as CoverHost;
    const stopped = vi.fn();
    host.whenStopped(stopped);
    expect(host.going()).toBe(true);
    await useLaunch.getState().cancel();
    expect(stopped).toHaveBeenCalledTimes(1);
    expect(host.going()).toBe(false);
    expect(useLaunch.getState().phase.kind).toBe("idle");
    answer({ dialog: { instanceId: "projects", step: { kind: "repair" } } });
    await new Promise((resolve) => setTimeout(resolve, 10));
    expect(launch).toHaveBeenCalledTimes(1);
    expect(flowOpen).not.toHaveBeenCalled();
    // The next OYNA is a start like any other.
    await useLaunch.getState().play("projects");
    expect(launch).toHaveBeenCalledTimes(2);
  });

  it("starts nothing when the player stopped the game as it crashed", async () => {
    const send = await game();
    send(crash({ kind: "cover", by: "again" }));
    await useLaunch.getState().cancel();
    send(exited);
    await new Promise((resolve) => setTimeout(resolve, 10));
    expect(cover).not.toHaveBeenCalled();
    expect(launch).toHaveBeenCalledTimes(1);
    expect(useLaunch.getState().phase.kind).toBe("idle");
  });

  it("ends the line once the restart is cancelled, fails or never comes, not when it goes on", async () => {
    /** A crash answered; the events of the start that follows. */
    const restarted = async () => {
      line.ended.mockClear();
      launch.mockReset();
      launch.mockResolvedValue(undefined);
      reset();
      const send = await game();
      send(crash({ kind: "cover", by: "repair" }));
      send(exited);
      await vi.waitFor(() => expect(launch).toHaveBeenCalledTimes(2));
      expect(line.ended).not.toHaveBeenCalled();
      return launch.mock.calls[1]?.[1] as (event: LaunchEvent) => void;
    };
    await restarted();
    await useLaunch.getState().cancel();
    expect(line.ended).toHaveBeenCalledTimes(1);

    // Its game opens already.
    const opening = await restarted();
    opening({ ...started, game: 2 });
    expect(line.ended).not.toHaveBeenCalled();
    await useLaunch.getState().cancel();
    opening(exited);
    expect(line.ended).toHaveBeenCalledTimes(1);

    const failing = await restarted();
    failing({ type: "error", message: "m", details: "AG-SUNUCU\nx" } as LaunchEvent);
    expect(line.ended).toHaveBeenCalledTimes(1);
    expect(useLaunch.getState().phase.kind).toBe("error");
  });

  it("hands the line on when the connection drops on the way", async () => {
    vi.useFakeTimers();
    try {
      // Past the time in which a drop is told at once.
      vi.setSystemTime(Date.now() + 24 * 60 * 60_000);
      const send = await game();
      launch.mockImplementationOnce(async (...args: unknown[]) => {
        (args[1] as (event: LaunchEvent) => void)({
          type: "error",
          message: "m",
          details: "AG-KOPTU\nx",
        } as LaunchEvent);
        throw new Error("dropped");
      });
      send(crash({ kind: "cover", by: "repair" }));
      send(exited);
      await vi.advanceTimersByTimeAsync(5_000);
      expect(launch).toHaveBeenCalledTimes(3);
      expect(line.ended).not.toHaveBeenCalled();
      await useLaunch.getState().cancel();
      expect(line.ended).toHaveBeenCalledTimes(1);
    } finally {
      vi.useRealTimers();
    }
  });

  it("shows how far the repair is", async () => {
    const send = await game();
    let answer = (_: unknown) => {};
    cover.mockImplementationOnce(() => new Promise((resolve) => (answer = resolve)));
    send(crash({ kind: "cover", by: "repair" }));
    send(exited);
    await vi.waitFor(() => expect(cover).toHaveBeenCalled());
    const host = cover.mock.calls[0]?.[1] as CoverHost;
    host.progress(42);
    expect(useLaunch.getState().phase).toMatchObject({ kind: "working", percent: 42 });
    await useLaunch.getState().cancel();
    host.progress(60);
    expect(useLaunch.getState().phase.kind).toBe("idle");
    answer({ line });
  });

  it("shows the dialog when it could not answer it", async () => {
    const left = { instanceId: "projects", step: { kind: "turnOff" } };
    cover.mockResolvedValueOnce({ dialog: left });
    const send = await game();
    send(crash({ kind: "cover", by: "repair" }));
    send(exited);
    await vi.waitFor(() => expect(flowOpen).toHaveBeenCalledTimes(1));
    expect(useLaunch.getState().crash).toEqual(left);
    expect(useLaunch.getState().phase.kind).toBe("idle");
    expect(launch).toHaveBeenCalledTimes(1);
  });

  it("leaves any other crash to the dialog", async () => {
    const send = await game();
    send(crash({ kind: "repair" }));
    send(exited);
    expect(flowOpen).toHaveBeenCalledTimes(1);
    expect(cover).not.toHaveBeenCalled();
  });

  it("goes on once by itself after a connection that dropped, then says it", async () => {
    vi.useFakeTimers();
    try {
      const drop = async (...args: unknown[]) => {
        (args[1] as (event: LaunchEvent) => void)({
          type: "error",
          message: "m",
          details: "AG-KOPTU\nx",
        } as LaunchEvent);
        throw new Error("dropped");
      };
      launch.mockImplementationOnce(drop);
      launch.mockImplementationOnce(drop);
      const first = useLaunch.getState().play("projects", options);
      await vi.advanceTimersByTimeAsync(10);
      expect(useLaunch.getState().phase.kind).toBe("working");
      await vi.advanceTimersByTimeAsync(5_000);
      await first;
      expect(launch).toHaveBeenCalledTimes(2);
      expect(launch.mock.calls[1]?.[2]).toEqual(options);
      // Dropped again: the player is told, with "Devam Et".
      expect(useLaunch.getState().phase).toMatchObject({ kind: "error", code: "AG-KOPTU" });
    } finally {
      vi.useRealTimers();
    }
  });
});

describe("the game opening (PLAY1)", () => {
  beforeEach(() => {
    launch.mockClear();
    cancelLaunch.mockClear();
    reset();
  });

  it("says Açılıyor from the files being ready until the game's window shows", async () => {
    const send = await startLaunch();
    send({ type: "launching" });
    expect(isOpening(useLaunch.getState().phase)).toBe(true);
    send({ type: "started", pid: 42, firstStart: true, account: EJDER });
    const opening = useLaunch.getState().phase;
    expect(opening).toMatchObject({ kind: "running", shown: false, firstStart: true });
    expect(isOpening(opening)).toBe(true);
    send({ type: "windowShown" });
    const playing = useLaunch.getState().phase;
    expect(playing).toMatchObject({ kind: "running", shown: true });
    expect(isOpening(playing)).toBe(false);
    send({ type: "exited", code: 0, runtimeSecs: 30 });
    expect(useLaunch.getState().phase.kind).toBe("idle");
  });

  it("goes back to OYNA when the game closes before its window", async () => {
    const send = await startLaunch();
    send({ type: "started", pid: 42, firstStart: false, account: EJDER });
    send({ type: "exited", code: 1, runtimeSecs: 3 });
    expect(useLaunch.getState().phase.kind).toBe("idle");
  });

  it("closes a game that opens on İptal; the next launch waits for its exit", async () => {
    const send = await startLaunch();
    send({ type: "started", pid: 42, firstStart: false, account: EJDER });
    await useLaunch.getState().cancel();
    expect(cancelLaunch).toHaveBeenCalledTimes(1);
    expect(useLaunch.getState().phase.kind).toBe("idle");
    // OYNA again while the closed game is still exiting: nothing starts yet.
    const again = useLaunch.getState().play("projects");
    await Promise.resolve();
    expect(launch).toHaveBeenCalledTimes(1);
    send({ type: "exited", code: null, runtimeSecs: 1 });
    await again;
    expect(launch).toHaveBeenCalledTimes(2);
    // The closed game's exit did not touch the new launch.
    expect(useLaunch.getState().phase.kind).toBe("working");
  });

  it("never closes a game whose window is on screen", async () => {
    const send = await startLaunch();
    send({ type: "started", pid: 42, firstStart: false, account: EJDER });
    send({ type: "windowShown" });
    await useLaunch.getState().cancel();
    expect(cancelLaunch).not.toHaveBeenCalled();
    expect(useLaunch.getState().phase).toMatchObject({ kind: "running", shown: true });
  });

  it("follows a game whose window came before İptal could close it", async () => {
    const send = await startLaunch();
    send({ type: "started", pid: 42, firstStart: false, account: EJDER });
    await useLaunch.getState().cancel();
    send({ type: "windowShown" });
    expect(useLaunch.getState().phase).toMatchObject({ kind: "running", shown: true });
    send({ type: "exited", code: 0, runtimeSecs: 60 });
    expect(useLaunch.getState().phase.kind).toBe("idle");
  });
});

describe('"Devam et" into a world from the main menu (OVL-FIX)', () => {
  it("says what to do and why when the game opens on its main menu, and the launch goes on", async () => {
    reset();
    const { toast } = await import("@pl/ui");
    const shown = vi.mocked(toast.info);
    shown.mockClear();
    const send = await startLaunch();
    send({ type: "worldFromTitle", mods: ["Remove Reloading Screen"] });
    expect(shown).toHaveBeenCalledTimes(1);
    expect(shown.mock.calls[0]?.[0]).toBe("worldEntry.fromTitle");
    expect(shown.mock.calls[0]?.[1]).toMatchObject({ description: "worldEntry.fromTitleWhy" });
    send({ type: "launching" });
    expect(isOpening(useLaunch.getState().phase)).toBe(true);
  });
});

describe("OYNA for the account in game alone (PLAY-ACCT)", () => {
  /** Selects `id` the way the account switcher does (the backend's list). */
  function select(id: string) {
    accounts.mockImplementation(async () => [
      { id: "a1", username: "EjderAvcisi", kind: "offline", active: id === "a1" },
      { id: "a2", username: "KorAtesi_", kind: "microsoft", active: id === "a2" },
    ]);
  }

  /** EjderAvcisi's game of "projects" on screen. */
  async function playing() {
    const send = await startLaunch();
    send({ type: "started", pid: 42, firstStart: false, account: EJDER });
    send({ type: "windowShown" });
    return send;
  }

  beforeEach(() => {
    launch.mockClear();
    select("a1");
    reset();
    useGameSwitch.setState({ request: null, step: null, sides: null });
  });

  it("keeps the account the game plays with, from its start", async () => {
    const send = await startLaunch();
    expect(useLaunch.getState().account).toBeNull();
    send({ type: "started", pid: 42, firstStart: false, account: EJDER });
    expect(useLaunch.getState().account).toEqual(EJDER);
  });

  it("starts another account's game beside the one on screen (PLAY-AGAIN)", async () => {
    await playing();
    select("a2");
    await useLaunch.getState().play("projects");
    expect(useGameSwitch.getState().request).toBeNull();
    expect(launch).toHaveBeenCalledTimes(2);
    // It plays as the account selected at the press, whatever is selected later.
    expect(launch.mock.calls[1]?.[2]).toMatchObject({ account: { id: "a2", name: "KorAtesi_" } });
  });

  it("asks first when the free memory would not hold another game", async () => {
    await playing();
    select("a2");
    memoryFits.mockResolvedValueOnce(false);
    await useLaunch.getState().play("projects");
    expect(launch).toHaveBeenCalledTimes(1);
    expect(useGameSwitch.getState().request).toMatchObject({
      kind: "memory",
      memoryShort: true,
      instanceId: "projects",
    });
  });

  it("asks the owner's question for the account's own game; one more joins no server", async () => {
    await playing();
    await useLaunch.getState().play("projects");
    expect(launch).toHaveBeenCalledTimes(1);
    expect(useGameSwitch.getState().request).toMatchObject({
      kind: "again",
      memoryShort: false,
      instanceId: "projects",
      options: { account: EJDER, autoJoin: false },
    });
  });

  it("asks once for a double press", async () => {
    await playing();
    await Promise.all([
      useLaunch.getState().play("projects"),
      useLaunch.getState().play("projects"),
    ]);
    const first = useGameSwitch.getState().request;
    await useLaunch.getState().play("fabric");
    // The question on screen stays the first one.
    expect(useGameSwitch.getState().request).toBe(first);
    expect(launch).toHaveBeenCalledTimes(1);
  });

  it("asks the same for another installation of the same account", async () => {
    await playing();
    await useLaunch.getState().play("fabric");
    expect(useGameSwitch.getState().request).toMatchObject({ kind: "again", instanceId: "fabric" });
  });

  it("starts a game that ended while the account was being read", async () => {
    const send = await playing();
    select("a2");
    let release: () => void = () => {};
    accounts.mockImplementationOnce(
      () =>
        new Promise((resolve) => {
          release = () =>
            resolve([
              { id: "a1", username: "EjderAvcisi", kind: "offline", active: false },
              { id: "a2", username: "KorAtesi_", kind: "microsoft", active: true },
            ]);
        }),
    );
    const pressed = useLaunch.getState().play("projects");
    send({ type: "exited", code: 0, runtimeSecs: 60 });
    release();
    await pressed;
    expect(useGameSwitch.getState().request).toBeNull();
    expect(launch).toHaveBeenCalledTimes(2);
  });
});

describe("several games at once (PLAY-AGAIN)", () => {
  beforeEach(() => {
    launch.mockClear();
    flowOpen.mockClear();
    reset();
    useGameSwitch.setState({ request: null, step: null, sides: null });
  });

  /** A game of `account` on screen, its launch started at once (the question answered). */
  async function onScreen(account: typeof EJDER, game: number) {
    let send: ((event: LaunchEvent) => void) | undefined;
    launch.mockImplementationOnce(async (...args: unknown[]) => {
      send = args[1] as (event: LaunchEvent) => void;
    });
    await useLaunch.getState().start("projects", { account });
    if (!send) throw new Error("the launch did not start");
    send({ type: "started", pid: game, game, firstStart: false, account });
    send({ type: "windowShown" });
    return send;
  }

  it("follows each game; the bar stays on while one of them runs", async () => {
    const first = await onScreen(EJDER, 1);
    const second = await onScreen(KOR, 2);
    expect(useLaunch.getState().games.map((g) => g.game)).toEqual([1, 2]);
    expect(useLaunch.getState().account).toEqual(KOR);
    // The newer one ends: the store follows the other, still "Oyunda".
    second({ type: "exited", code: 0, runtimeSecs: 60 });
    expect(useLaunch.getState()).toMatchObject({
      account: EJDER,
      phase: { kind: "running", shown: true },
    });
    first({ type: "exited", code: 0, runtimeSecs: 90 });
    expect(useLaunch.getState().phase.kind).toBe("idle");
    expect(useLaunch.getState().games).toEqual([]);
  });

  it("helps with each crash in turn", async () => {
    const first = await onScreen(EJDER, 1);
    const second = await onScreen(EJDER, 2);
    const crash = (instanceId: string) =>
      ({
        type: "crashed",
        title: "t",
        hint: "h",
        actions: [],
        mods: [],
        logFile: null,
        crashReport: null,
        kind: "unknown",
        instanceId,
        suspects: [],
        repairable: false,
        turnOff: null,
        reinstall: false,
        memory: null,
        resetJvmArgs: false,
      }) as unknown as LaunchEvent;
    first(crash("projects"));
    second(crash("other"));
    expect(useLaunch.getState().crash?.instanceId).toBe("projects");
    expect(flowOpen).toHaveBeenCalledTimes(1);
    useLaunch.getState().dismissCrash();
    expect(useLaunch.getState().crash?.instanceId).toBe("other");
    expect(flowOpen).toHaveBeenCalledTimes(2);
    useLaunch.getState().dismissCrash();
    expect(useLaunch.getState().crash).toBeNull();
  });

  it("never closes a game on screen when another launch is cancelled", async () => {
    await onScreen(EJDER, 1);
    let send: ((event: LaunchEvent) => void) | undefined;
    launch.mockImplementationOnce(async (...args: unknown[]) => {
      send = args[1] as (event: LaunchEvent) => void;
    });
    await useLaunch.getState().start("projects", { account: KOR });
    expect(useLaunch.getState().progress).not.toBe(0);
    send?.({ type: "started", pid: 3, game: 3, firstStart: false, account: KOR });
    await useLaunch.getState().cancel();
    expect(useLaunch.getState().games.map((g) => g.game)).toEqual([1]);
    expect(useLaunch.getState().phase).toMatchObject({ kind: "running", shown: true });
  });
});
