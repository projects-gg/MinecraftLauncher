// @vitest-environment happy-dom
// A question's picture keeps its room while the game's atlas is read, and gives it up without one.
import { act, cleanup, render } from "@testing-library/react";
import { afterEach, expect, it, vi } from "vitest";
import { PlusItemArt } from "../plus/item-icon";
import { ItemSlot } from "./item-slot";

const atlas = vi.hoisted(() => ({ settle: (_: undefined) => {} }));
vi.mock("@/lib/item-art", () => ({
  itemArtOverlay: () => Promise.resolve(undefined),
  vanillaItemArt: () =>
    new Promise<undefined>((resolve) => {
      atlas.settle = resolve;
    }),
}));

afterEach(cleanup);

it("holds the slot's room, unseen, until it is known whether there is a picture", async () => {
  const { container } = render(
    <PlusItemArt minecraft="1.21.4">
      <ItemSlot item="minecraft:compass" />
    </PlusItemArt>,
  );
  const slot = container.querySelector("span");
  expect(slot?.style.width).toBe("40px");
  expect(slot?.className).toContain("opacity-0");
  await act(async () => atlas.settle(undefined));
  expect(container.querySelector("span")).toBeNull();
});
