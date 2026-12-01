// @vitest-environment happy-dom
// REL-2214 and its review: a launch error's toast stays a minute of the window in sight (WebView2
// reports the page as visible while the window is hidden, so the countdown follows
// window-away.ts), a page that slept counts one step at most, and a new launch takes the toast
// away, also one still waiting for an answer before it shows.
import { Toaster, toast } from "@pl/ui";
import { act, cleanup, render } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { type AwayWindow, isWindowAway, trackWindowAway } from "@/lib/window-away";
import {
  dismissLaunchErrors,
  LAUNCH_ERROR_TOAST_MS,
  LAUNCH_ERROR_TOASTS,
  launchErrorTurn,
  launchToastOptions,
} from "./launch-toast";
import { showRoomToast } from "./room-toast";

/** A window whose visibility the test sets; its focus changes are sent by hand. */
function fakeWindow() {
  let visible = true;
  let focus: (event: { payload: boolean }) => void = () => {};
  const win: AwayWindow = {
    isVisible: async () => visible,
    isMinimized: async () => false,
    onFocusChanged: async (handler) => {
      focus = handler;
      return () => {};
    },
    onResized: async () => () => {},
  };
  return {
    win,
    hide: async () => {
      visible = false;
      focus({ payload: false });
      for (let i = 0; i < 10; i++) await Promise.resolve();
    },
    show: () => {
      visible = true;
      focus({ payload: true });
    },
  };
}

describe("a launch error's countdown", () => {
  let window: ReturnType<typeof fakeWindow> | undefined;
  let stopTracking = () => {};

  beforeEach(() => {
    vi.useFakeTimers();
    window = fakeWindow();
    stopTracking = trackWindowAway(window.win);
  });

  afterEach(() => {
    dismissLaunchErrors();
    window?.show();
    stopTracking();
    vi.restoreAllMocks();
    vi.useRealTimers();
  });

  it("counts a minute of the window in sight, not the time it was away", async () => {
    const dismiss = vi.spyOn(toast, "dismiss");
    expect(launchToastOptions("launch-dropped").duration).toBe(Number.POSITIVE_INFINITY);
    vi.advanceTimersByTime(30_000);
    expect(dismiss).not.toHaveBeenCalledWith("launch-dropped");
    await window?.hide();
    expect(isWindowAway()).toBe(true);
    vi.advanceTimersByTime(10 * 60_000);
    expect(dismiss).not.toHaveBeenCalledWith("launch-dropped");
    window?.show();
    vi.advanceTimersByTime(25_000);
    expect(dismiss).not.toHaveBeenCalledWith("launch-dropped");
    vi.advanceTimersByTime(6_000);
    expect(dismiss).toHaveBeenCalledWith("launch-dropped");
  });

  it("counts a page that slept as one step at most", () => {
    const dismiss = vi.spyOn(toast, "dismiss");
    launchToastOptions("launch-help");
    vi.advanceTimersByTime(50_000);
    // The page slept ten minutes (a suspended WebView2): its clock jumps, one step counts.
    vi.setSystemTime(Date.now() + 10 * 60_000);
    vi.advanceTimersByTime(1_000);
    expect(dismiss).not.toHaveBeenCalledWith("launch-help");
    vi.advanceTimersByTime(9_000);
    expect(dismiss).toHaveBeenCalledWith("launch-help");
  });

  it("stops with a new launch, and a toast still waiting to show never comes", () => {
    const dismiss = vi.spyOn(toast, "dismiss");
    launchToastOptions("launch-version");
    const still = launchErrorTurn();
    expect(still()).toBe(true);
    dismissLaunchErrors();
    expect(still()).toBe(false);
    for (const id of LAUNCH_ERROR_TOASTS) expect(dismiss).toHaveBeenCalledWith(id);
    dismiss.mockClear();
    vi.advanceTimersByTime(2 * LAUNCH_ERROR_TOAST_MS);
    expect(dismiss).not.toHaveBeenCalled();
  });
});

const wait = (ms: number) => new Promise((resolve) => setTimeout(resolve, ms));

/** A toast with `text` is on screen (a dismissed one is marked removed while it leaves). */
const shown = (base: HTMLElement, text: string) =>
  [...base.querySelectorAll<HTMLElement>("[data-sonner-toast]")].some(
    (el) => el.dataset.removed !== "true" && el.textContent?.includes(text),
  );

describe("launch error toasts on screen", () => {
  afterEach(() => {
    act(() => {
      toast.dismiss();
    });
    cleanup();
    vi.restoreAllMocks();
  });

  it("go when a new launch starts", async () => {
    const view = render(<Toaster />);
    act(() => {
      for (const id of LAUNCH_ERROR_TOASTS) toast.error(`Hata ${id}`, launchToastOptions(id));
    });
    await act(() => wait(50));
    expect(shown(view.baseElement, "Hata launch-help")).toBe(true);
    act(() => {
      dismissLaunchErrors();
    });
    await act(() => wait(800));
    for (const id of LAUNCH_ERROR_TOASTS) {
      expect(shown(view.baseElement, `Hata ${id}`)).toBe(false);
    }
  });

  it("a full disk's toast overtaken by a new launch never comes", async () => {
    const error = vi.spyOn(toast, "error");
    await showRoomToast("Diskte yeterli yer yok.", "details", "launch-disk", () => null);
    expect(error).not.toHaveBeenCalled();
  });
});
