// @vitest-environment happy-dom
// PACK-ART (@pl/ui): a server's own pack art next to the Projects document. The overlay attached to
// the account applies without `hosts`; `cmdFloor` takes the largest `cmd` not above the item's;
// title runs carry the window's fonts and glyphs are looked up by (font, code point), while the
// signed Projects document reads exactly as before.
import {
  glyphsByFont,
  type ItemArt,
  type ItemArtDoc,
  type ItemArtEntry,
  resolveIcon,
  titleGlyphLookup,
} from "@pl/ui/items";
import { cleanup, render } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import {
  SAMPLE_BOOK,
  SAMPLE_INVENTORY,
} from "../../../../packages/ui/src/components/inventory/fixtures";
import { InventoryView } from "../../../../packages/ui/src/components/inventory/inventory-view";
import { titleRuns } from "../../../../packages/ui/src/components/inventory/text";
import { layoutTitle } from "../../../../packages/ui/src/components/inventory/title";
import type { TitleGlyph } from "../../../../packages/ui/src/components/inventory/types";

afterEach(cleanup);

const ATLASES: ItemArtDoc["atlases"] = [
  {
    size: 16,
    columns: 4,
    cells: 8,
    file: { path: "atlas-16.png", sha256: "a".repeat(64), size: 1 },
  },
  {
    size: 32,
    columns: 4,
    cells: 8,
    file: { path: "atlas-32.png", sha256: "b".repeat(64), size: 1 },
  },
];

function entry(item: string, cmd: number, icon: number, extra: Partial<ItemArtEntry> = {}) {
  return { item, cmd, icon, ...extra };
}

/** A pack set's document: no hosts, `cmdFloor`, entries out of order. */
const PACK: ItemArtDoc = {
  schema: 1,
  source: "pack",
  set: "c".repeat(64),
  cmdFloor: true,
  atlases: ATLASES,
  items: [
    entry("minecraft:paper", 30, 3),
    entry("minecraft:paper", 10, 1),
    entry("paper", 20, 2),
    entry("minecraft:paper", 20, 7),
    entry("minecraft:stick", 5, 4),
    { model: "pack:crown", icon: 5 },
  ],
};

function packArt(doc: ItemArtDoc = PACK, attached = true): ItemArt {
  return {
    overlay: { doc, atlasUrl: (file) => `/api/v1/pack-art/${doc.set}/${file.path}`, attached },
    host: "mc.example.net:25565",
  };
}

function iconOf(item: { id: string; cmd?: number; model?: string }, art: ItemArt): number | string {
  const resolved = resolveIcon(item, art, 32);
  return resolved.source === "overlay" ? resolved.entry.icon : resolved.source;
}

