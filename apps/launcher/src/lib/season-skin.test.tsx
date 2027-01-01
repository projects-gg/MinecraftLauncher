// @vitest-environment happy-dom
// SEASON-2220: a season's skin is one attribute on the root and drawings nobody has to read; without
// one the page is the brand's own. The colours are checked against the ink they carry.

import { readFileSync } from "node:fs";
import { resolve } from "node:path";
import {
  Button,
  barNests,
  barWebs,
  bunting,
  calmFade,
  driftPath,
  lamps,
  PlayButton,
  pilesPath,
  type SeasonSkin,
  SeasonTrim,
  seasonSkin,
  setSeasonSkin,
  tileColumns,
  tilePiece,
  tracks,
  vine,
} from "@pl/ui";
import { act, cleanup, render, screen } from "@testing-library/react";
import { afterEach, describe, expect, it } from "vitest";
import { heroArt, seasonPicture } from "./hero-art";
import { seasonLook } from "./season";

const root = document.documentElement;
const labels = { play: "Oyna", update: "Güncelle", cancel: "İptal", running: "Oyunda" };
/** The skins with colours of their own. */
const COLOURED: SeasonSkin[] = [
  "winter",
  "valentine",
  "ramadan-month",
  "ramadan",
  "easter",
  "sacrifice",
  "holiday",
  "halloween",
  "event",
];
/** 1 Nisan keeps the brand's, so its joke is the picture alone. */
const SKINS: SeasonSkin[] = [...COLOURED, "april-fools"];

afterEach(() => {
  cleanup();
  act(() => setSeasonSkin(null));
});

describe("a season's skin", () => {
  it("is one attribute on the root, gone with the season", () => {
    expect(root.hasAttribute("data-season")).toBe(false);
    act(() => setSeasonSkin("winter"));
    expect(root.dataset.season).toBe("winter");
    expect(seasonSkin()).toBe("winter");
    act(() => setSeasonSkin(null));
    expect(root.hasAttribute("data-season")).toBe(false);
    expect(seasonSkin()).toBeNull();
  });

  it.each(SKINS)("%s lays its drawing on the main actions only, in its season only", (skin) => {
    const { container } = render(
      <>
        <PlayButton state={{ kind: "ready" }} onPlay={() => {}} labels={labels} />
        <Button variant="primary">Kaydedin</Button>
        <Button>Vazgeçin</Button>
        <SeasonTrim place="ledge" />
      </>,
    );
    const trims = () => container.querySelectorAll("[data-season-trim]");
    expect(trims()).toHaveLength(0);
    act(() => setSeasonSkin(skin));
    expect([...trims()].map((trim) => trim.getAttribute("data-season-trim"))).toEqual([
      "play",
      "button",
      "ledge",
    ]);
    expect(screen.getByRole("button", { name: "Vazgeçin" }).querySelector("svg")).toBeNull();
    // A drawing: no name, no text, nothing for the pointer.
    for (const trim of trims()) {
      expect(trim.getAttribute("aria-hidden")).toBe("true");
      expect(trim.textContent).toBe("");
      const drawn = [...trim.querySelectorAll("path")].map((path) => path.getAttribute("d") ?? "");
      expect(drawn.length).toBeGreaterThan(0);
      for (const d of drawn) expect(d).toMatch(/^M(?!.*(NaN|undefined))/);
      expect(trim.getAttribute("class")).toContain("pointer-events-none");
    }
    expect(screen.getByRole("button", { name: "Kaydedin" }).textContent).toBe("Kaydedin");
    act(() => setSeasonSkin(null));
    expect(trims()).toHaveLength(0);
  });

  it("stands Easter's eggs on the bar over Home's painting, never over a page's words", () => {
    act(() => setSeasonSkin("easter"));
    const { container, rerender } = render(<SeasonTrim place="ledge" />);
    const drawn = () => container.querySelectorAll("path").length;
    expect(drawn()).toBeGreaterThan(0);
    rerender(<SeasonTrim place="ledge" overText />);
    expect(drawn()).toBe(0);
    // What hangs inside the bar stays on every page.
    act(() => setSeasonSkin("valentine"));
    expect(drawn()).toBeGreaterThan(0);
  });

  it("draws the same snow every time, another drift for another button", () => {
    act(() => setSeasonSkin("winter"));
    const paths = (label: string) => {
      const { container } = render(<Button variant="primary">{label}</Button>);
      const d = container.querySelector("[data-season-trim] path")?.getAttribute("d");
      cleanup();
      return d;
    };
    expect(paths("Kaydedin")).toBe(paths("Kaydedin"));
    expect(paths("Kaydedin")).not.toBe(paths("Kurun"));
    expect(paths("Kaydedin")).not.toContain("NaN");
  });
});

