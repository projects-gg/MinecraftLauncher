import {
  type EmberPalette,
  type ParticleKind as FieldKind,
  type SeasonSkin,
  setSeasonSkin,
} from "@pl/ui";
import {
  type Feast,
  type ParticleKind,
  SEASON_KINDS,
  type SeasonKind,
  type SeasonState,
} from "@/lib/api/types";
import { isWindowAway, onWindowAwayChange } from "@/lib/window-away";

/** One layer a season lays over the art: a background and how it blends with the picture. */
export interface GradeLayer {
  /**
   * `color`: the art takes this hue and keeps its light. `soft-light`: it darkens or lifts it.
   * `multiply`: shade over a part of it.
   */
  blend: "color" | "soft-light" | "multiply";
  background: string;
  opacity?: number;
}

/**
 * What a season changes. The whole launcher wears its `skin` (SEASON-2220: accent, surfaces and
 * trims, `@pl/ui` seasons.css). Home has more (SEASON-AUTO): the particles over the art, their
 * colours and how many, the tint of the scrim behind the hero's words and a grade over the art. The
 * art itself is Studio's, and the particles keep every rule of the ember field (Performance mode,
 * reduced motion, rest, a running game, the tray). Each season has a glow of its own colour and a
 * particle of its own, so none reads as "no season" on the fiery art (the review of 1 November).
 */
export interface SeasonLook {
  /** The skin the root wears; missing is the brand's own look. */
  skin?: SeasonSkin;
  /** The season's particles; missing keeps Studio's choice for the hero. */
  particles?: FieldKind;
  palette: EmberPalette;
  /** How many particles, against the embers' count (missing: as many). */
  density?: number;
  /** The scrim's colour as `R G B` (as dark as the brand's maroon, so the words keep AA). */
  scrim: string;
  /**
   * Layers the art is blended with, in order. In soft light dark values deepen the shadows and
   * mid-tones and leave the fire's highlights (Halloween's night); a multiplied grade dimmed the
   * whole art, the dragon's head most, and read as disabled.
   */
  grade?: GradeLayer[];
  /** The same over the blurred art behind the other pages. */
  pageGrade?: GradeLayer[];
}

/** The brand's maroon (`ember-900`'s glow): the scrim outside the seasons. */
export const DEFAULT_SCRIM = "34 6 6";

/** Halloween's night: the sky darkest, the ground less; neutral, so nothing turns violet. */
export const NIGHT_GRADE =
  "linear-gradient(180deg, rgb(14 12 22) 0%, rgb(40 36 48) 60%, rgb(70 66 78) 100%)";

/**
 * Winter's moonlight over Studio's own art (the bundled one has a winter painting, hero-art.ts): the
 * picture keeps its light and loses its fire. A fifth of its own colour stays, so lit windows are
 * still warm and the whole does not read as a blue photograph.
 */
export const WINTER_TINT = "rgb(90 132 188)";
/** The same behind the other pages, greyer: blurred, the colour fills the screen and turns electric. */
export const WINTER_PAGE_TINT = "rgb(88 103 125)";

/** The feasts' night: petrol sky over the art, its fire left to burn low as lamplight. */
export const FEAST_TINT =
  "linear-gradient(180deg, rgb(30 108 122) 0%, rgb(30 108 122 / 0.9) 40%, rgb(30 108 122 / 0.42) 68%, rgb(30 108 122 / 0.12) 100%)";
export const FEAST_PAGE_TINT = "rgb(74 106 112)";
/** Kurban Bayramı's morning: the same, in the cobalt of its tiles. */
export const SACRIFICE_TINT =
  "linear-gradient(180deg, rgb(46 90 148) 0%, rgb(46 90 148 / 0.9) 40%, rgb(46 90 148 / 0.42) 68%, rgb(46 90 148 / 0.12) 100%)";
export const SACRIFICE_PAGE_TINT = "rgb(80 93 126)";
/** Ramazan's nights: the feasts' petrol, darker and with less of the fire left. */
export const RAMADAN_TINT =
  "linear-gradient(180deg, rgb(28 78 104) 0%, rgb(28 78 104 / 0.94) 46%, rgb(28 78 104 / 0.6) 72%, rgb(28 78 104 / 0.3) 100%)";