describe("pack art in resolveIcon", () => {
  it("applies an attached overlay without hosts, and nothing else does", () => {
    expect(iconOf({ id: "paper", cmd: 10 }, packArt())).toBe(1);
    const resolved = resolveIcon({ id: "paper", cmd: 10 }, packArt(), 32);
    expect(resolved).toMatchObject({
      source: "overlay",
      url: `/api/v1/pack-art/${"c".repeat(64)}/atlas-32.png`,
      rect: [32, 0, 32, 32],
    });
    // Not attached: a document without hosts shows nowhere, as before.
    expect(iconOf({ id: "paper", cmd: 10 }, packArt(PACK, false))).toBe("fallback");
  });

  it("takes the largest cmd not above the item's, of the same item only", () => {
    const art = packArt();
    expect(iconOf({ id: "paper", cmd: 10 }, art)).toBe(1);
    expect(iconOf({ id: "paper", cmd: 19 }, art)).toBe(1);
    // Two entries claim paper 20: the first one wins, exactly and as a floor.
    expect(iconOf({ id: "paper", cmd: 20 }, art)).toBe(2);
    expect(iconOf({ id: "paper", cmd: 29 }, art)).toBe(2);
    expect(iconOf({ id: "minecraft:paper", cmd: 30 }, art)).toBe(3);
    expect(iconOf({ id: "paper", cmd: 1_000_000 }, art)).toBe(3);
    expect(iconOf({ id: "paper", cmd: 9 }, art)).toBe("fallback");
    expect(iconOf({ id: "paper" }, art)).toBe("fallback");
    expect(iconOf({ id: "stick", cmd: 4 }, art)).toBe("fallback");
    expect(iconOf({ id: "stick", cmd: 6 }, art)).toBe(4);
    expect(iconOf({ id: "diamond", cmd: 50 }, art)).toBe("fallback");
    // The model first, as always.
    expect(iconOf({ id: "paper", cmd: 25, model: "pack:crown" }, art)).toBe(5);
  });

  it("stops a floor at a floorStops key (a range ending on a look nobody draws)", () => {
    const art = packArt({
      ...PACK,
      floorStops: ["minecraft:paper#25", "paper#30", "stick#5", "bad", 7, "paper#x"] as string[],
    });
    expect(iconOf({ id: "paper", cmd: 24 }, art)).toBe(2);
    expect(iconOf({ id: "paper", cmd: 25 }, art)).toBe("fallback");
    expect(iconOf({ id: "paper", cmd: 29 }, art)).toBe("fallback");
    // A stop on a key an entry has is ignored: the entry is exact, and floors from it go on.
    expect(iconOf({ id: "paper", cmd: 30 }, art)).toBe(3);
    expect(iconOf({ id: "paper", cmd: 31 }, art)).toBe(3);
    expect(iconOf({ id: "stick", cmd: 6 }, art)).toBe(4);
  });

  it("takes an item type's plain entry when no model, cmd or floor entry matches (a retexture)", () => {
    const art = packArt({
      ...PACK,
      items: [
        ...PACK.items,
        { item: "minecraft:diamond", icon: 6 },
        { item: "paper", icon: 0 },
        { item: "minecraft:paper", icon: 7 },
        { item: "minecraft:stick", model: "pack:wand", icon: 7 },
      ],
      floorStops: ["minecraft:paper#25"],
    });
    expect(iconOf({ id: "diamond" }, art)).toBe(6);
    // A cmd nothing claims: the game shows the retextured base.
    expect(iconOf({ id: "minecraft:diamond", cmd: 50 }, art)).toBe(6);
    // Below every key, at a floor stop, without a cmd: the plain look (the first claim wins).
    expect(iconOf({ id: "paper", cmd: 9 }, art)).toBe(0);
    expect(iconOf({ id: "paper", cmd: 25 }, art)).toBe(0);
    expect(iconOf({ id: "paper" }, art)).toBe(0);
    // Keyed entries still come first.
    expect(iconOf({ id: "paper", cmd: 10 }, art)).toBe(1);
    expect(iconOf({ id: "paper", cmd: 1_000_000 }, art)).toBe(3);
    expect(iconOf({ id: "paper", cmd: 25, model: "pack:crown" }, art)).toBe(5);
    // An entry with a model is no plain look; other items keep the vanilla icon.
    expect(iconOf({ id: "stick" }, art)).toBe("fallback");
    expect(iconOf({ id: "stick", cmd: 4 }, art)).toBe("fallback");
    expect(iconOf({ id: "emerald" }, art)).toBe("fallback");
    // Not attached: nothing of it applies.
    expect(iconOf({ id: "diamond" }, packArt(art.overlay?.doc, false))).toBe("fallback");
  });

  it("keeps a document without cmdFloor exact (the Projects document)", () => {
    const projects: ItemArtDoc = {
      schema: 1,
      hosts: ["projects.gg"],
      atlases: ATLASES,
      items: [entry("minecraft:paper", 35, 0), entry("minecraft:paper", 10, 1)],
    };
    const art: ItemArt = {
      overlay: { doc: projects, atlasUrl: (file) => file.path },
      host: "play.projects.gg",
    };
    expect(iconOf({ id: "paper", cmd: 35 }, art)).toBe(0);
    expect(iconOf({ id: "paper", cmd: 36 }, art)).toBe("fallback");
    expect(iconOf({ id: "paper", cmd: 35 }, { ...art, host: "mc.example.net" })).toBe("fallback");
  });

  it("finds a floor among many entries without scanning them (a sorted list)", () => {
    const items = Array.from({ length: 8000 }, (_, i) =>
      entry("minecraft:paper", (8000 - i) * 3, i % 8),
    );
    const doc: ItemArtDoc = { ...PACK, items };
    const art = packArt(doc);
    expect(iconOf({ id: "paper", cmd: 3 * 4000 + 2 }, art)).toBe((8000 - 4000) % 8);
    const started = performance.now();
    for (let i = 0; i < 5000; i++) resolveIcon({ id: "paper", cmd: i * 5 + 1 }, art, 32);
    expect(performance.now() - started).toBeLessThan(500);
  });
});

const BOOK_TITLE = SAMPLE_BOOK.open.title;

describe("title runs with fonts", () => {
  it("are as before without fonts", () => {
    expect(titleRuns("\ue000Shop\uf801")).toEqual([
      { glyph: 0xe000 },
      { text: "Shop" },
      { glyph: 0xf801 },
    ]);
    expect(titleRuns("\ue000Shop", [])).toEqual([{ glyph: 0xe000 }, { text: "Shop" }]);
  });

  it("carry each run's font when it is not minecraft:default, counted in code points", () => {
    // U+F0001 is one code point (two UTF-16 units); "§a" is skipped but counted.
    const title = "\u{f0001}\ue000§aAB\ue001C";
    const fonts: [number, string][] = [
      [2, "pack:menu"],
      [3, "minecraft:default"],
      [1, "pack:shift"],
      [1, "default"],
      [1, "pack:menu"],
    ];
    expect(titleRuns(title, fonts)).toEqual([
      { glyph: 0xf0001, font: "pack:menu" },
      { glyph: 0xe000, font: "pack:menu" },
      { text: "A" },
      { text: "B", font: "pack:shift" },
      { glyph: 0xe001 },
      { text: "C", font: "pack:menu" },
    ]);
  });

  it("leave the rest default when the runs end early, and ignore runs that are not runs", () => {
    expect(titleRuns("\ue000\ue001", [[1, "pack:menu"]])).toEqual([
      { glyph: 0xe000, font: "pack:menu" },
      { glyph: 0xe001 },
    ]);
    for (const wrong of [
      [[1.5, "pack:menu"]],
      [[1, 7]],
      [["1", "pack:menu"]],
      [[-1, "pack:menu"]],
      [[1]],
    ]) {
      expect(titleRuns("\ue000", wrong as unknown as [number, string][])).toEqual([
        { glyph: 0xe000 },
      ]);
    }
  });
});