/** Every point a path names, control points too. */
function points(d: string): { x: number; y: number }[] {
  const numbers = (d.match(/-?\d+(\.\d+)?/g) ?? []).map(Number);
  return numbers.flatMap((x, i) => (i % 2 === 0 ? [{ x, y: numbers[i + 1] ?? 0 }] : []));
}

describe("settled snow", () => {
  const drift = {
    rise: [1.3, 2.6],
    mound: [14, 26],
    peak: 4.8,
    hang: [1.3, 2.5],
    tongue: [8, 14],
    drip: { apart: [44, 78], depth: [4.8, 6.4], half: 3.3 },
    end: { reach: 8, rise: 3.2, hang: 3.3 },
  } satisfies Parameters<typeof driftPath>[0];
  const piles = {
    rise: [5, 9],
    hang: [1.4, 3.4],
    widths: [
      [44, 70],
      [84, 128],
      [128, 186],
    ],
    gap: [90, 250],
  } satisfies Parameters<typeof pilesPath>[0];

  it("ends round just past a button of any width, and stays off its words", () => {
    for (let width = 64; width <= 420; width += 7) {
      for (const seed of [1, 40, 903]) {
        const all = points(driftPath(drift, seed, 6, width, 3.3));
        expect(all.every((p) => Number.isFinite(p.x) && Number.isFinite(p.y))).toBe(true);
        expect(Math.max(...all.map((p) => p.x))).toBeCloseTo(width + 1.3, 1);
        expect(Math.min(...all.map((p) => p.x))).toBeGreaterThan(0);
        // The words of a 32 px button start 10 px down.
        expect(Math.max(...all.map((p) => p.y))).toBeLessThan(7);
      }
    }
  });

  it("lies along the bar in whole piles that run out at both ends, clear of the rail", () => {
    for (const width of [728, 984, 1070, 1144, 1624, 2264]) {
      const each = pilesPath(piles, 11, 16, width).split("M").filter(Boolean);
      expect(each.length).toBeGreaterThan(1);
      for (const pile of each) {
        const all = points(pile);
        const [first] = all;
        const right = all.reduce((a, b) => (b.x > a.x ? b : a));
        expect(first?.x).toBeGreaterThanOrEqual(16);
        expect(right.x).toBeLessThanOrEqual(width);
        expect([first?.y, right.y]).toEqual([0.5, 0.5]);
      }
    }
  });

  it("is faint among Home's words and whole beside them", () => {
    const words = [{ left: 60, top: 400, right: 640, bottom: 700 }];
    expect(calmFade(300, 500, words)).toBeCloseTo(0.2);
    expect(calmFade(658, 500, words)).toBeCloseTo(0.6);
    expect(calmFade(800, 500, words)).toBe(1);
  });
});

