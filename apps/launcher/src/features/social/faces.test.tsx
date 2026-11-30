// @vitest-environment happy-dom
// UI-POLISH: a face is never an empty circle (a skin or a photo that is slow or fails shows the
// letter, on an opaque plate), the online count is one element with the right number, and the
// small marks keep their size when reduced motion turns on while they show.
import { PlayerHead } from "@pl/ui";
import { act, cleanup, fireEvent, render } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import {
  loadRemoteImage,
  RETRY_AFTER_MS,
  resetRemoteImages,
  retryFailedImages,
} from "@/lib/remote-image";
import { CountTick } from "./entry";
import { pop } from "./motion";
import { SocialFace } from "./social-face";

/** Image loads the test settles by hand: `settle(url, true)` loads, `false` fails. */
class FakeImage {
  static made: FakeImage[] = [];
  src = "";
  decoding = "auto";
  referrerPolicy = "";
  complete = false;
  naturalWidth = 0;
  private done?: { resolve: () => void; reject: (e: unknown) => void };
  constructor() {
    FakeImage.made.push(this);
  }
  decode(): Promise<void> {
    return new Promise((resolve, reject) => {
      this.done = { resolve, reject };
    });
  }
  static async settle(url: string, ok: boolean) {
    const image = [...FakeImage.made].reverse().find((i) => i.src === url);
    await act(async () => {
      if (ok) image?.done?.resolve();
      else image?.done?.reject(new Error("load failed"));
    });
  }
}

const HASH = "a".repeat(64);
const SKIN = `https://textures.minecraft.net/texture/${HASH}`;
const original = globalThis.Image;

beforeEach(() => {
  FakeImage.made = [];
  resetRemoteImages();
  globalThis.Image = FakeImage as unknown as typeof Image;
});
afterEach(() => {
  cleanup();
  globalThis.Image = original;
  vi.restoreAllMocks();
});

const hasHead = (root: HTMLElement) =>
  Boolean(root.querySelector("[style*='textures.minecraft.net']"));

describe("SocialFace", () => {
  it("shows the letter while a skin loads, then the head", async () => {
    const { container, getByText } = render(
      <SocialFace source={{ name: "GeceKurdu_", avatar: `minecraft:${HASH}` }} size={22} />,
    );
    expect(getByText("G")).toBeTruthy();
    expect(hasHead(container)).toBe(false);
    await FakeImage.settle(SKIN, true);
    expect(hasHead(container)).toBe(true);
  });

  it("keeps the letter on an opaque plate when the skin cannot load", async () => {
    const { container, getByText } = render(
      <SocialFace source={{ name: "netherkral", avatar: `minecraft:${HASH}` }} size={22} />,
    );
    await FakeImage.settle(SKIN, false);
    expect(hasHead(container)).toBe(false);
    const plate = getByText("N").parentElement;
    // Not the see-through plate: overlapping faces showed through it.
    expect(plate?.className).toContain("color-mix");
    expect(plate?.className).not.toContain("bg-white/[0.07]");
  });

  it("asks for a failed picture again only after a while", async () => {
    loadRemoteImage(SKIN, 1_000);
    await FakeImage.settle(SKIN, false);
    const asked = FakeImage.made.length;
    retryFailedImages(Date.now() + 1);
    loadRemoteImage(SKIN, Date.now() + 1);
    expect(FakeImage.made.length).toBe(asked);
    retryFailedImages(Date.now() + RETRY_AFTER_MS + 1);
    expect(FakeImage.made.length).toBe(asked + 1);
  });
});

describe("PlayerHead", () => {
  it("shows the letter when its picture does not load", () => {
    const { container, getByText, queryByText } = render(
      <PlayerHead name="ElmasKazma" src="data:image/png;base64,broken" size={24} />,
    );
    expect(queryByText("E")).toBeNull();
    const image = container.querySelector("img");
    if (!image) throw new Error("no picture");
    fireEvent.error(image);
    expect(getByText("E")).toBeTruthy();
    expect(container.querySelector("img")).toBeNull();
  });
});

describe("CountTick", () => {
  it("is one element with the right number, rising only on a change", () => {
    const { container, rerender } = render(<CountTick value={2} />);
    const spans = () => [...container.querySelectorAll("span")];
    expect(spans().map((s) => s.textContent)).toEqual(["2"]);
    expect(spans()[0]?.className ?? "").not.toContain("panel-in");
    rerender(<CountTick value={2} />);
    expect(spans()[0]?.className ?? "").not.toContain("panel-in");
    rerender(<CountTick value={3} />);
    expect(spans().map((s) => s.textContent)).toEqual(["3"]);
    expect(spans()[0]?.className).toContain("panel-in");
    rerender(<CountTick value={2} />);
    expect(spans().map((s) => s.textContent)).toEqual(["2"]);
  });
});

describe("pop", () => {
  it("never animates a transform to none (a scale would end at 0)", () => {
    for (const reduce of [false, true]) {
      const motion = pop(reduce);
      for (const state of [motion.initial, motion.animate, motion.exit]) {
        expect(state.transform).not.toBe("none");
      }
    }
    expect(pop(true).animate.transform).toBe("scale(1)");
    expect(pop(true).exit.transform).toBe("scale(1)");
  });
});
