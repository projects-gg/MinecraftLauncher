// SQOL §1.3: which chat the room panel shows, how the room's refusals read, the rows as chat
// messages, tombstones, and the previews' timing.
import { describe, expect, it } from "vitest";
import i18n from "@/lib/i18n";
import {
  asChatMessage,
  type ChatChoiceInput,
  chatChoice,
  chatInSight,
  deleteFailureOf,
  failureOf,
  heldPeeks,
  livePeeks,
  mayDeleteMsg,
  nextPeekEnd,
  PEEK_MAX,
  PEEK_MS,
  type Peek,
  type ShownMsg,
  shortLine,
  tombstoneOf,
  withPeek,
} from "./rules";

const ME = "100";
const FRIEND = "302";
const OTHER = "909";

const person = (id: string) => ({ id }) as ChatChoiceInput["room"]["people"][number];

type InputChange = Omit<Partial<ChatChoiceInput>, "room"> & {
  room?: Partial<ChatChoiceInput["room"]>;
};

function input(extra: InputChange = {}) {
  const { room, ...rest } = extra;
  return {
    room: { kind: "friend" as const, people: [person(FRIEND)], chat: true, grew: false, ...room },
    calling: null,
    me: ME,
    friends: [FRIEND],
    chatOn: true,
    latched: false,
    ...rest,
  } satisfies ChatChoiceInput;
}

describe("chatChoice", () => {
  it("shows the friend's conversation in a call of two that never grew", () => {
    expect(chatChoice(input())).toEqual({ kind: "dm", conv: "d:100:302", friend: FRIEND });
  });

  it("shows it while the player's call still rings at the friend", () => {
    expect(chatChoice(input({ room: { people: [] }, calling: { friend: FRIEND } }))).toEqual({
      kind: "dm",
      conv: "d:100:302",
      friend: FRIEND,
    });
  });

  it("shows the room's chat once a third came, and keeps it when they left", () => {
    expect(chatChoice(input({ room: { people: [person(FRIEND), person(OTHER)] } }))).toEqual({
      kind: "room",
    });
    // Back to two: the room says it grew (`grew`), or this computer's latch holds it.
    expect(chatChoice(input({ room: { grew: true } }))).toEqual({ kind: "room" });
    expect(chatChoice(input({ latched: true }))).toEqual({ kind: "room" });
  });

  it("shows the room's chat with someone who is no friend, or without chat on", () => {
    expect(chatChoice(input({ friends: [] }))).toEqual({ kind: "room" });
    expect(chatChoice(input({ chatOn: false }))).toEqual({ kind: "room" });
  });

  it("shows the room's chat in a crew room, even with two", () => {
    expect(chatChoice(input({ room: { kind: "crew" } }))).toEqual({ kind: "room" });
  });

  it("shows nothing without the room's chat when no conversation fits", () => {
    expect(chatChoice(input({ room: { kind: "crew", chat: false } }))).toEqual({ kind: "none" });
    expect(chatChoice(input({ friends: [], room: { chat: undefined } }))).toEqual({
      kind: "none",
    });
    // The friend's conversation needs no room chat at all.
    expect(chatChoice(input({ room: { chat: false } })).kind).toBe("dm");
  });

  it("orders the conversation's ids as the service does", () => {
    const choice = chatChoice(
      input({ me: "1000", friends: ["99"], room: { people: [person("99")] } }),
    );
    expect(choice).toEqual({ kind: "dm", conv: "d:99:1000", friend: "99" });
  });
});

