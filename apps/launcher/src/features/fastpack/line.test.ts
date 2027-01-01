import { describe, expect, it } from "vitest";
import { fastPackLine, fastPackRow, packMemoryRow } from "./line";

describe("fastPackLine", () => {
  it("adds nothing while the switch works or nothing is known", () => {
    expect(fastPackLine(undefined)).toBe("works");
    expect(fastPackLine({ shown: true, work: "works" })).toBe("works");
    // Hidden behind Studio's flag: no line either.
    expect(fastPackLine({ shown: false, work: "notFabric" })).toBe("works");
  });

  it("names where it does nothing", () => {
    expect(fastPackLine({ shown: true, work: "noVersion" })).toBe("noVersion");
  });
});

describe("fastPackRow", () => {
  it("says what it does and follows the preference where it works", () => {
    expect(fastPackRow(true, "works", "26.1.2")).toEqual({
      help: "fastPack.help",
      version: "26.1.2",
      checked: true,
      disabled: false,
    });
    expect(fastPackRow(false, "works", "26.1.2").checked).toBe(false);
  });

  it("puts the reason in the line's place and holds the switch off where it does nothing", () => {
    expect(fastPackRow(true, "noVersion", "26.3")).toEqual({
      help: "fastPack.missing",
      version: "26.3",
      checked: false,
      disabled: true,
    });
    expect(fastPackRow(true, "notFabric", "26.1.2")).toMatchObject({
      help: "fastPack.notFabric",
      checked: false,
      disabled: true,
    });
    // The preference itself is never the reason: off or on, the switch is held the same way.
    expect(fastPackRow(false, "notFabric", undefined)).toMatchObject({
      help: "fastPack.notFabric",
      checked: false,
      disabled: true,
    });
  });

  it("claims nothing for a version it does not know", () => {
    expect(fastPackRow(true, "noVersion", undefined)).toMatchObject({
      help: "fastPack.help",
      checked: true,
      disabled: false,
    });
  });
});

describe("packMemoryRow", () => {
  it("shows and follows its preference while the fast packs work and are on", () => {
    const fast = fastPackRow(true, "works", "26.1.2");
    expect(packMemoryRow(fast, true)).toEqual({ shown: true, checked: true });
    expect(packMemoryRow(fast, false)).toEqual({ shown: true, checked: false });
  });

  it("is left out while the player has turned the switch above off", () => {
    const fast = fastPackRow(false, "works", "26.1.2");
    for (const on of [true, false]) {
      expect(packMemoryRow(fast, on).shown).toBe(false);
    }
  });

  it("is left out where the install holds the switch above", () => {
    for (const fast of [
      fastPackRow(true, "noVersion", "26.3"),
      fastPackRow(true, "notFabric", "26.1.2"),
      fastPackRow(false, "notFabric", undefined),
    ]) {
      for (const on of [true, false]) {
        expect(packMemoryRow(fast, on).shown).toBe(false);
      }
    }
  });
});
