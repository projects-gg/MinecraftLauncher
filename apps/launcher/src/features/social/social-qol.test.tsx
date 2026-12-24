// @vitest-environment happy-dom
// SOC-QOL: "Mesajlar" with nothing in it offers friends to write to (those around first) or the way
// to the first one; a message left in the field shows on its row; a complete friend code is looked
// up as soon as it stands in the field, once.
import { cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { afterAll, afterEach, beforeAll, beforeEach, describe, expect, it, vi } from "vitest";
import { api } from "@/lib/api";
import {
  type CodeLookup,
  type Conversation,
  type Friend,
  HIDDEN_SNAPSHOT,
  type SocialSnapshot,
} from "@/lib/api/social-types";
import i18n from "@/lib/i18n";
import { AddPage } from "./add-page";
import { useChat } from "./chat/chat-store";
import { ConversationList } from "./chat/conversation-list";
import { useSocialUi } from "./store";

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
    me: { ...friend("100", "EjderAvcisi", "launcher"), privacy: {} },
    friends,
    chat: { on: true, mailbox: true, perDay: 500, conversations },
  } as unknown as SocialSnapshot;
  useSocialUi.setState({ view, open: true, page: "list", chatConv: null });
}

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

  it("says nothing for blanks alone", () => {
    show([friend("2", "KorAtesi", "launcher")], [conv("d:2:100")]);
    useChat.setState({ drafts: { "d:2:100": "  \n" } });
    render(<ConversationList />);
    expect(rows()[0]).toContain("selam");
  });
});

describe("a friend code typed by hand", () => {
  it("is looked up when it is complete, and Enter on the answer does not ask again", async () => {
    show([], []);
    const lookup = vi.spyOn(api.social, "lookup").mockResolvedValue({
      profile: { id: "9", name: "PixelAvci", username: "pixelavci", avatar: "discord" },
      relation: "none",
      code: "PRJ-7Q2X-9KDA",
    } as CodeLookup);
    render(<AddPage />);
    const field = screen.getByPlaceholderText("PRJ-XXXX-XXXX");
    fireEvent.change(field, { target: { value: "prj 7q2x 9kd" } });
    expect(lookup).not.toHaveBeenCalled();
    fireEvent.change(field, { target: { value: "prj 7q2x 9kda" } });
    expect(lookup).toHaveBeenCalledExactlyOnceWith("PRJ-7Q2X-9KDA");
    await waitFor(() => screen.getByText("PixelAvci"));
    // A symbol past the end changes nothing.
    fireEvent.change(field, { target: { value: "PRJ-7Q2X-9KDA5" } });
    fireEvent.submit(field);
    expect(lookup).toHaveBeenCalledTimes(1);
  });
});