export const RAMADAN_PAGE_TINT = "rgb(68 92 106)";
/** Sevgililer Günü's evening: a wine sky, the fire under it turned to rose. */
export const VALENTINE_TINT =
  "linear-gradient(180deg, rgb(138 62 82) 0%, rgb(138 62 82 / 0.8) 42%, rgb(138 62 82 / 0.4) 74%, rgb(138 62 82 / 0.2) 100%)";
export const VALENTINE_PAGE_TINT = "rgb(106 90 98)";
/** Paskalya's morning: a clear green light, the fire left as low sun. */
export const EASTER_TINT =
  "linear-gradient(180deg, rgb(52 116 104) 0%, rgb(70 120 84 / 0.9) 42%, rgb(96 126 66 / 0.55) 72%, rgb(96 126 66 / 0.25) 100%)";
export const EASTER_PAGE_TINT = "rgb(88 102 88)";
/** Halloween's ground: witch mist over the forest, under the pumpkin-lit dragon. */
export const MIST_GRADE =
  "linear-gradient(0deg, rgb(104 74 146) 0%, rgb(104 74 146 / 0.85) 22%, rgb(104 74 146 / 0.3) 46%, transparent 60%)";
/** Behind the other pages at Halloween: an aubergine night. */
export const HALLOWEEN_PAGE_TINT = "rgb(97 79 116)";
/** An event's evening: a plum sky, the fire under it as it is. */
export const EVENT_TINT =
  "linear-gradient(180deg, rgb(136 58 122) 0%, rgb(136 58 122 / 0.62) 38%, rgb(136 58 122 / 0.12) 72%, transparent 100%)";
export const EVENT_PAGE_TINT = "rgb(112 78 104)";

/** The Hijri month of a date (Umm al-Qura; a day off Diyanet's calendar at most). */
let hijriMonth: Intl.DateTimeFormat | undefined;

/**
 * Which feast a `holiday` on this date is: its look runs from two days before the eve through the
 * last day, 27 Ramazan - 3 Şevval or 7 - 13 Zilhicce, so the month alone tells them apart. None in
 * any other month: a feast Studio picked by hand.
 */
export function feastAt(now: number): Feast | undefined {
  hijriMonth ??= new Intl.DateTimeFormat("en-u-ca-islamic-umalqura-nu-latn", { month: "numeric" });
  const month = Number.parseInt(hijriMonth.format(now), 10);
  if (month === 9 || month === 10) return "ramadan";
  return month === 12 ? "sacrifice" : undefined;
}

