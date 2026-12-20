import { describe, expect, it } from "vitest";
import { adviceKey } from "./crash-advice";

describe("adviceKey", () => {
  it("says what the crash points at, else the kind's words", () => {
    expect(adviceKey("graphicsDriver", "driverCrash", 1)).toBe("driverCrash");
    expect(adviceKey("otherProgram", "securityProgram", 3)).toBe("securityProgram");
    expect(adviceKey("unknown", null, 1)).toBeNull();
    expect(adviceKey("unknown", undefined, 5)).toBeNull();
  });

  it("gives a freeze that keeps coming back the stronger steps", () => {
    expect(adviceKey("notResponding", null, 1)).toBeNull();
    expect(adviceKey("notResponding", null, 2)).toBe("freezeAgain");
    expect(adviceKey("notResponding", "freezeMemory", 1)).toBe("freezeMemory");
    expect(adviceKey("notResponding", "freezeMemory", 2)).toBe("freezeMemoryAgain");
  });
});