describe("strung ornaments and tiles", () => {
  const widths = [728, 984, 1070, 1144, 1624, 2264];
  const starts = (d = "") => [...d.matchAll(/M(-?[\d.]+)/g)].map((m) => Number(m[1]));

  it("hang between hooks that fit the bar, a sign on the first and the last", () => {
    for (const width of widths) {
      const drawn = lamps(width, {
        from: 16,
        inset: 6,
        span: 168,
        dip: 6.5,
        size: 1.7,
        sign: "crescent",
      });
      const cord = drawn[0]?.d ?? "";
      const hooks = starts(cord);
      const each = Number(cord.match(/ (-?[\d.]+) 0$/)?.[1]);
      expect(hooks[0]).toBe(16);
      expect((hooks.at(-1) ?? 0) + each).toBeCloseTo(width - 6, 0);
      expect(hooks.length % 2).toBe(0);
      expect(each).toBeGreaterThan(120);
      expect(each).toBeLessThan(230);
      expect(starts(drawn.at(-1)?.d)).toHaveLength(hooks.length / 2 + 1);
    }
  });

  it("end whole: no pennant and no web past the edge", () => {
    for (const width of [92, 130, 204, ...widths]) {
      const flags = bunting(width, { from: 7, inset: 3, span: 54, dip: 2, flags: 5, size: 4.8 });
      for (const { d } of flags) expect(Math.max(...starts(d))).toBeLessThan(width - 3);
    }
    for (const width of widths) {
      const [spokes, rings] = barWebs(width);
      for (const { x, y } of [...points(spokes?.d ?? ""), ...points(rings?.d ?? "")]) {
        expect(x).toBeGreaterThanOrEqual(-0.01);
        expect(x).toBeLessThan(width);
        // The bar's icons and words start 18 px down.
        expect(x < 18 || y <= 18).toBe(true);
      }
      // Every thread of a web starts at its one anchor: the corner and two uneven places.
      const anchors = [...new Set(starts(spokes?.d))].sort((a, b) => a - b);
      expect(anchors).toHaveLength(3);
      expect(anchors[0]).toBe(0);
    }
  });

  it("climb, hide and walk along the bar inside it, clear of its icons and words", () => {
    for (const width of widths) {
      const drawings = {
        vine: vine(width, { from: 16, inset: 6, span: 148 }),
        nests: barNests(width),
        tracks: tracks(
          { x: width * 0.5, y: 7.6 },
          { x: width - 12, y: 7.6 },
          { step: 17, apart: 5, size: 7.4, fill: "#e9cf9c", opacity: 0.36 },
        ),
      };
      for (const [name, drawn] of Object.entries(drawings)) {
        for (const d of drawn.map((one) => one.d)) {
          expect(d, name).not.toMatch(/NaN|undefined/);
          for (const x of starts(d)) {
            expect(x, name).toBeGreaterThan(0);
            expect(x, name).toBeLessThan(width);
          }
        }
      }
      // Eggs stand on the edge; roses and footprints stay above the line of the icons.
      for (const { y } of drawings.nests.flatMap((one) => points(one.d))) {
        expect(y).toBeLessThanOrEqual(1.5);
      }
      for (const { y } of drawings.tracks.flatMap((one) => points(one.d))) {
        expect(y).toBeLessThan(18);
      }
    }
  });

  it("wear no cream paper on a rose button", () => {
    const shape = { from: 7, inset: 3, span: 54, dip: 2, flags: 5, size: 4.8 };
    const fills = (drawn: ReturnType<typeof bunting>) => drawn.map((one) => one.fill);
    expect(fills(bunting(130, shape))).toContain("#fff3c4");
    expect(fills(bunting(130, { ...shape, mix: ["coral", "teal"] }))).not.toContain("#fff3c4");
  });

  it.each([
    ["star", 3],
    ["tulip", 2],
  ] as const)("are whole %s tiles inside the face, none across its cut corners", (motif, rows) => {
    const face = { width: 204, height: 48, cut: 12 };
    for (const end of ["left", "right"] as const) {
      const columns = tileColumns(end, face, { motif, rows, columns: 3 });
      expect(columns.map((column) => column.opacity)).toEqual(
        [...columns.map((column) => column.opacity)].sort((a, b) => b - a),
      );
      for (const { x, y } of columns.flatMap((column) => points(column.d))) {
        expect(Math.min(x, y, face.width - x, face.height - y)).toBeGreaterThanOrEqual(-0.01);
        const corner = end === "left" ? x + y : face.width - x + (face.height - y);
        expect(corner).toBeGreaterThanOrEqual(face.cut - 1);
      }
    }
  });

  it.each(["star", "tulip", "rose", "daisy"] as const)(
    "run off a small button's corner as %s tiles",
    (motif) => {
      for (const [width, height] of [
        [92, 28],
        [130, 32],
        [220, 40],
      ] as const) {
        const drawn = tilePiece(motif, { width, height }).flatMap((column) => points(column.d));
        // Past the top right corner, which the chamfer leaves whole: a pattern, not a badge.
        expect(Math.max(...drawn.map((p) => p.x))).toBeGreaterThan(width + 5);
        expect(Math.min(...drawn.map((p) => p.y))).toBeLessThan(-5);
        // Above the line of the label, and out of its last letter's way.
        for (const { y } of drawn) expect(y).toBeLessThan(height / 2 - 2);
        for (const { x, y } of drawn) expect(x > width - 10 || y < height / 2 - 6).toBe(true);
      }
    },
  );
});