/** A season's look; `feast` is which one a `holiday` is. */
export function seasonLook(kind: SeasonKind | undefined, feast?: Feast): SeasonLook {
  switch (kind) {
    case "halloween":
      // Pumpkin embers with witch violet, in the night.
      return {
        skin: "halloween",
        particles: "embers",
        palette: "halloween",
        scrim: "16 8 24",
        grade: [
          { blend: "soft-light", background: NIGHT_GRADE },
          { blend: "color", background: MIST_GRADE, opacity: 0.85 },
        ],
        pageGrade: [{ blend: "color", background: HALLOWEEN_PAGE_TINT, opacity: 0.9 }],
      };
    case "winter":
      return {
        skin: "winter",
        particles: "snow",
        palette: "ember",
        scrim: "6 13 28",
        grade: [{ blend: "color", background: WINTER_TINT, opacity: 0.78 }],
        pageGrade: [{ blend: "color", background: WINTER_PAGE_TINT, opacity: 0.94 }],
      };
    case "valentine":
      // Petals of the castle's roses on the wind, over a wine-dark evening.
      return {
        skin: "valentine",
        particles: "petals",
        palette: "rose",
        scrim: "30 7 16",
        grade: [{ blend: "color", background: VALENTINE_TINT, opacity: 0.88 }],
        pageGrade: [{ blend: "color", background: VALENTINE_PAGE_TINT, opacity: 0.92 }],
      };
    case "ramadan":
      // The month: a still night with nothing in the air. The lights rise on the bayram.
      return {
        skin: "ramadan-month",
        particles: "none",
        palette: "gold",
        scrim: "4 17 25",
        grade: [
          { blend: "soft-light", background: NIGHT_GRADE, opacity: 0.7 },
          { blend: "color", background: RAMADAN_TINT, opacity: 0.9 },
        ],
        pageGrade: [{ blend: "color", background: RAMADAN_PAGE_TINT, opacity: 0.94 }],
      };
    case "aprilFools":
      // The brand's look to the last ember; only the dragon is another animal (hero-art.ts).
      return { skin: "april-fools", palette: "ember", scrim: DEFAULT_SCRIM };
    case "easter":
      // Blossom drifting through a spring morning.
      return {
        skin: "easter",
        particles: "petals",
        palette: "blossom",
        scrim: "7 22 14",
        grade: [{ blend: "color", background: EASTER_TINT, opacity: 0.86 }],
        // The one painting with a daylight sky: blurred behind the pages' text it is taken down.
        pageGrade: [
          { blend: "multiply", background: "rgb(168 176 168)", opacity: 1 },
          { blend: "color", background: EASTER_PAGE_TINT, opacity: 0.94 },
        ],
      };
    case "holiday":
      // Bayram: warm lights floating up, in a petrol night or over Kurban's cobalt morning.
      if (feast === "sacrifice") {
        return {
          skin: "sacrifice",
          particles: "lights",
          palette: "gold",
          scrim: "6 13 34",
          grade: [{ blend: "color", background: SACRIFICE_TINT, opacity: 0.82 }],
          pageGrade: [{ blend: "color", background: SACRIFICE_PAGE_TINT, opacity: 0.94 }],
        };
      }
      return {
        skin: feast ?? "holiday",
        particles: "lights",
        palette: "gold",
        scrim: "4 22 26",
        grade: [{ blend: "color", background: FEAST_TINT, opacity: 0.9 }],
        pageGrade: [{ blend: "color", background: FEAST_PAGE_TINT, opacity: 0.94 }],
      };
    case "event":
      // Bright gold glints, more of them, in a plum evening.
      return {
        skin: "event",
        particles: "sparks",
        palette: "spark",
        density: 1.3,
        scrim: "32 8 27",
        grade: [{ blend: "color", background: EVENT_TINT, opacity: 0.88 }],
        pageGrade: [{ blend: "color", background: EVENT_PAGE_TINT, opacity: 0.92 }],
      };
    default:
      return { palette: "ember", scrim: DEFAULT_SCRIM };
  }
}

/**
 * Home's particles: none while the player turned them off (Ayarlar → Görünüm) or Studio's hero
 * has none; else the season's, else the hero's.
 */
export function homeParticles(playerOn: boolean, hero: ParticleKind, look: SeasonLook): FieldKind {
  if (!playerOn || hero === "none") return "none";
  return look.particles ?? hero;
}

/** Where the last season is kept for the next start's first paint. */
const MEMORY_KEY = "pl.season";

const FEASTS: Feast[] = ["ramadan", "sacrifice"];

const NO_SEASON: SeasonState = { kind: "none" };

/** The look of a season now, its feast told by the date when the content does not. */
export function lookOf(season: SeasonState | undefined, now = Date.now()): SeasonLook {
  if (season?.kind !== "holiday") return seasonLook(season?.kind);
  return seasonLook("holiday", season.feast ?? feastAt(now));
}

/**
 * The season for the first paint, from what the last run kept: the home content arrives after the
 * window has drawn once, and a gold OYNA that turns white a moment later reads as a glitch. A
 * season past its end, or anything unreadable, is no season (the content then fades the right one
 * in).
 */
export function rememberedSeason(raw: string | null, now: number): SeasonState {
  if (!raw) return NO_SEASON;
  try {
    const kept = JSON.parse(raw) as Partial<SeasonState> | null;
    if (!kept || !SEASON_KINDS.includes(kept.kind as SeasonKind)) return NO_SEASON;
    if (kept.until !== undefined) {
      const at = Date.parse(kept.until);
      if (Number.isNaN(at) || now >= at) return NO_SEASON;
    }
    const feast = FEASTS.find((one) => one === kept.feast);
    return { kind: kept.kind as SeasonKind, ...(feast ? { feast } : {}) };
  } catch {
    return NO_SEASON;
  }
}

