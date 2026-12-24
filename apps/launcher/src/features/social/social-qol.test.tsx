// @vitest-environment happy-dom
// SOC-QOL: "Mesajlar" with nothing in it offers friends to write to (those around first) or the way
// to the first one; a message left in the field shows on its row, one of its own where no message
// went yet; a complete friend code is looked up as soon as it stands in the field, and its answer
// is kept; a held Enter opens a friend's card and presses nothing in it; a crewmate's row ends as a
// friend's; the crew page opened from the crew's chat goes back to it.

import { TooltipProvider } from "@pl/ui";
import {
  cleanup,
  fireEvent,
  render as plainRender,
  screen,
  waitFor,
  within,
} from "@testing-library/react";
import type { ReactElement } from "react";
import { afterAll, afterEach, beforeAll, beforeEach, describe, expect, it, vi } from "vitest";
import { api } from "@/lib/api";
import {
  type CodeLookup,
  type Conversation,
  type Friend,
  HIDDEN_SNAPSHOT,
  type SocialSnapshot,
  type SocialTeam,
  type TeamMember,
} from "@/lib/api/social-types";
import i18n from "@/lib/i18n";
import { AddPage } from "./add-page";
import { useChat } from "./chat/chat-store";
import { Composer } from "./chat/composer";
import { ConversationList } from "./chat/conversation-list";
import { FriendRow } from "./friend-row";
import { FriendsSheet } from "./friends-sheet";
import { useSocNextFlag } from "./next/flag";
import { useSocNextPrefs } from "./next/prefs";
import { useSocialUi } from "./store";
import { TeamMemberRow } from "./team-member";

const friend = (id: string, name: string, state: Friend["state"]): Friend =>
  ({
    id,
    name,
    username: name.toLowerCase(),
    avatar: "discord",
    state,
    dnd: false,
    since: 0,
  }) as unknown as Friend;

/** A friend who plays on Projects: "Katılın" is theirs. */
const onProjects = (id: string, name: string): Friend => ({
  ...friend(id, name, "playing"),
  game: { where: "projects" } as Friend["game"],
});

const conv = (id: string, unread = 0): Conversation => ({
  id,
  peer: id.split(":").find((part) => part !== "d" && part !== "100"),
  unread,
  writable: true,
  failed: false,
  last: { from: "2", mine: false, text: "selam", at: 1_792_521_000_000 },
});

function show(friends: Friend[], conversations: Conversation[]) {
  const view = {
    ...HIDDEN_SNAPSHOT,
    seq: 1,
    enabled: true,
    auth: "signedIn",
    connection: "online",
    loaded: true,
    me: { ...friend("100", "EjderAvcisi", "launcher"), privacy: {} },
    friends,
    chat: { on: true, mailbox: true, perDay: 500, conversations },
  } as unknown as SocialSnapshot;
  useSocialUi.setState({ view, open: true, page: "list", chatConv: null });
}

/** Icon buttons name themselves in tooltips. */
const render = (ui: ReactElement) => plainRender(ui, { wrapper: TooltipProvider });

const rows = () => screen.getAllByRole("listitem").map((row) => row.textContent);

// happy-dom leaves a cancelled animation's `finished` rejection unhandled (a browser marks it
// handled): here it is handled (features/share/live-card.test.tsx).
const animate = Element.prototype.animate;
beforeAll(() => {
  Element.prototype.animate = function handledAnimate(
    this: Element,
    keyframes: Keyframe[] | PropertyIndexedKeyframes | null,
    options?: number | KeyframeAnimationOptions,
  ) {
    const animation = animate.call(this, keyframes, options);
    const cancel = animation.cancel;
    animation.cancel = function handledCancel(this: Animation) {
      this.finished.catch(() => undefined);
      cancel.call(this);
    };
    return animation;
  };
});

afterAll(() => {
  Element.prototype.animate = animate;
});

beforeEach(async () => {
  await i18n.changeLanguage("tr");
  useChat.setState({ drafts: {} });
  useSocNextFlag.setState({ on: false });
  useSocNextPrefs.setState({ ignored: [] });
});

afterEach(() => {
  cleanup();
  vi.restoreAllMocks();
});

