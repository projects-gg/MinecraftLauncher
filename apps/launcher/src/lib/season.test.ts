import { emberHue, particleFade, snowTopFade } from "@pl/ui";
import { describe, expect, it } from "vitest";
import { SEASON_KINDS } from "@/lib/api/types";
import {
  type ClockEnv,
  DEFAULT_SCRIM,
  feastAt,
  homeParticles,
  lookOf,
  MAX_TIMER_MS,
  NIGHT_GRADE,
  rememberedSeason,
  seasonDue,
  seasonLook,
  seasonMemory,
  seasonWait,
  startSeasonClock,
} from "./season";

/** A page whose time, timers and window the test moves by hand. */
function fakeClock(start: number) {
  let now = start;
  let visible = true;
  let nextId = 1;
  const timers = new Map<number, { at: number; run: () => void }>();
  const watchers = new Set<() => void>();
  const env: ClockEnv = {
    now: () => now,
    setTimeout: (run, ms) => {
      const id = nextId++;
      timers.set(id, { at: now + ms, run });
      return id;
    },
    clearTimeout: (id) => {
      timers.delete(id);
    },
    visible: () => visible,
    onVisible: (run) => {
      watchers.add(run);
      return () => watchers.delete(run);
    },
  };
  return {
    env,
    timers,
    watchers,
    /** Moves the clock on, running the timers that come due on the way, in order. */
    advance(ms: number) {
      const end = now + ms;
      for (;;) {
        const due = [...timers.entries()]
          .filter(([, t]) => t.at <= end)
          .sort((a, b) => a[1].at - b[1].at)[0];
        if (!due) break;
        timers.delete(due[0]);
        now = due[1].at;
        due[1].run();
      }
      now = end;
    },
    /** Jumps the wall clock (sleep, a clock change) without running timers. */
    jump(ms: number) {
      now += ms;
    },
    show(on: boolean) {
      visible = on;
      if (on) for (const run of [...watchers]) run();
    },
  };
}

const NOON = Date.parse("2026-11-02T09:00:00Z");
const MIDNIGHT = "2026-11-02T21:00:00Z"; // 3 November, 00:00 in Turkey