/** What the next start will read; nothing is kept outside a season. */
export function seasonMemory(season: SeasonState | undefined): string | null {
  if (!season || season.kind === "none") return null;
  return JSON.stringify({ kind: season.kind, feast: season.feast, until: season.until });
}

function readMemory(): string | null {
  try {
    return localStorage.getItem(MEMORY_KEY);
  } catch {
    return null;
  }
}

/** The season this page started in, until the home content says which one it is. */
export const firstSeason: SeasonState = rememberedSeason(readMemory(), Date.now());

// Before React draws anything: this module is part of the shell the entry imports, so the root
// wears its skin when the first frame is painted.
setSeasonSkin(lookOf(firstSeason).skin ?? null);

/**
 * The home content's season: kept for the next start, and worn, with a fade when it is not the one
 * the window has on already.
 */
export function wearSeason(
  season: SeasonState | undefined,
  flush: (run: () => void) => void,
): void {
  try {
    const memory = seasonMemory(season);
    if (memory) localStorage.setItem(MEMORY_KEY, memory);
    else localStorage.removeItem(MEMORY_KEY);
  } catch {
    // Without storage the next start fades the season in.
  }
  setSeasonSkin(lookOf(season).skin ?? null, { fade: true, flush });
}

/** setTimeout's longest reliable wait (~23 days); beyond it the clock wakes early and waits again. */
export const MAX_TIMER_MS = 2_000_000_000;

/** The look's change has come (an unreadable moment never comes). */
export function seasonDue(until: string | undefined, now: number): boolean {
  if (!until) return false;
  const at = Date.parse(until);
  return !Number.isNaN(at) && now >= at;
}

/**
 * How long the season clock sleeps: until the change (a quarter second after it, so the backend's
 * clock is past it too), at most [`MAX_TIMER_MS`]; `undefined` while nothing changes ahead.
 */
export function seasonWait(until: string | undefined, now: number): number | undefined {
  if (!until) return undefined;
  const at = Date.parse(until);
  if (Number.isNaN(at)) return undefined;
  return Math.min(Math.max(0, at - now) + 250, MAX_TIMER_MS);
}

/** What the season clock needs from the page (a fake one in tests). */
export interface ClockEnv {
  now(): number;
  setTimeout(run: () => void, ms: number): number;
  clearTimeout(id: number): void;
  /** The window is on screen (not in the tray, minimized or behind a game). */
  visible(): boolean;
  /** Calls `run` when the window shows again; returns the unsubscribe. */
  onVisible(run: () => void): () => void;
}

/**
 * The season clock: one timer to the moment the look may change (`until`), then `refresh` once,
 * which asks the backend for the home content (and so the new look and the next moment). No
 * polling: a long wait wakes once every ~23 days and sleeps again. While the window is hidden
 * nothing happens at the moment; the refresh waits for the window to show, which also covers
 * waking from sleep past the moment. Returns the stop.
 */
export function startSeasonClock(
  until: string | undefined,
  refresh: () => void,
  env: ClockEnv,
): () => void {
  const first = seasonWait(until, env.now());
  if (first === undefined) return () => {};
  let done = false;
  let timer = 0;
  const fire = () => {
    if (done) return;
    done = true;
    stopVisible();
    refresh();
  };
  const tick = () => {
    if (!seasonDue(until, env.now())) {
      timer = env.setTimeout(tick, seasonWait(until, env.now()) ?? MAX_TIMER_MS);
      return;
    }
    if (env.visible()) fire();
  };
  const stopVisible = env.onVisible(() => {
    if (seasonDue(until, env.now())) fire();
  });
  timer = env.setTimeout(tick, first);
  return () => {
    done = true;
    env.clearTimeout(timer);
    stopVisible();
  };
}

/**
 * The page's clock: real timers, and whether the window is out of sight from `window-away`
 * (WebView2 keeps reporting a page in the tray as visible).
 */
export const pageClock: ClockEnv = {
  now: () => Date.now(),
  setTimeout: (run, ms) => window.setTimeout(run, ms),
  clearTimeout: (id) => window.clearTimeout(id),
  visible: () => !isWindowAway(),
  onVisible: (run) =>
    onWindowAwayChange((away) => {
      if (!away) run();
    }),
};
