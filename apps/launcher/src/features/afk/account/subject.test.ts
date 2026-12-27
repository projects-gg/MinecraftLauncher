import { describe, expect, it } from "vitest";
import type { AfkAccount } from "@/lib/api";
import type { CloudAccount, CloudPageData } from "../cloud/api";
import { accountPlace, accountSearch, isAccountPath } from "./search";
import { siblingsOf, subjectOf } from "./subject";

const here = (id: string, nickname: string, kind = "stopped") =>
  ({ id, nickname, server: "play.projects.gg", state: { kind } }) as unknown as AfkAccount;

const cloud = (id: string, name: string, state = "running") =>
  ({
    id,
    name,
    server: { host: "play.projects.gg", port: 0 },
    desired: "run",
    hold: null,
    expired: false,
    live: { state, since: 1, reason: null, attempt: null, retryAt: null },
  }) as unknown as CloudAccount;

function page(
  accounts: CloudAccount[],
  over: { session?: string; available?: boolean; now?: number | null; twins?: unknown[] } = {},
): CloudPageData {
  return {
    overview: {
      available: over.available ?? true,
      session: over.session ?? "signedIn",
      now: over.now === undefined ? 1_700_000_000 : over.now,
      accounts,
    },
    twins: over.twins ?? [],
  } as unknown as CloudPageData;
}

describe("the account an address means", () => {
  it("waits for the read before it says anything", () => {
    expect(subjectOf("here", "a", undefined, undefined).kind).toBe("loading");
    expect(subjectOf("cloud", "a", [], undefined).kind).toBe("loading");
    // A list on its way may still bring it (an account just moved to the cloud).
    expect(subjectOf("here", "a", [], undefined, true).kind).toBe("loading");
    expect(subjectOf("cloud", "a", [], page([]), true).kind).toBe("loading");
  });

  it("finds it in its own place: the ids of the two may collide", () => {
    const desktop = [here("same", "KasaBekcisi")];
    const data = page([cloud("same", "Firtina_AFK")]);
    expect(subjectOf("here", "same", desktop, data)).toMatchObject({
      kind: "here",
      account: { nickname: "KasaBekcisi" },
    });
    expect(subjectOf("cloud", "same", desktop, data)).toMatchObject({
      kind: "cloud",
      account: { name: "Firtina_AFK" },
    });
  });

  it("is gone only after a read that could know", () => {
    expect(subjectOf("here", "a", [], undefined).kind).toBe("gone");
    expect(subjectOf("cloud", "a", [], page([])).kind).toBe("gone");
    // Nobody signed in: the page asks for it.
    expect(subjectOf("cloud", "a", [], page([], { session: "signedOut" })).kind).toBe("signedOut");
    // No answer: that says nothing about the account.
    expect(subjectOf("cloud", "a", [], page([], { available: false })).kind).toBe("unread");
    expect(subjectOf("cloud", "a", [], page([], { session: "failed" })).kind).toBe("unread");
    expect(subjectOf("cloud", "a", [], page([], { now: null })).kind).toBe("unread");
  });
});

describe("the accounts one press away", () => {
  const list = (desktop: AfkAccount[], data: CloudPageData, place: "here" | "cloud", id: string) =>
    siblingsOf(desktop, data, place, id).map(
      (one) => `${one.current ? "*" : ""}${one.place}:${one.name}`,
    );

  it("stand in the list's order, the open one marked", () => {
    const desktop = [here("a", "KasaBekcisi"), here("b", "TarlaBot_1")];
    const data = page([cloud("c", "Firtina_AFK")]);
    expect(list(desktop, data, "here", "b")).toEqual([
      "here:KasaBekcisi",
      "*here:TarlaBot_1",
      "cloud:Firtina_AFK",
    ]);
  });

  it("show an account in both places once, open in either", () => {
    const desktop = [here("a", "KasaBekcisi"), here("d", "Madenci07")];
    const data = page([cloud("c", "Madenci07")], { twins: [{ desktopId: "d", cloudId: "c" }] });
    expect(list(desktop, data, "cloud", "c")).toEqual(["here:KasaBekcisi", "*cloud:Madenci07"]);
    expect(list(desktop, data, "here", "d")).toEqual(["here:KasaBekcisi", "*cloud:Madenci07"]);
  });
});

describe("the page's address", () => {
  it("drops what it does not know", () => {
    expect(accountSearch({ tab: "live", view: "inventory", fix: "login" })).toEqual({
      tab: "live",
      view: "inventory",
      fix: "login",
    });
    expect(accountSearch({ tab: "x", view: 3, fix: true })).toEqual({
      tab: undefined,
      view: undefined,
      fix: undefined,
    });
    expect(accountPlace("here")).toBe("here");
    expect(accountPlace("elsewhere")).toBeNull();
  });

  it("is one account's own", () => {
    expect(isAccountPath("/afk/here/afk1", "here", "afk1")).toBe(true);
    expect(isAccountPath("/afk/cloud/afk1", "here", "afk1")).toBe(false);
    expect(isAccountPath("/afk", "here", "afk1")).toBe(false);
  });
});
