// @vitest-environment happy-dom
// SEASON-2220: a season's skin is one attribute on the root and drawings nobody has to read; without
// one the page is the brand's own. The colours are checked against the ink they carry.

import { readFileSync } from "node:fs";
import { resolve } from "node:path";
import { Button, PlayButton, SeasonTrim, seasonSkin, setSeasonSkin } from "@pl/ui";
import { act, cleanup, render, screen } from "@testing-library/react";
import { afterEach, describe, expect, it } from "vitest";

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
