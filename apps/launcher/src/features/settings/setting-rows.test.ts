import { describe, expect, it } from "vitest";
import { TWEAK_KEYS } from "@/features/overlay/tweaks";
import { sections } from "./sections";
import { SETTING_ROWS, settingId } from "./setting-rows";

/** The files whose rows Settings shows. */
const SOURCES = import.meta.glob<string>(
  [
    "./*.tsx",
    "./cleanup/*.tsx",
    "../fastpack/settings-row.tsx",
    "../ias-sync/settings-row.tsx",
    "../overlay/settings-row.tsx",
    "../share/settings.tsx",
    "../social/crew-notify.tsx",
    "../social/next/streamer-ui.tsx",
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
  "share-last-seen",
  "share-server",
  "voice-key-mute",
  "voice-key-deafen",
  ...TWEAK_KEYS.map(settingId),
]);

describe("setting rows", () => {
  it("name each row once, on a page that exists", () => {
    const ids = SETTING_ROWS.map((row) => row.id);
    expect(new Set(ids).size).toBe(ids.length);
    const pages = new Set<string>(sections.map((section) => section.id));
    for (const row of SETTING_ROWS) expect(pages.has(row.section), row.id).toBe(true);
  });

  it("have a name the route lets through, so a pick lands on its row", () => {
    // router.tsx, `/settings`'s `focus`: anything else is dropped and only the page opens.
    for (const { id } of SETTING_ROWS) expect(id).toMatch(/^[a-z][a-z-]{0,39}$/);
  });

  it("are all on a page, so Ctrl+K never lands on nothing", () => {
    const source = Object.values(SOURCES).join("\n");
    for (const { id } of SETTING_ROWS) {
      if (NAMED_BY_VALUE.has(id)) continue;
      expect(source.includes(`setting="${id}"`) || source.includes(`: "${id}",`), id).toBe(true);
    }
  });

  it("name their heading, so the palette can show it", () => {
    // Pages without headings, a page's own switch, and rows that are a whole group.
    const flat = new Set<string>(["game", "downloads", "updates"]);
    const own = new Set([
      "discord",
      "voice",
      "friends-privacy",
      "friend-alerts",
      "crew-alerts",
      "blocked",
      "sessions",
    ]);
    for (const row of SETTING_ROWS) {
      const plain = flat.has(row.section) || own.has(row.id);
      expect(row.group === undefined, row.id).toBe(plain);
    }
  });

  it("list every client tweak", () => {
    const ids = new Set(SETTING_ROWS.map((row) => row.id));
    for (const tweak of TWEAK_KEYS) expect(ids.has(settingId(tweak)), tweak).toBe(true);
  });
});
