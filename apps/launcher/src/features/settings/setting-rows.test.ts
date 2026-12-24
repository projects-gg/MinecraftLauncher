import { describe, expect, it } from "vitest";
import { TWEAK_KEYS } from "@/features/overlay/tweaks";
import { sections } from "./sections";
import { SETTING_ROWS } from "./setting-rows";

/** The files whose rows Settings shows. */
const SOURCES = import.meta.glob<string>(
  [
    "./*.tsx",
    "./cleanup/*.tsx",
    "../fastpack/settings-row.tsx",
    "../ias-sync/settings-row.tsx",
    "../overlay/settings-row.tsx",
    "../social/settings-page.tsx",
    "../telemetry/settings-row.tsx",
    "../updates/channel-row.tsx",
    "../voice/settings.tsx",
  ],
  { query: "?raw", import: "default", eager: true },
);

/** Rows that name themselves by what they switch. */
const NAMED_BY_VALUE = new Set<string>([
  "overlay",
  "emoji",
  "shareLastSeen",
  "shareServer",
  "voice-key-mute",
  "voice-key-deafen",
  ...TWEAK_KEYS,
]);

describe("setting rows", () => {
  it("name each row once, on a page that exists", () => {
    const ids = SETTING_ROWS.map((row) => row.id);
    expect(new Set(ids).size).toBe(ids.length);
    const pages = new Set<string>(sections.map((section) => section.id));
    for (const row of SETTING_ROWS) expect(pages.has(row.section), row.id).toBe(true);
  });

  it("are all on a page, so Ctrl+K never lands on nothing", () => {
    const source = Object.values(SOURCES).join("\n");
    for (const { id } of SETTING_ROWS) {
      if (NAMED_BY_VALUE.has(id)) continue;
      expect(source.includes(`setting="${id}"`) || source.includes(`: "${id}",`), id).toBe(true);
    }
  });

  it("list every client tweak", () => {
    const ids = new Set(SETTING_ROWS.map((row) => row.id));
    for (const tweak of TWEAK_KEYS) expect(ids.has(tweak), tweak).toBe(true);
  });
});