describe("an empty Mesajlar", () => {
  it("offers up to five friends, those around first, and opens the conversation", () => {
    show(
      [
        friend("2", "ZumrutKilic", "offline"),
        friend("3", "NetherKral", "launcher"),
        friend("4", "KorAtesi", "playing"),
        friend("5", "KizilEjder", "offline"),
        friend("6", "EnderYolcu", "offline"),
        friend("7", "Obsidyen77", "offline"),
      ],
      [],
    );
    render(<ConversationList />);
    expect(rows()).toHaveLength(5);
    expect(rows()[0]).toContain("KorAtesi");
    expect(rows()[1]).toContain("NetherKral");
    fireEvent.click(screen.getByRole("button", { name: /NetherKral/ }));
    expect(useSocialUi.getState().chatConv).toBe("d:3:100");
    expect(useSocialUi.getState().page).toBe("chat");
  });

  it("leaves out ignored friends before it takes five", () => {
    useSocNextFlag.setState({ on: true });
    useSocNextPrefs.setState({ ignored: ["4"] });
    show([friend("3", "NetherKral", "launcher"), friend("4", "KorAtesi", "playing")], []);
    render(<ConversationList />);
    expect(rows()).toHaveLength(1);
    expect(rows()[0]).toContain("NetherKral");
  });

  it("shows a friend on Projects in the friend list's green", () => {
    show([onProjects("4", "KorAtesi"), friend("3", "NetherKral", "launcher")], []);
    render(<ConversationList />);
    const [first, second] = screen.getAllByRole("listitem");
    expect(first?.querySelector(".text-jade-400")?.textContent).toContain("Projects'te");
    expect(second?.querySelector(".text-jade-400")).toBeNull();
  });

  it("without friends leads to adding one", () => {
    show([], []);
    render(<ConversationList />);
    fireEvent.click(screen.getByRole("button", { name: "Arkadaş Ekleyin" }));
    expect(useSocialUi.getState().page).toBe("add");
  });
});

describe("a message left in the field", () => {
  it("shows on its row, unless something unread waits there", () => {
    show([friend("2", "KorAtesi", "launcher")], [conv("d:2:100")]);
    useChat.setState({ drafts: { "d:2:100": "yarın gelirim" } });
    render(<ConversationList />);
    expect(rows()[0]).toContain("Taslak: yarın gelirim");
    cleanup();
    show([friend("2", "KorAtesi", "launcher")], [conv("d:2:100", 2)]);
    render(<ConversationList />);
    expect(rows()[0]).toContain("selam");
    expect(rows()[0]).not.toContain("Taslak");
  });

  it("has a row of its own where no message went yet, after the pinned conversations", () => {
    useSocNextFlag.setState({ on: true });
    useSocNextPrefs.setState({ pinnedChats: ["d:2:100"] });
    const friends = [friend("2", "KorAtesi", "launcher"), friend("3", "NetherKral", "launcher")];
    // Someone who is no longer a friend ("9") cannot be written to: no row.
    useChat.setState({ drafts: { "d:3:100": "gelir misin", "d:9:100": "selam" } });
    show(friends, []);
    render(<ConversationList />);
    expect(rows()).toHaveLength(1);
    expect(rows()[0]).toContain("NetherKral");
    expect(rows()[0]).toContain("Taslak: gelir misin");
    cleanup();
    show(friends, [conv("d:2:100")]);
    render(<ConversationList />);
    expect(rows()[0]).toContain("KorAtesi");
    expect(rows()[1]).toContain("NetherKral");
    fireEvent.click(screen.getByRole("button", { name: /NetherKral/ }));
    expect(useSocialUi.getState().chatConv).toBe("d:3:100");
  });

  it("says nothing for blanks alone", () => {
    show([friend("2", "KorAtesi", "launcher")], [conv("d:2:100")]);
    useChat.setState({ drafts: { "d:2:100": "  \n" } });
    render(<ConversationList />);
    expect(rows()[0]).toContain("selam");
  });
});

/** An answer as the backend refuses it (`friendlyError` reads the code). */
const refused = (code: string, message: string) =>
  Object.assign(new Error(message), { code, details: "" });

