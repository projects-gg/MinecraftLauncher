import { describe, expect, it } from "vitest";
import type { CapeDesign } from "@/lib/api/capes-types";
import {
  changed,
  choiceOf,
  choiceValue,
  colorFields,
  cssColor,
  NO_CAPE,
  OWN_CAPE,
  sameChoice,
  shuffled,
  spotOf,
} from "./model";

const design: CapeDesign = {
  id: 7,
  name: "Sancak",
  picture: "",
  editable: true,
  twoTone: false,
  trimmed: true,
  cloth: "#1b615f",
  light: "#1b615f",
  spot: "center",
};

describe("the picker's values", () => {
  it("go to a choice and back", () => {
    for (const cape of [null, { kind: "own" }, { kind: "design", id: 12 }] as const) {
      expect(choiceOf(choiceValue(cape))).toEqual(cape);
    }
  });

  it("name no design by chance", () => {
    expect(choiceValue(null)).toBe(NO_CAPE);
    expect(choiceValue({ kind: "own" })).toBe(OWN_CAPE);
    expect(choiceOf("design-")).toEqual({ kind: "design", id: 0 });
    expect(choiceOf("design-x")).toBeNull();
    expect(choiceOf("")).toBeNull();
  });
});

describe("the editor", () => {
  it("knows the crew's cape again, whatever the order of its changes", () => {
    const cape = { kind: "design", id: 7, custom: { hem: "tails", color: "b02e26" } } as const;
    expect(sameChoice(cape, { ...cape, custom: { color: "b02e26", hem: "tails" } })).toBe(true);
    expect(sameChoice(cape, { kind: "design", id: 7 })).toBe(false);
    expect(sameChoice({ kind: "design", id: 7, custom: {} }, { kind: "design", id: 7 })).toBe(true);
    expect(sameChoice(null, null)).toBe(true);
    expect(sameChoice(null, { kind: "own" })).toBe(false);
  });

  it("changes one thing, and leaves it to the design again", () => {
    const red = changed({ hem: "band" }, "color", "b02e26");
    expect(red).toEqual({ hem: "band", color: "b02e26" });
    expect(changed(red, "hem", null)).toEqual({ color: "b02e26" });
  });

  it("offers colours for the parts the cape has", () => {
    expect(colorFields({}, design)).toEqual(["color", "trim", "emblemColor"]);
    expect(colorFields({ hem: "band", spot: "none" }, { ...design, twoTone: true })).toEqual([
      "color",
      "second",
      "trim",
      "hemColor",
    ]);
    const plain = { ...design, trimmed: false, spot: "none" };
    expect(colorFields({}, plain)).toEqual(["color"]);
    expect(colorFields({ border: "line" }, plain)).toEqual(["color", "trim"]);
    expect(spotOf({}, design)).toBe("center");
    expect(spotOf({ spot: "side" }, design)).toBe("none");
  });

  it("shows crew colours and free ones", () => {
    expect(cssColor("1b3a8f")).toBe("#1b3a8f");
    expect(cssColor("gold")).toMatch(/^#/);
  });

  it("shuffles to two different colours", () => {
    for (let i = 0; i < 50; i++) {
      const custom = shuffled({ ...design, twoTone: true });
      expect(custom.color).toMatch(/^[0-9a-f]{6}$/);
      expect(custom.second).not.toBe(custom.color);
      expect(Object.values(custom)).not.toContain(undefined);
      expect(custom.hemColor === undefined).toBe(custom.hem === undefined);
    }
  });
});
