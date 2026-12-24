// @vitest-environment happy-dom
// SEASON-2220: a season's skin is one attribute on the root and drawings nobody has to read; without
// one the page is the brand's own. The colours are checked against the ink they carry.

import { readFileSync } from "node:fs";
import { resolve } from "node:path";
import {
  Button,
  calmFade,
  driftPath,
  PlayButton,
  pilesPath,
  SeasonTrim,
  seasonSkin,
  setSeasonSkin,
} from "@pl/ui";
import { act, cleanup, render, screen } from "@testing-library/react";
import { afterEach, describe, expect, it } from "vitest";
import { heroArt, seasonPicture } from "./hero-art";
import { seasonLook } from "./season";

const root = document.documentElement;
const labels = { play: "Oyna", update: "Güncelle", cancel: "İptal", running: "Oyunda" };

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

  it("lays snow on the main actions only, and only in its season", () => {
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
    act(() => setSeasonSkin("winter"));
    expect(trims()).toHaveLength(3);
    expect(screen.getByRole("button", { name: "Vazgeçin" }).querySelector("svg")).toBeNull();
    // A drawing: no name, no text, nothing for the pointer.
    for (const trim of trims()) {
      expect(trim.getAttribute("aria-hidden")).toBe("true");
      expect(trim.textContent).toBe("");
      expect(trim.getAttribute("class")).toContain("pointer-events-none");
    }
    expect(screen.getByRole("button", { name: "Kaydedin" }).textContent).toBe("Kaydedin");
    act(() => setSeasonSkin(null));
    expect(trims()).toHaveLength(0);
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

describe("Home's picture in a season", () => {
  const winter = seasonLook("winter");

  it("is the winter painting for the bundled art, shaded but never tinted", () => {
    const picture = seasonPicture(heroArt, winter);
    expect(picture.url).not.toBe(heroArt);
    expect(picture.srcSet).toContain("2560w");
    expect(picture.grade?.map((layer) => layer.blend)).toEqual(["multiply"]);
    // Blurred behind the other pages it needs the season's colour back.
    expect(picture.pageGrade?.map((layer) => layer.blend)).toEqual(["color"]);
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
  const block = css.match(new RegExp(`:root\\[data-season="${skin}"\\] \\{([^}]*)\\}`))?.[1] ?? "";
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

describe.each(["winter"])("the %s colours", (skin) => {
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
