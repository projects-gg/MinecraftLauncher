import { describe, expect, it } from "vitest";
import { helpsWithLaunchError, helpToastLine } from "./launch";

describe("helpsWithLaunchError", () => {
  it("leaves the errors that say their own fix alone", () => {
    expect(helpsWithLaunchError("DISK-DOLU")).toBe(false);
    expect(helpsWithLaunchError("HESAP-YOK")).toBe(false);
    expect(helpsWithLaunchError("AG-KOPTU")).toBe(false);
    expect(helpsWithLaunchError("AG-YOK")).toBe(true);
    // Their toast opens the instance's version list (VER-MISS).
    expect(helpsWithLaunchError("SURUM-YOK")).toBe(false);
    expect(helpsWithLaunchError("YUKLEYICI-YOK")).toBe(false);
    expect(helpsWithLaunchError("OYUN")).toBe(true);
  });

  it("leaves a session only a new sign-in fixes to its own button", () => {
    expect(helpsWithLaunchError("MSA-invalid_grant")).toBe(false);
    expect(helpsWithLaunchError("KC-YOK")).toBe(false);
    expect(helpsWithLaunchError("MSA")).toBe(true);
  });
});

describe("helpToastLine", () => {
  it("drops the closing try-again beside 'Sorunu bul'", () => {
    expect(helpToastLine("Oyun hazırlanırken bir sorun oluştu. Tekrar deneyin.")).toBe(
      "Oyun hazırlanırken bir sorun oluştu.",
    );
    expect(helpToastLine("Something went wrong while getting the game ready. Try again.")).toBe(
      "Something went wrong while getting the game ready.",
    );
  });

  it("keeps a message that ends otherwise", () => {
    // Its "tekrar deneyin" belongs to the sentence that says what to change.
    const own = "Bu Minecraft sürümü bulunamadı. Kurulumun sürümünü değiştirip tekrar deneyin.";
    expect(helpToastLine(own)).toBe(own);
  });

  it("keeps a message that is nothing but the try-again", () => {
    expect(helpToastLine("Tekrar deneyin.")).toBe("Tekrar deneyin.");
  });
});