describe("Home's picture in a season", () => {
  const winter = seasonLook("winter");

  it.each([
    ["winter", winter],
    ["valentine", seasonLook("valentine")],
    ["ramadan-month", seasonLook("ramadan")],
    ["easter", seasonLook("easter")],
    ["ramadan", seasonLook("holiday", "ramadan")],
    ["sacrifice", seasonLook("holiday", "sacrifice")],
    ["holiday", seasonLook("holiday")],
    ["halloween", seasonLook("halloween")],
    ["event", seasonLook("event")],
  ])("is the %s painting for the bundled art, shaded but never tinted", (name, look) => {
    const picture = seasonPicture(heroArt, look);
    expect(picture.url).not.toBe(heroArt);
    expect(picture.srcSet).toContain("2560w");
    expect(picture.grade?.map((layer) => layer.blend)).toEqual(["multiply"]);
    // Blurred behind the other pages it needs the season's colour back.
    expect(picture.pageGrade?.map((layer) => layer.blend)).toEqual(
      name === "easter" ? ["multiply", "color"] : ["color"],
    );
  });

  it("is the hen on 1 April, behind the pages in the brand's own colours", () => {
    const picture = seasonPicture(heroArt, seasonLook("aprilFools"));
    expect(picture.url).toContain("hero-april-fools");
    expect(picture.grade?.map((layer) => layer.blend)).toEqual(["multiply"]);
    expect(picture.pageGrade).toBeUndefined();
    expect(skinTokens("april-fools")).toEqual({});
  });

  it("tells the month of Ramazan from its bayram", () => {
    const [month, bayram] = [seasonLook("ramadan"), seasonLook("holiday", "ramadan")];
    expect(month.skin).not.toBe(bayram.skin);
    expect(seasonPicture(heroArt, month).url).not.toBe(seasonPicture(heroArt, bayram).url);
    // The lights rise on the bayram; the month's nights are still.
    expect([month.particles, bayram.particles]).toEqual(["none", "lights"]);
    expect(skinTokens("ramadan-month")).not.toEqual(skinTokens("ramadan"));
  });

  it("tells the two bayrams apart, and neither from a feast of an unknown date", () => {
    const feasts = [undefined, "ramadan", "sacrifice"] as const;
    const pictures = feasts.map((feast) => seasonPicture(heroArt, seasonLook("holiday", feast)));
    expect(new Set(pictures.map((picture) => picture.url)).size).toBe(3);
    const accents = COLOURED.map((skin) => skinTokens(skin)["--color-gold-500"]);
    // Only the unknown feast shares a colour, with Ramazan Bayramı.
    expect(new Set(accents).size).toBe(COLOURED.length - 1);
    expect(skinTokens("holiday")).toEqual(skinTokens("ramadan"));
  });

  it("is Studio's own art under the season's grade", () => {
    const own = "https://cdn.projects.gg/hero.webp";
    expect(seasonPicture(own, winter)).toMatchObject({ url: own, grade: winter.grade });
  });

  it("is the bundled art as it is outside a season", () => {
    const picture = seasonPicture(heroArt, seasonLook(undefined));
    expect(picture.url).toBe(heroArt);
    expect(picture.grade).toBeUndefined();
  });
});

describe("OYNA's percent", () => {
  it("is ink on the filled part and bone on the rest, with one name for the button", () => {
    const state = { kind: "working", label: "Oyun dosyaları indiriliyor", percent: 42 } as const;
    render(<PlayButton state={state} onPlay={() => {}} labels={labels} />);
    const button = screen.getByRole("button", { name: /42/ });
    const [ink, bone] = ["text-gold-ink", "text-bone-50"].map((c) => button.querySelector(`.${c}`));
    expect(ink?.textContent).toContain("42");
    expect(bone?.textContent).toContain("42");
    // The windows move with the fill, the words in them do not: the offsets cancel out.
    const shift = (el: Element | null | undefined) => (el as HTMLElement | null)?.style.transform;
    expect([shift(ink?.parentElement), shift(ink)]).toEqual([
      "translateX(-58%)",
      "translateX(58%)",
    ]);
    expect([shift(bone?.parentElement), shift(bone)]).toEqual([
      "translateX(42%)",
      "translateX(-42%)",
    ]);
  });
});