const picture = (path: string) => ({
  file: { path, sha256: "d".repeat(64), size: 1 },
  width: 256,
  height: 76,
  ascent: 13,
});

describe("glyph lookup by font", () => {
  it("reads the Projects document by code point only, the last glyph winning", () => {
    const doc: ItemArtDoc = {
      hosts: ["projects.gg"],
      atlases: [],
      items: [],
      glyphs: [
        { char: "\ue052", advance: 1 },
        { char: "\ue052", advance: 257, image: picture("itemart/glyph.png") },
        { char: "\uf808", advance: -8 },
      ],
    };
    expect(glyphsByFont(doc)).toBe(false);
    const lookup = titleGlyphLookup(doc, (path) => `https://cdn.example/v1/${path}`);
    expect(lookup?.(0xe052)).toEqual({
      advance: 257,
      image: {
        src: "https://cdn.example/v1/itemart/glyph.png",
        width: 256,
        height: 76,
        ascent: 13,
      },
    });
    // A window's font does not matter for it.
    expect(lookup?.(0xe052, "pack:menu")?.advance).toBe(257);
    expect(lookup?.(0xf808, "anything:else")).toEqual({ advance: -8 });
    expect(lookup?.(0xe999)).toBeUndefined();
    expect(titleGlyphLookup({ ...doc, glyphs: [] }, (path) => path)).toBeUndefined();
  });

  it("reads a pack's document by (font, code point), minecraft:default when absent", () => {
    const doc: ItemArtDoc = {
      source: "pack",
      atlases: [],
      items: [],
      glyphs: [
        { char: "\ue000", advance: 10 },
        { char: "\ue000", font: "pack:menu", advance: 257, image: picture("g/aa.png") },
        { char: "\ue001", font: "minecraft:default", advance: -3 },
        { char: "\ue002", font: "shift", advance: 4 },
      ],
    };
    expect(glyphsByFont(doc)).toBe(true);
    const lookup = titleGlyphLookup(doc, (path) => `/api/v1/pack-art/set/${path}`);
    expect(lookup?.(0xe000)).toEqual({ advance: 10 });
    expect(lookup?.(0xe000, "minecraft:default")).toEqual({ advance: 10 });
    expect(lookup?.(0xe000, "pack:menu")?.image?.src).toBe("/api/v1/pack-art/set/g/aa.png");
    expect(lookup?.(0xe001)).toEqual({ advance: -3 });
    expect(lookup?.(0xe001, "pack:menu")).toBeUndefined();
    expect(lookup?.(0xe002, "minecraft:shift")).toEqual({ advance: 4 });
    expect(lookup?.(0xe002)).toBeUndefined();
  });

  it("is what layoutTitle asks with each run's font", () => {
    const asked = vi.fn((_codePoint: number, font?: string) =>
      font === "pack:menu" ? { advance: 5 } : undefined,
    );
    const layout = layoutTitle(
      titleRuns("\ue000\ue000", [
        [1, "pack:menu"],
        [1, "minecraft:default"],
      ]),
      8,
      6,
      asked,
    );
    expect(asked.mock.calls).toEqual([
      [0xe000, "pack:menu"],
      [0xe000, undefined],
    ]);
    expect(layout.advance).toBe(5);
  });
});

describe("the window's fonts in InventoryView", () => {
  const BOOK_GLYPHS: ReadonlyMap<number, TitleGlyph> = new Map([
    [0xf80a, { advance: -48 }],
    [0xe002, { advance: 257, image: { src: "book.png", width: 256, height: 76, ascent: 13 } }],
  ]);
  /** The book's glyphs, known only in its pack's font. */
  const inBookFont = (codePoint: number, font?: string) =>
    font === "pack:book" ? BOOK_GLYPHS.get(codePoint) : undefined;

  function artWidth(fonts?: [number, string][]): number {
    const onArt = vi.fn();
    render(
      <InventoryView
        inventory={SAMPLE_INVENTORY}
        window={{ ...SAMPLE_BOOK, open: { ...SAMPLE_BOOK.open, ...(fonts ? { fonts } : {}) } }}
        titleGlyph={inBookFont}
        onOp={async () => ({ ok: true })}
        onArt={onArt}
      />,
    );
    cleanup();
    return onArt.mock.lastCall?.[0]?.width;
  }

  it("lays the title out with the fonts the window names", () => {
    // Without fonts the book's glyphs are not in the default font: the window's own width.
    expect(artWidth()).toBe(176);
    expect(artWidth([[[...BOOK_TITLE].length, "pack:book"]])).toBe(256);
  });
});