describe("a friend code typed by hand", () => {
  const answer = {
    profile: { id: "9", name: "PixelAvci", username: "pixelavci", avatar: "discord" },
    relation: "none",
    code: "PRJ-7Q2X-9KDA",
  } as CodeLookup;
  const type = (value: string) =>
    fireEvent.change(screen.getByPlaceholderText("PRJ-XXXX-XXXX"), { target: { value } });

  it("is looked up when it is complete, and again only when the player asks", async () => {
    show([], []);
    const lookup = vi.spyOn(api.social, "lookup").mockResolvedValue(answer);
    render(<AddPage />);
    const field = screen.getByPlaceholderText("PRJ-XXXX-XXXX");
    fireEvent.change(field, { target: { value: "prj 7q2x 9kd" } });
    expect(lookup).not.toHaveBeenCalled();
    fireEvent.change(field, { target: { value: "prj 7q2x 9kda" } });
    expect(lookup).toHaveBeenCalledExactlyOnceWith("PRJ-7Q2X-9KDA");
    await waitFor(() => screen.getByText("PixelAvci"));
    // A symbol past the end changes nothing.
    fireEvent.change(field, { target: { value: "PRJ-7Q2X-9KDA5" } });
    // The last character typed again brings the known answer back at once.
    type("PRJ-7Q2X-9KD");
    type("PRJ-7Q2X-9KDA");
    expect(screen.getByText("PixelAvci")).toBeTruthy();
    expect(lookup).toHaveBeenCalledTimes(1);
    fireEvent.submit(field);
    expect(lookup).toHaveBeenCalledTimes(2);
  });

  it("keeps the answer that nobody has it", async () => {
    show([], []);
    const lookup = vi
      .spyOn(api.social, "lookup")
      .mockRejectedValue(refused("SOSYAL-KOD-YOK", "Bu koda ait kimse bulunamadı."));
    render(<AddPage />);
    type("PRJ-7Q2X-9KDA");
    await waitFor(() => screen.getByText("Bu koda ait kimse bulunamadı."));
    type("PRJ-7Q2X-9KD");
    type("PRJ-7Q2X-9KDA");
    expect(screen.getByText("Bu koda ait kimse bulunamadı.")).toBeTruthy();
    expect(lookup).toHaveBeenCalledTimes(1);
  });

  it("asks once while the answer is on its way, and again after a request that failed", async () => {
    show([], []);
    let fail: (error: Error) => void = () => undefined;
    const lookup = vi
      .spyOn(api.social, "lookup")
      .mockImplementationOnce(() => new Promise((_, reject) => (fail = reject)))
      .mockResolvedValue(answer);
    render(<AddPage />);
    type("PRJ-7Q2X-9KDA");
    type("PRJ-7Q2X-9KD");
    type("PRJ-7Q2X-9KDA");
    expect(lookup).toHaveBeenCalledTimes(1);
    fail(refused("SOSYAL-BAGLANTI", "İnternet bağlantınızı kontrol edin."));
    await waitFor(() => screen.getByText("İnternet bağlantınızı kontrol edin."));
    type("PRJ-7Q2X-9KD");
    type("PRJ-7Q2X-9KDA");
    await waitFor(() => screen.getByText("PixelAvci"));
    expect(lookup).toHaveBeenCalledTimes(2);
  });
});

describe("a held Enter", () => {
  it("opens the friend's card from the search and presses nothing in it", async () => {
    // The search shows from eight friends on.
    const others = ["5", "6", "7", "8", "9", "10", "11"].map((id) =>
      friend(id, `Elmas${id}`, "offline"),
    );
    show([...others, onProjects("4", "KorAtesi")], []);
    render(<FriendsSheet />);
    const search = screen.getByRole("textbox", { name: i18n.t("social.list.search") });
    search.focus();
    fireEvent.change(search, { target: { value: "kor" } });
    fireEvent.keyDown(search, { key: "Enter" });
    const card = await screen.findByRole("dialog", { name: "KorAtesi" });
    const join = await waitFor(() => {
      const button = within(card).getByRole("button", { name: "Katılın" });
      expect(document.activeElement).toBe(button);
      return button;
    });
    // `fireEvent` says false when the key's own work (the button's press) was cancelled.
    expect(fireEvent.keyDown(join, { key: "Enter", repeat: true })).toBe(false);
    expect(fireEvent.keyDown(join, { key: " ", repeat: true })).toBe(false);
    expect(fireEvent.keyDown(join, { key: "Tab", repeat: true })).toBe(true);
    // A press of its own works, and a held Space still types in the search.
    expect(fireEvent.keyDown(join, { key: "Enter" })).toBe(true);
    expect(fireEvent.keyDown(search, { key: " ", repeat: true })).toBe(true);
  });

  it("does not send the message left in the conversation it opened", () => {
    show([friend("2", "KorAtesi", "launcher")], [conv("d:2:100")]);
    useChat.setState({ drafts: { "d:2:100": "yarın gelirim" } });
    const send = vi.spyOn(api.social, "chatSend").mockResolvedValue("sent");
    render(
      <Composer
        conv="d:2:100"
        crew={false}
        state={{ kind: "open" }}
        editing={null}
        notice={null}
        onCancelEdit={() => undefined}
        onEditLast={() => undefined}
        onSent={() => undefined}
      />,
    );
    const field = screen.getByRole("textbox");
    fireEvent.keyDown(field, { key: "Enter", repeat: true });
    expect(send).not.toHaveBeenCalled();
    fireEvent.keyDown(field, { key: "Enter" });
    expect(send).toHaveBeenCalledTimes(1);
  });
});