describe("season looks", () => {
  it("dress Home by season and leave the rest to Studio", () => {
    expect(seasonLook("winter")).toMatchObject({
      skin: "winter",
      particles: "snow",
      palette: "ember",
      scrim: "6 13 28",
    });
    expect(seasonLook("halloween")).toMatchObject({
      skin: "halloween",
      palette: "halloween",
      grade: [{ blend: "soft-light", background: NIGHT_GRADE }, { blend: "color" }],
    });
    expect(seasonLook("holiday")).toMatchObject({
      skin: "holiday",
      particles: "lights",
      palette: "gold",
      scrim: "4 22 26",
    });
    expect(seasonLook("event")).toMatchObject({
      skin: "event",
      particles: "sparks",
      palette: "spark",
      density: 1.3,
    });
    expect(seasonLook("valentine")).toMatchObject({
      skin: "valentine",
      particles: "petals",
      palette: "rose",
    });
    expect(seasonLook("ramadan")).toMatchObject({ skin: "ramadan-month", particles: "none" });
    expect(seasonLook("easter")).toMatchObject({
      skin: "easter",
      particles: "petals",
      palette: "blossom",
    });
    // The brand's own look but for the picture: Studio's particles, its glow, no grade.
    expect(seasonLook("aprilFools")).toEqual({ ...seasonLook("none"), skin: "april-fools" });
    expect(seasonLook("none")).toEqual({ palette: "ember", scrim: DEFAULT_SCRIM });
    expect(seasonLook(undefined)).toEqual(seasonLook("none"));
  });

  it("carry the season's colour behind the other pages", () => {
    for (const kind of SEASON_KINDS) {
      if (kind === "none" || kind === "aprilFools") continue;
      // Easter's daylight is taken down first, or it washes out the text.
      expect(seasonLook(kind).pageGrade?.map((layer) => layer.blend)).toEqual(
        kind === "easter" ? ["multiply", "color"] : ["color"],
      );
    }
    expect(seasonLook("none").pageGrade).toBeUndefined();
  });

  it("tell the two feasts apart by the date, unless the content says which one it is", () => {
    const at = (day: string) => Date.parse(`${day}T09:00:00Z`);
    // Each look runs from two days before the eve through the last day.
    for (const day of ["2026-03-18", "2026-03-20", "2026-03-22", "2027-03-10"]) {
      expect(feastAt(at(day))).toBe("ramadan");
    }
    for (const day of ["2026-05-25", "2026-05-27", "2026-05-30", "2027-05-17"]) {
      expect(feastAt(at(day))).toBe("sacrifice");
    }
    expect(feastAt(NOON)).toBeUndefined();
    const holiday = { kind: "holiday" } as const;
    expect(lookOf(holiday, at("2026-03-20")).skin).toBe("ramadan");
    expect(lookOf(holiday, NOON).skin).toBe("holiday");
    expect(lookOf({ ...holiday, feast: "sacrifice" }, at("2026-03-20")).skin).toBe("sacrifice");
    expect(lookOf({ kind: "winter" }, at("2026-03-20")).skin).toBe("winter");
    expect(lookOf(undefined).skin).toBeUndefined();
  });

  it("give every season a glow of its own", () => {
    // 1 Nisan keeps the brand's: nothing but the dragon may give the joke away.
    const glows = SEASON_KINDS.filter((kind) => kind !== "aprilFools").map(
      (kind) => seasonLook(kind).scrim,
    );
    expect(new Set(glows).size).toBe(glows.length);
    // As dark as the brand's maroon, so the hero's words keep their contrast.
    for (const glow of glows) {
      expect(Math.max(...glow.split(" ").map(Number))).toBeLessThanOrEqual(36);
    }
  });

  it("darken Halloween's night in soft light, the sky most, nothing violet", () => {
    const stops = [...NIGHT_GRADE.matchAll(/rgb\((\d+) (\d+) (\d+)\)/g)].map((m) =>
      [m[1], m[2], m[3]].map(Number),
    );
    expect(stops.length).toBeGreaterThanOrEqual(3);
    // Below mid-grey every stop darkens in soft light; lighter towards the ground.
    for (const stop of stops) expect(Math.max(...stop)).toBeLessThan(128);
    const sums = stops.map((s) => s.reduce((a, b) => a + b, 0));
    expect([...sums].sort((a, b) => a - b)).toEqual(sums);
    // Near neutral: blue at most a little above red and green.
    for (const [r = 0, g = 0, b = 0] of stops) expect(b - Math.min(r, g)).toBeLessThanOrEqual(12);
  });

  it("let lights and snow hold their strength and snow come in under the title bar", () => {
    expect(particleFade("lights", 0.5)).toBe(1);
    expect(particleFade("lights", 0)).toBe(0);
    expect(particleFade("lights", 1)).toBe(0);
    expect(particleFade("petals", 0.5)).toBe(1);
    expect(particleFade("snow", 0.5)).toBe(1);
    expect(particleFade("snow", 0.9)).toBeCloseTo(0.4);
    // Embers flare up and die out: never at full strength for long; an event's glints stay lit
    // through their first half.
    expect(particleFade("embers", 0.5)).toBeLessThan(0.4);
    expect(particleFade("sparks", 0.5, "spark")).toBe(1);
    expect(particleFade("sparks", 0.5, "ember")).toBe(particleFade("embers", 0.5));
    expect(snowTopFade(10, 34)).toBe(0);
    expect(snowTopFade(34 + 28, 34)).toBe(0.5);
    expect(snowTopFade(200, 34)).toBe(1);
    expect(snowTopFade(5, 0)).toBe(1);
  });

  it("never bring particles back that the player or Studio turned off", () => {
    const winter = seasonLook("winter");
    expect(homeParticles(true, "embers", winter)).toBe("snow");
    expect(homeParticles(false, "embers", winter)).toBe("none");
    expect(homeParticles(true, "none", winter)).toBe("none");
    expect(homeParticles(true, "sparks", seasonLook("none"))).toBe("sparks");
    expect(homeParticles(true, "embers", seasonLook("ramadan"))).toBe("none");
    expect(homeParticles(true, "embers", seasonLook("aprilFools"))).toBe("embers");
  });

  it("pick their ember colours from the palette's bands", () => {
    expect(emberHue("ember", 0.5, 0)).toBe(28);
    expect(emberHue("ember", 0.5, 1)).toBe(46);
    // Halloween: most pumpkin orange, some witch violet.
    expect(emberHue("halloween", 0.1, 0.5)).toBeLessThan(40);
    expect(emberHue("halloween", 0.9, 0.5)).toBeGreaterThan(260);
    expect(emberHue("gold", 0.3, 0.5)).toBe(46);
    expect(emberHue("spark", 0.3, 1)).toBe(54);
  });
});

