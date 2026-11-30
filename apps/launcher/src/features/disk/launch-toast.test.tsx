// @vitest-environment happy-dom
// REL-2214: a launch error's toast with a button stays a minute (a 10 s one went unseen after a
// 70 s wait), and a new launch takes it away.
import { Toaster, toast } from "@pl/ui";
import { act, cleanup, render } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { dismissLaunchErrors, LAUNCH_ERROR_TOAST_MS, LAUNCH_ERROR_TOASTS } from "./launch-toast";

beforeEach(() => {
  vi.useFakeTimers();
});

afterEach(() => {
  act(() => {
    toast.dismiss();
  });
  cleanup();
  vi.useRealTimers();
});

const wait = (ms: number) => new Promise((resolve) => setTimeout(resolve, ms));

/** A toast with `text` is on screen (a dismissed one is marked removed while it leaves). */
const shown = (base: HTMLElement, text: string) =>
  [...base.querySelectorAll<HTMLElement>("[data-sonner-toast]")].some(
    (el) => el.dataset.removed !== "true" && el.textContent?.includes(text),
  );

describe("launch error toasts", () => {
  it("stay a minute where a plain toast is long gone", () => {
    const view = render(<Toaster />);
    act(() => {
      toast("Kısa bir not.");
      toast.error("Bağlantı yarıda koptu ya da sunucu yanıt vermedi.", {
        id: "launch-dropped",
        duration: LAUNCH_ERROR_TOAST_MS,
        action: { label: "Devam Et", onClick: () => {} },
      });
    });
    act(() => {
      vi.advanceTimersByTime(30_000);
    });
    expect(shown(view.baseElement, "Kısa bir not.")).toBe(false);
    expect(shown(view.baseElement, "yarıda koptu")).toBe(true);
    act(() => {
      vi.advanceTimersByTime(LAUNCH_ERROR_TOAST_MS);
    });
    expect(shown(view.baseElement, "yarıda koptu")).toBe(false);
  });

  it("go when a new launch starts", async () => {
    // Sonner takes a dismissed toast away on an animation frame: real time here.
    vi.useRealTimers();
    const view = render(<Toaster />);
    act(() => {
      for (const id of LAUNCH_ERROR_TOASTS) {
        toast.error(`Hata ${id}`, { id, duration: LAUNCH_ERROR_TOAST_MS });
      }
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
});