describe("failureOf", () => {
  it("words the filters' refusals as chat does", () => {
    expect(failureOf({ code: "rejected", reason: "phone" })).toEqual({ failure: "phone" });
    expect(failureOf({ code: "rejected", reason: "link", rule: "shortener" })).toEqual({
      failure: "link",
      rule: "shortener",
    });
    expect(failureOf({ code: "rejected", reason: "link" })).toEqual({ failure: "link" });
    // The word filter: chat's own "Bu mesaj gönderilemez." with "Düzenle".
    expect(failureOf({ code: "rejected", reason: "words" })).toEqual({ failure: "words" });
    // Too long (the launcher's own check) or no reason: "Bu mesaj gönderilemez." too.
    expect(failureOf({ code: "rejected", reason: "length" })).toEqual({ failure: "invalid" });
    expect(failureOf({ code: "rejected" })).toEqual({ failure: "invalid" });
  });

  it("gives every other refusal its own sentence, the generic one only when nothing answered", () => {
    // Studio switched the stickers off: chat's "Bu özellik şu an kapalı.".
    expect(failureOf({ code: "stickersOff" })).toEqual({ failure: "featureOff" });
    expect(failureOf({ code: "notAllowed" })).toEqual({ failure: "notAllowed" });
    expect(failureOf({ code: "rateLimited" })).toEqual({ failure: "tooFast" });
    expect(failureOf({ code: "muted" })).toEqual({ failure: "muted" });
    expect(failureOf({ code: "limited" })).toEqual({ failure: "limitedLinks" });
    expect(failureOf({ code: "off" })).toEqual({ failure: "off" });
    expect(failureOf({ code: "gone" })).toEqual({ failure: "connection" });
    expect(failureOf({ code: "failed" })).toEqual({ failure: "connection" });
  });

  it("has words for every failure it gives", () => {
    const tr = i18n.getFixedT("tr");
    const words = (failure: string) =>
      i18n.exists(`chat.failure.${failure}`)
        ? tr(`chat.failure.${failure}`)
        : tr(`chat2.failure.${failure}`);
    expect(words(failureOf({ code: "stickersOff" }).failure)).toBe("Bu özellik şu an kapalı.");
    expect(words(failureOf({ code: "notAllowed" }).failure)).toBe(
      "Buraya artık mesaj gönderemezsiniz.",
    );
    expect(words(failureOf({ code: "rejected", reason: "words" }).failure)).toBe(
      "Bu mesaj gönderilemez.",
    );
  });
});

describe("mayDeleteMsg", () => {
  const room = (role: "leader" | "moderator" | "member", can = { kick: false, mute: false }) => ({
    me: { role },
    people: [{ id: "301", can: { ...can, moveTo: false, moderator: false } }],
  });

  it("lets the player take away their own, and those the room lets them act on", () => {
    expect(mayDeleteMsg({ mine: true, from: ME }, room("member"))).toBe(true);
    expect(mayDeleteMsg({ mine: false, from: "301" }, room("member"))).toBe(false);
    expect(
      mayDeleteMsg({ mine: false, from: "301" }, room("moderator", { kick: true, mute: true })),
    ).toBe(true);
    // A moderator on the room's leader: the room's own powers say no.
    expect(mayDeleteMsg({ mine: false, from: "301" }, room("moderator"))).toBe(false);
  });

  it("lets a leader or a moderator take away the messages of someone who left", () => {
    expect(mayDeleteMsg({ mine: false, from: "999" }, room("leader"))).toBe(true);
    expect(mayDeleteMsg({ mine: false, from: "999" }, room("moderator"))).toBe(true);
    expect(mayDeleteMsg({ mine: false, from: "999" }, room("member"))).toBe(false);
  });
});

describe("chatInSight", () => {
  const sight = { panelOnRoom: true, stageFull: false, friendsOpen: false, away: false };

  it("is the panel open on its room, uncovered, the window on screen", () => {
    expect(chatInSight(sight)).toBe(true);
    expect(chatInSight({ ...sight, panelOnRoom: false })).toBe(false);
    expect(chatInSight({ ...sight, stageFull: true })).toBe(false);
    // The friends panel over the docked room panel: a friend's conversation marks nothing read.
    expect(chatInSight({ ...sight, friendsOpen: true })).toBe(false);
    // Minimised: what comes counts unread.
    expect(chatInSight({ ...sight, away: true })).toBe(false);
  });
});

