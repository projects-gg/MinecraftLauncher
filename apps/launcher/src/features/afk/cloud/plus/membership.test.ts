import { describe, expect, it } from "vitest";
import type { CloudAccount, CloudOverview } from "../api";
import { endedLately, isPlusAccount, plusRefusal, wasPlusAccount } from "./membership";
import { endedDay } from "./time";

const NOW = 1_800_000_000;
const DAY = 86_400;

const account = (tier: string, plusUntil: number | null) =>
  ({ tier, plusUntil }) as Pick<CloudAccount, "tier" | "plusUntil">;
const kind = (tier: string, plusUntil: number | null) => {
  const one = account(tier, plusUntil);
  return [isPlusAccount(one, NOW), wasPlusAccount(one, NOW)];
};

describe("who has AFK+", () => {
  it("is what the service says, and an ended one is not one that cannot be reached", () => {
    expect(kind("plus", NOW + DAY)).toEqual([true, false]);
    // The computer's clock may be ahead: the tier decides.
    expect(kind("plus", NOW - 60)).toEqual([true, false]);
    expect(kind("plain", NOW - DAY)).toEqual([false, true]);
    expect(kind("plain", null)).toEqual([false, false]);
    expect([isPlusAccount(null), wasPlusAccount(undefined)]).toEqual([false, false]);
  });

  it("reads the end where an older service gives no tier", () => {
    expect(kind("", NOW + DAY)).toEqual([true, false]);
    expect(kind("", NOW - DAY)).toEqual([false, true]);
  });

  it("says it on the card for a month", () => {
    expect(endedLately(account("plain", NOW - 3 * DAY), NOW)).toBe(true);
    expect(endedLately(account("plain", NOW - 31 * DAY), NOW)).toBe(false);
    expect(endedLately(account("plus", NOW + DAY), NOW)).toBe(false);
  });

  it("names the day with its ending", () => {
    const christmas = Date.UTC(2026, 11, 24, 12) / 1000;
    expect(endedDay(christmas, "tr")).toBe("24\u00a0Aralık'ta");
    expect(endedDay(christmas, "en")).toBe("24\u00a0December");
  });
});

describe("why AFK+ cannot be bought", () => {
  const overview = (
    offer: Record<string, unknown> | null,
    canBuy: Record<string, unknown> = { ok: true, reason: null, until: null },
  ) =>
    ({
      plus: offer && { mode: "on", sales: true, stock: { soldOut: false }, ...offer },
      plusMe: { canBuy, restricted: null },
    }) as unknown as CloudOverview;
  const reason = (...of: Parameters<typeof overview>) => plusRefusal(overview(...of))?.key ?? null;

  it("is said in the site's order", () => {
    expect(reason({})).toBeNull();
    expect(reason(null)).toBe("off");
    expect(reason({ mode: "paused", sales: false })).toBe("paused");
    expect(reason({ sales: false })).toBe("salesClosed");
    expect(reason({ stock: { soldOut: true } })).toBe("soldOut");
    expect(reason({}, { ok: false, reason: "plus_invite_only", until: null })).toBe("inviteOnly");
    expect(reason({}, { ok: false, reason: "plus_restricted", until: null })).toBe("restricted");
    expect(plusRefusal(overview({}, { ok: false, reason: "plus_restricted", until: NOW }))).toEqual(
      { key: "restrictedUntil", until: NOW },
    );
  });
});
