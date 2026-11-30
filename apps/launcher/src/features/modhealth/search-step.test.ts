import { describe, expect, it } from "vitest";
import i18n, { loadEnglish } from "@/lib/i18n";
import { asideText } from "./search-step";

const t = i18n.t.bind(i18n);

describe("asideText (CRASH-HEAL)", () => {
  it("names one mod alone, a few in a list, and counts the rest", async () => {
    await i18n.changeLanguage("tr");
    expect(asideText(t, { aside: ["Visuality"], asideCount: 1 })).toBe(
      "Bu denemede Visuality kapalı.",
    );
    expect(asideText(t, { aside: ["Wakes", "Continuity"], asideCount: 2 })).toBe(
      "Bu denemede 2 mod kapalı: Wakes ve Continuity.",
    );
    expect(
      asideText(t, {
        aside: ["Better Clouds", "Falling Leaves", "Visuality", "Wakes"],
        asideCount: 12,
      }),
    ).toBe(
      "Bu denemede 12 mod kapalı: Better Clouds, Falling Leaves, Visuality, Wakes ve 8 mod daha.",
    );
    await loadEnglish();
    await i18n.changeLanguage("en");
    expect(asideText(t, { aside: ["Visuality"], asideCount: 1 })).toBe(
      "Visuality is off for this try.",
    );
    expect(asideText(t, { aside: ["Wakes", "Continuity"], asideCount: 6 })).toBe(
      "6 mods are off for this try: Wakes, Continuity and 4 more.",
    );
    await i18n.changeLanguage("tr");
  });

  it("speaks the same voice in both languages", async () => {
    await loadEnglish();
    const tr = i18n.getResourceBundle("tr", "translation").crashHeal;
    const en = i18n.getResourceBundle("en", "translation").crashHeal;
    expect(Object.keys(tr.search).sort()).toEqual(Object.keys(en.search).sort());
    // No exclamation marks, dashes or arrows in what the player reads.
    const all = JSON.stringify([tr, en]);
    expect(all).not.toMatch(/[!—–→]/);
  });
});