describe("deleteFailureOf", () => {
  it("says why a deletion was refused, and keeps one the room no longer has", () => {
    expect(deleteFailureOf("notAllowed")).toBe("notAllowed");
    expect(deleteFailureOf("off")).toBe("off");
    expect(deleteFailureOf("gone")).toBeNull();
    expect(deleteFailureOf("failed")).toBe("connection");
    expect(deleteFailureOf("rateLimited")).toBe("connection");
    expect(i18n.getFixedT("tr")("roomChat.refused.notAllowed")).toBe("Bu mesajı silemezsiniz.");
  });
});

const shown = (extra: Partial<ShownMsg> = {}): ShownMsg => ({
  key: "r:a",
  id: "a",
  seq: 4,
  from: OTHER,
  mine: false,
  at: 1_000,
  text: "selam",
  state: "sent",
  ...extra,
});

describe("asChatMessage", () => {
  it("gives a row its number, and a way to take it away only to those who may", () => {
    const message = asChatMessage(shown(), true);
    expect(message).toMatchObject({ key: "r:a", id: 4, from: OTHER, text: "selam", edited: false });
    expect(message.deleteUntil).toBe(Number.MAX_SAFE_INTEGER);
    expect(asChatMessage(shown(), false).deleteUntil).toBeUndefined();
  });

  it("keeps the player's own on its way without a number (no menu yet)", () => {
    const message = asChatMessage(
      shown({ key: "n:x", id: undefined, mine: true, state: "sending" }),
      true,
    );
    expect(message.id).toBeUndefined();
    expect(message.deleteUntil).toBeUndefined();
    expect(message.state).toBe("sending");
  });

  it("carries a refusal and a tombstone", () => {
    expect(
      asChatMessage(shown({ state: "failed", failure: "link", failureRule: "ip" }), false),
    ).toMatchObject({ state: "failed", failure: "link", failureRule: "ip" });
    const gone = asChatMessage(shown({ deleted: { by: "mod" } }), true);
    expect(gone.deleted).toEqual({ by: "mod" });
    expect(gone.deleteUntil).toBeUndefined();
  });
});

describe("tombstoneOf", () => {
  it("says who took it away", () => {
    expect(tombstoneOf({ by: "me" }, false)).toBe("mine");
    expect(tombstoneOf({ by: "self" }, true)).toBe("mine");
    expect(tombstoneOf({ by: "self" }, false)).toBe("sender");
    expect(tombstoneOf({ by: "mod" }, true)).toBe("mod");
    expect(tombstoneOf({ by: "staff" }, false)).toBe("staff");
  });
});

const peek = (key: string, until: number): Peek => ({ key, from: OTHER, text: key, until });

describe("previews", () => {
  it("hold at most three, the newest last", () => {
    let list: Peek[] = [];
    for (const key of ["a", "b", "c", "d"]) list = withPeek(list, peek(key, 10));
    expect(list.map((p) => p.key)).toEqual(["b", "c", "d"]);
    expect(PEEK_MAX).toBe(3);
  });

  it("each go 6 s after they came, one timer for the next", () => {
    expect(PEEK_MS).toBe(6_000);
    const list = [peek("a", 6_000), peek("b", 7_500)];
    expect(nextPeekEnd(list, 0)).toBe(6_000);
    expect(livePeeks(list, 6_000).map((p) => p.key)).toEqual(["b"]);
    expect(nextPeekEnd(list, 6_000)).toBe(7_500);
    expect(nextPeekEnd(list, 7_500)).toBeNull();
    expect(livePeeks(list, 7_500)).toEqual([]);
  });

  it("wait while the pointer rests on them", () => {
    const list = [peek("a", 6_000)];
    expect(heldPeeks(list, 2_000)[0]?.until).toBe(8_000);
    expect(heldPeeks(list, 0)[0]?.until).toBe(6_000);
  });
});

describe("shortLine", () => {
  it("is one line, cut with an ellipsis", () => {
    expect(shortLine("a\n b   c")).toBe("a b c");
    expect(shortLine("x".repeat(200), 10)).toBe(`${"x".repeat(9)}…`);
  });
});
