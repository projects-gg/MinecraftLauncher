import { describe, expect, it } from "vitest";
import { choiceOf, choiceValue, NO_CAPE, OWN_CAPE } from "./model";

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