describe("the first paint's season", () => {
  const kept = (kind: string, until?: string) => JSON.stringify({ kind, until });

  it("is the one the last run kept, while it lasts", () => {
    expect(rememberedSeason(kept("winter", MIDNIGHT), NOON)).toEqual({ kind: "winter" });
    expect(rememberedSeason(kept("event"), NOON)).toEqual({ kind: "event" });
    expect(rememberedSeason(kept("winter", MIDNIGHT), Date.parse(MIDNIGHT))).toEqual({
      kind: "none",
    });
  });

  it("is no season when nothing readable was kept", () => {
    for (const raw of [null, "", "{", "null", "[]", kept("spring"), kept("winter", "soon")]) {
      expect(rememberedSeason(raw, NOON)).toEqual({ kind: "none" });
    }
    const odd = JSON.stringify({ kind: "holiday", feast: "easter" });
    expect(rememberedSeason(odd, NOON)).toEqual({ kind: "holiday" });
  });

  it("knows every look, so none starts in the brand's gold", () => {
    for (const kind of SEASON_KINDS) {
      expect(rememberedSeason(kept(kind, MIDNIGHT), NOON)).toEqual({ kind });
    }
  });

  it("survives a round trip and keeps nothing outside a season", () => {
    const winter = { kind: "winter", until: MIDNIGHT } as const;
    expect(rememberedSeason(seasonMemory(winter), NOON)).toEqual({ kind: "winter" });
    const feast = { kind: "holiday", feast: "sacrifice", until: MIDNIGHT } as const;
    expect(rememberedSeason(seasonMemory(feast), NOON)).toEqual({
      kind: "holiday",
      feast: "sacrifice",
    });
    expect(seasonMemory({ kind: "none", until: MIDNIGHT })).toBeNull();
    expect(seasonMemory(undefined)).toBeNull();
  });
});

describe("season clock", () => {
  it("waits until the moment, capped below setTimeout's limit", () => {
    expect(seasonWait(undefined, NOON)).toBeUndefined();
    expect(seasonWait("not a date", NOON)).toBeUndefined();
    expect(seasonWait(MIDNIGHT, NOON)).toBe(12 * 3_600_000 + 250);
    expect(seasonWait(MIDNIGHT, Date.parse(MIDNIGHT) + 5000)).toBe(250);
    expect(seasonWait("2027-06-01T00:00:00Z", NOON)).toBe(MAX_TIMER_MS);
    expect(seasonDue(MIDNIGHT, Date.parse(MIDNIGHT) - 1)).toBe(false);
    expect(seasonDue(MIDNIGHT, Date.parse(MIDNIGHT))).toBe(true);
    expect(seasonDue(undefined, NOON)).toBe(false);
  });

  it("refreshes once at the moment and not before", () => {
    const clock = fakeClock(NOON);
    let refreshes = 0;
    startSeasonClock(MIDNIGHT, () => refreshes++, clock.env);
    clock.advance(12 * 3_600_000);
    expect(refreshes).toBe(0);
    clock.advance(250);
    expect(refreshes).toBe(1);
    clock.show(false);
    clock.show(true);
    clock.advance(86_400_000);
    expect(refreshes).toBe(1);
    expect(clock.timers.size).toBe(0);
    expect(clock.watchers.size).toBe(0);
  });

  it("does nothing while nothing changes ahead", () => {
    const clock = fakeClock(NOON);
    let refreshes = 0;
    const stop = startSeasonClock(undefined, () => refreshes++, clock.env);
    expect(clock.timers.size + clock.watchers.size).toBe(0);
    stop();
    expect(refreshes).toBe(0);
  });

  it("sleeps in long stretches and wakes only a few times for a far change", () => {
    const clock = fakeClock(NOON);
    let refreshes = 0;
    let wakes = 0;
    const until = new Date(NOON + 60 * 86_400_000).toISOString();
    const counting: ClockEnv = {
      ...clock.env,
      setTimeout: (run, ms) => {
        wakes++;
        return clock.env.setTimeout(run, ms);
      },
    };
    startSeasonClock(until, () => refreshes++, counting);
    clock.advance(59 * 86_400_000);
    expect(refreshes).toBe(0);
    clock.advance(86_400_000 + 250);
    expect(refreshes).toBe(1);
    expect(wakes).toBe(3);
  });

  it("waits for the window when the moment comes in the tray", () => {
    const clock = fakeClock(NOON);
    let refreshes = 0;
    startSeasonClock(MIDNIGHT, () => refreshes++, clock.env);
    clock.show(false);
    clock.advance(13 * 3_600_000);
    expect(refreshes).toBe(0);
    expect(clock.timers.size).toBe(0);
    clock.show(true);
    expect(refreshes).toBe(1);
  });

  it("catches up when the window shows after a sleep past the moment", () => {
    const clock = fakeClock(NOON);
    let refreshes = 0;
    startSeasonClock(MIDNIGHT, () => refreshes++, clock.env);
    // The computer slept through the night: the timer has not fired yet.
    clock.jump(20 * 3_600_000);
    clock.show(false);
    clock.show(true);
    expect(refreshes).toBe(1);
    // A window shown before the moment changes nothing.
    const early = fakeClock(NOON);
    let none = 0;
    startSeasonClock(MIDNIGHT, () => none++, early.env);
    early.show(true);
    expect(none).toBe(0);
  });

  it("stops cleanly", () => {
    const clock = fakeClock(NOON);
    let refreshes = 0;
    const stop = startSeasonClock(MIDNIGHT, () => refreshes++, clock.env);
    stop();
    clock.advance(86_400_000);
    clock.show(true);
    expect(refreshes).toBe(0);
    expect(clock.timers.size + clock.watchers.size).toBe(0);
  });
});