const css = readFileSync(resolve(__dirname, "../../../../packages/ui/src/seasons.css"), "utf8");

/** The tokens a skin sets on the root. */
function skinTokens(skin: string): Record<string, string> {
  const block =
    css.match(new RegExp(`:root\\[data-season="${skin}"\\][^{}]*\\{([^}]*)\\}`))?.[1] ?? "";
  return Object.fromEntries(
    [...block.matchAll(/(--[\w-]+):\s*([^;]+);/g)].map((m) => [m[1] as string, m[2] as string]),
  );
}

function luminance(hex: string): number {
  const [r = 0, g = 0, b = 0] = [1, 3, 5].map((i) => {
    const c = Number.parseInt(hex.slice(i, i + 2), 16) / 255;
    return c <= 0.03928 ? c / 12.92 : ((c + 0.055) / 1.055) ** 2.4;
  });
  return 0.2126 * r + 0.7152 * g + 0.0722 * b;
}

function contrast(a: string, b: string): number {
  const [hi = 0, lo = 0] = [luminance(a), luminance(b)].sort((x, y) => y - x);
  return (hi + 0.05) / (lo + 0.05);
}

/** A colour in CIE L*a*b* (D65). */
function lab(hex: string): [number, number, number] {
  const [r = 0, g = 0, b = 0] = [1, 3, 5].map((i) => {
    const c = Number.parseInt(hex.slice(i, i + 2), 16) / 255;
    return c <= 0.04045 ? c / 12.92 : ((c + 0.055) / 1.055) ** 2.4;
  });
  const [x, y, z] = [
    (0.4124564 * r + 0.3575761 * g + 0.1804375 * b) / 0.95047,
    0.2126729 * r + 0.7151522 * g + 0.072175 * b,
    (0.0193339 * r + 0.119192 * g + 0.9503041 * b) / 1.08883,
  ].map((t) => (t > 0.008856 ? Math.cbrt(t) : 7.787 * t + 16 / 116)) as [number, number, number];
  return [116 * y - 16, 500 * (x - y), 200 * (y - z)];
}

/** How far apart two colours look (ΔE76). */
function apart(a: string, b: string): number {
  const [one, other] = [lab(a), lab(b)];
  return Math.hypot(...one.map((v, i) => v - (other[i] ?? 0)));
}

describe("an accent next to the colours of a state", () => {
  const accent = (skin: string) => skinTokens(skin)["--color-gold-500"] ?? "";
  const error = "#f0624d";

  it("is no error at Sevgililer Günü, nor the brand's maroon or an event", () => {
    for (const other of [error, "#7a2416", accent("event")]) {
      expect(apart(accent("valentine"), other)).toBeGreaterThan(38);
    }
  });

  it("is no success and no warning at Easter", () => {
    // OYNA turns from it to the jade of "Oyunda"; the amber of `caution` is the brand's gold.
    for (const state of ["#5fcb8e", "#e89a2c", error]) {
      expect(apart(accent("easter"), state)).toBeGreaterThan(34);
    }
  });
});

describe.each(COLOURED)("the %s colours", (skin) => {
  const t = skinTokens(skin);
  const of = (name: string) => t[`--color-${name}`] ?? "";

  it("carry their ink (AA) on every part of the accent", () => {
    for (const step of [200, 300, 400, 500, 600]) {
      expect(contrast(of("gold-ink"), of(`gold-${step}`))).toBeGreaterThanOrEqual(4.5);
    }
  });

  it("keep accent words, secondary text and the focus ring readable on the surfaces", () => {
    for (const surface of [950, 900, 850, 800, 700]) {
      expect(contrast(of("gold-300"), of(`obsidian-${surface}`))).toBeGreaterThanOrEqual(7);
      expect(contrast("#bdb6c3", of(`obsidian-${surface}`))).toBeGreaterThanOrEqual(4.5);
    }
    // ash-400 is for panels (design.md §2).
    expect(contrast("#9b93a3", of("obsidian-900"))).toBeGreaterThanOrEqual(6);
  });

  it("never touch a state's colour or a badge's", () => {
    expect(Object.keys(t).filter((name) => /jade|flare|caution|signal|mark/.test(name))).toEqual(
      [],
    );
  });
});