describe("a crewmate's row", () => {
  const crewmate = (extra: Partial<TeamMember>): TeamMember =>
    ({
      ...onProjects("4", "KorAtesi"),
      role: "member",
      moderator: false,
      me: false,
      friend: true,
      blocked: false,
      joinedAt: 0,
      ...extra,
    }) as unknown as TeamMember;
  const team = {
    id: "aaaaaaaaaaaaaaaa",
    name: "Gece Kartalları",
    members: [],
  } as unknown as SocialTeam;
  const ends = () =>
    screen
      .getAllByRole("button")
      .slice(1)
      .map((button) => button.getAttribute("aria-label") ?? button.textContent);

  it("ends as a friend's row: the menu, the messages, Katılın", () => {
    show([onProjects("4", "KorAtesi")], [conv("d:4:100")]);
    render(<FriendRow friend={onProjects("4", "KorAtesi")} favorite={false} />);
    const friendsEnd = ends();
    cleanup();
    render(<TeamMemberRow member={crewmate({})} team={team} />);
    expect(ends()).toEqual(friendsEnd);
    expect(friendsEnd.slice(1)).toEqual(["KorAtesi, Mesaj", "Katılın"]);
    cleanup();
    show([onProjects("4", "KorAtesi")], [conv("d:4:100", 2)]);
    render(<TeamMemberRow member={crewmate({})} team={team} line="where" />);
    fireEvent.click(screen.getByRole("button", { name: "KorAtesi, 2 okunmamış mesaj" }));
    expect(useSocialUi.getState().chatFrom).toBe("team");
  });

  it("offers no message to a crewmate who is not a friend", () => {
    show([], [conv("d:4:100", 2)]);
    render(<TeamMemberRow member={crewmate({ friend: false })} team={team} />);
    expect(ends()).toHaveLength(2);
  });
});

describe("the crew page opened from the crew's chat", () => {
  const crewChat = "c:aaaaaaaaaaaaaaaa";
  const place = () => {
    const ui = useSocialUi.getState();
    return [ui.page, ui.chatFrom, ui.direction];
  };

  it("goes back to that chat, and from there where the chat came from", () => {
    show([], []);
    useSocialUi.getState().openChat(crewChat, { from: "list" });
    useSocialUi.getState().openTeamFromChat("aaaaaaaaaaaaaaaa");
    expect(place()).toEqual(["team", "list", 1]);
    // Someone's chat and "Ekip bul" opened from there come back to it.
    useSocialUi.getState().openChat("d:4:100", { from: "team" });
    useSocialUi.getState().goTo("team");
    useSocialUi.getState().goTo("discover");
    useSocialUi.getState().goTo("team");
    useSocialUi.getState().leaveTeam();
    expect(useSocialUi.getState().chatConv).toBe(crewChat);
    expect(place()).toEqual(["chat", "list", -1]);
    // The way back is used up: the crew page from the list goes back to the list.
    useSocialUi.getState().goTo("list");
    useSocialUi.getState().goTo("team");
    useSocialUi.getState().leaveTeam();
    expect(useSocialUi.getState().page).toBe("list");
  });

  it("goes back to the list when the chat itself was opened from the crew page", () => {
    show([], []);
    useSocialUi.getState().openChat(crewChat, { from: "team" });
    useSocialUi.getState().openTeamFromChat("aaaaaaaaaaaaaaaa");
    useSocialUi.getState().leaveTeam();
    expect(useSocialUi.getState().page).toBe("list");
  });
});
