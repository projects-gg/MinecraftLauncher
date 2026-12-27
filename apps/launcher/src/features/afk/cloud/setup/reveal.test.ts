import { describe, expect, it } from "vitest";
import { revealTop } from "./reveal";

describe("a question coming into view", () => {
  const box = { scrollTop: 100, room: 400, top: 150, height: 200 };

  it("stays where it is when all of it shows", () => {
    expect(revealTop(box)).toBeNull();
  });

  it("scrolls just enough for its end", () => {
    expect(revealTop({ ...box, top: 380 })).toBe(180);
  });

  it("starts with its title when it is cut off above", () => {
    expect(revealTop({ ...box, top: 40 })).toBe(28);
    expect(revealTop({ ...box, top: 5 })).toBe(0);
  });

  it("starts with its title when it is longer than the screen", () => {
    expect(revealTop({ ...box, top: 380, height: 900 })).toBe(368);
    expect(revealTop({ ...box, top: 40, height: 900 })).toBe(28);
  });

  it("does nothing when it is already there", () => {
    expect(revealTop({ ...box, top: 112, height: 900 })).toBeNull();
  });
});
