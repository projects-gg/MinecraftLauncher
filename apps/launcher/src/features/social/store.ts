import { create } from "zustand";
import { persist } from "zustand/middleware";
import {
  HIDDEN_SNAPSHOT,
  type MarkDef,
  type ReportReason,
  type ReportTarget,
  type SignInFailure,
  type SocialProfile,
  type SocialSnapshot,
  type StatusMode,
} from "@/lib/api/social-types";
import { type ChatMutes, crewOf } from "./chat/conversations";
import type { HomeHint } from "./model";
import { shownView } from "./next/view";

/** CREW-DISCOVER: "discover" is "Ekip bul", one step below the crew page it opens from. "chat" is a
 * conversation, a friend's or a crew's (CREW-UI: the crew page opens its chat with "Sohbete Git"). */
export type SocialPage = "list" | "add" | "settings" | "team" | "chat" | "discover";

/** The list page's two halves: friends, and the conversations ("Mesajlar"). */
export type ListTab = "friends" | "messages";

/** What "Rapor et" is about, with what the dialog shows of it. */
export interface ReportRequest {
  target: ReportTarget;
  /** The player, the crew or the message's sender, as the lists show them. */
  name: string;
  /** Their picture (a player or a sender). */
  person?: Pick<SocialProfile, "name" | "avatar" | "avatarUrl">;
  /** A crew's look. */
  crew?: { emblem: string; color: string; frame: string };
  /** The reported message's text. */
  text?: string;
  /** Reported from a plan card (FIX2): the plan's time as shown, and its note. */
  plan?: { when: string; note?: string };
  /** Reported from a reaction's list (CHAT2): the reaction. */
  reaction?: { e: string };
  /** A crew invite: the player may report the inviter instead of the crew. */
  inviter?: {
    target: ReportTarget;
    name: string;
    person: Pick<SocialProfile, "name" | "avatar" | "avatarUrl">;
  };
  /**
   * SQOL-U3: a report that goes another way than the friends service's own (a voice room's chat:
   * the room seals what was said). The dialog is the same; without it, it goes to the service.
   */
  send?: (reason: ReportReason, note: string | undefined, block: boolean) => Promise<void>;
}

/** Where a menu sends the player on the team page: editing, the invite list, or leaving. */
export type TeamIntent = "edit" | "invite" | "leave";

/** Pages deeper in the panel than the list slide in from the right. */
const DEPTH: Record<SocialPage, number> = {
  list: 0,
  add: 1,
  settings: 1,
  team: 1,
  chat: 2,
  discover: 2,
};

interface SocialUi {
  /** The latest snapshot from the backend (hidden until the first one arrives), as shown: with
   * SOC-NEXT, friends under the nicknames the player gave them (next/view.ts). */
  view: SocialSnapshot;
  /** The same snapshot as the backend sent it. */
  raw: SocialSnapshot;
  /** Keeps the newest snapshot: an older one (out-of-order event) is ignored. */
  setView: (view: SocialSnapshot) => void;
  /** Shows the last snapshot again: a nickname or SOC-NEXT's switch changed. */
  reshow: () => void;

  open: boolean;
  page: SocialPage;
  /** Direction of the last page change: 1 deeper, -1 back. */
  direction: 1 | -1;
  /** A friend code to look up when the add page opens (`projects://friend/…`). */
  prefillCode: string | null;
  /** A crew invite link to look up on "Ekip kur ya da katıl" (`projects://crew/…`, TEAM5). */
  prefillLink: string | null;
  /** Focus goes back here when the panel closes. */
  returnFocus: HTMLElement | null;
  openPanel: (options?: {
    page?: SocialPage;
    code?: string;
    link?: string;
    from?: HTMLElement | null;
    /** The list page's tab to show for this visit (a request's or an invite's "Göster":
     * "Arkadaşlar"); without it a fresh opening shows the tab the player last picked. */
    tab?: ListTab;
  }) => void;
  closePanel: () => void;
  /**
   * The friend list's search: kept while another page of the panel is open (a friend's chat,
   * "Geri" brings the same filtered list back), cleared when the panel closes.
   */
  listQuery: string;
  setListQuery: (query: string) => void;
  goTo: (page: SocialPage) => void;
  takePrefill: () => string | null;
  takeLink: () => string | null;

  /** The browser page of the sign-in in progress ("Tarayıcıyı yeniden aç"). */
  signInUrl: string | null;
  signInError: SignInFailure | null;
  setSignIn: (url: string | null, error?: SignInFailure | null) => void;

  /** Friend id → when "Birlikte oyna" may be sent again (ms). */
  inviteCooldown: Record<string, number>;
  coolDown: (id: string, until: number) => void;

  /** The new-computer question was answered (or not needed): backups may be written. */
  restoreSettled: boolean;
  setRestoreSettled: (settled: boolean) => void;

  /** Grows when the friends button should light up once, wherever it is (a Home invitation was
   * closed: this is where friends live). */
  entryCue: number;
  cueEntry: () => void;

  /** A new category's name is asked under the list (`friend` goes into it once it is named). */
  categoryDraft: { friend?: string } | null;
  setCategoryDraft: (draft: { friend?: string } | null) => void;

  /** The team page opens at this (a menu's "Takımı düzenle", "Davet et", "Takımdan ayrıl"). */
  teamIntent: TeamIntent | null;
  /** Opens the crew page (on `crew`, one of several, when given) and at `intent`. */
  openTeam: (intent?: TeamIntent, crew?: string) => void;
  /** The crew chat whose name opened the crew page (SOC-QOL), with that chat's own way back. */
  teamFrom: { conv: string; from: SocialPage } | null;
  /** The crew page of the chat on screen, from its header: "Geri" there returns to the chat. */
  openTeamFromChat: (crew: string) => void;
  /** "Geri" on the crew page: the chat it was opened from, else the list. */
  leaveTeam: () => void;
  takeTeamIntent: () => TeamIntent | null;
  /** The crew the crew page shows (several crews): a crew's id, "new" for "Ekip kur ya da
   * katıl", or null for the first (the primary crew). This session only. */
  crewTab: string | null;
  setCrewTab: (tab: string | null) => void;

  /** "Ekiplerini çağır": the picker of crews to call is open, with these ticked. */
  callPicker: string[] | null;
  openCallPicker: (ticked: string[]) => void;
  closeCallPicker: () => void;

  /** A status just chosen, shown until the service confirms it (the old one comes back on failure). */
  statusPending: StatusMode | null;
  setStatusPending: (status: StatusMode | null) => void;
  /** The crew tag just put on (a crew's id) or taken off (null), shown until the service's list
   * shows it (TEAM6); undefined while nothing waits. */
  badgePending: string | null | undefined;
  setBadgePending: (badge: string | null | undefined) => void;

  /** Crew calls whose Home line the player closed with × (this session only; not an answer). */
  closedCalls: string[];
  closeCall: (id: string) => void;
  /** Crew plans whose Home line the player closed with × (this session only; TEAM5). */
  closedPlans: string[];
  closePlan: (id: string) => void;
  /** Home's "Ekibini yanına çağır" was closed with × on this server (`callLineKey`): it comes
   * back on another one. This session only. */
  callLineClosed: string | null;
  closeCallLine: (on: string | null) => void;
  /** "Ekibi çağır" waits until then (ms): the service refused a call that came too soon. */
  callRefusedUntil: number;
  /** When the player last called from here (ms), for the five minutes between calls. */
  lastCallAt: number | null;
  setCallWait: (change: { refusedUntil?: number; lastCallAt?: number }) => void;

  /** The list page shows friends or the conversations. A fresh opening shows the tab the player
   * last picked (`useSocialPrefs` `listTab`, CREW-UI), unless it asks for one. */
  listTab: ListTab;
  /** The player picks a tab: shown now and remembered on this computer. */
  setListTab: (tab: ListTab) => void;
  /** The conversation the chat page shows, and the page it came from (back goes there). */
  chatConv: string | null;
  chatFrom: SocialPage;
  /**
   * Opens a conversation on the chat page, a friend's or a crew's (CREW-UI: a crew's chat is no
   * longer a tab of its crew page). Back goes to `from`, else to the page the panel was on; with the
   * panel closed or on another chat, a crew's chat goes back to its own crew page, a friend's to
   * the list.
   */
  openChat: (conv: string, options?: { from?: SocialPage }) => void;
  /**
   * The conversation `openChat` opened to be written in (a row, "Mesaj", "Sohbete Git", a toast's
   * "Yanıtla"): its field takes the focus once it shows (CHAT-PROD).
   */
  chatFocus: string | null;
  /** The conversation on screen takes the focus asked for it (true once). */
  takeChatFocus: (conv: string) => boolean;
  /**
   * SQOL-U3: conversations on screen outside this panel (the room panel shows a call's friend's
   * messages), how many places show each: they are read there and their notices stay quiet.
   */
  shownElsewhere: Readonly<Record<string, number>>;
  /** A conversation came on screen outside this panel (`on`), or went. */
  showElsewhere: (conv: string, on: boolean) => void;
  /** "Rapor et" is open about this. */
  report: ReportRequest | null;
  openReport: (request: ReportRequest) => void;
  closeReport: () => void;
}

/**
 * The friend list itself is on screen: the panel open on its list page and, with chat on, on the
 * "Arkadaşlar" tab. Requests, invites and calls show there in place; the "Mesajlar" tab shows only
 * conversations, so their toasts still come then.
 */
export function friendListShown(ui: {
  open: boolean;
  page: SocialPage;
  listTab: ListTab;
  view: { chat?: unknown };
}): boolean {
  return ui.open && ui.page === "list" && (!ui.view.chat || ui.listTab === "friends");
}

/** A conversation is on screen: the panel open on its chat page (a friend's or a crew's), or
 * (SQOL-U3) another place shows it (the room panel). */
export function conversationShown(
  ui: {
    open: boolean;
    page: SocialPage;
    chatConv: string | null;
    shownElsewhere?: Readonly<Record<string, number>>;
  },
  conv: string,
): boolean {
  return (
    (ui.open && ui.page === "chat" && ui.chatConv === conv) || (ui.shownElsewhere?.[conv] ?? 0) > 0
  );
}

/** That crew's page is on screen: the panel open on it (with several crews, on its tab). */
export function crewPageShown(
  ui: {
    open: boolean;
    page: SocialPage;
    crewTab: string | null;
    view: { crew: { multi?: boolean }; crews: readonly { id: string }[] };
  },
  id: string,
): boolean {
  if (!ui.open || ui.page !== "team") return false;
  const crews = ui.view.crews;
  const shown = ui.view.crew.multi
    ? (crews.find((crew) => crew.id === ui.crewTab) ?? crews[0])
    : crews[0];
  return shown?.id === id;
}

/** The list page's tab the player last picked (a value this version does not know: friends). */
function rememberedTab(): ListTab {
  return useSocialPrefs.getState().listTab === "messages" ? "messages" : "friends";
}

/** The same badge catalogue (BADGES-UI) in two snapshots. */
function sameMarkDefs(a: readonly MarkDef[] | undefined, b: readonly MarkDef[] | undefined) {
  return a === b || (a !== undefined && b !== undefined && JSON.stringify(a) === JSON.stringify(b));
}

export const useSocialUi = create<SocialUi>()((set, get) => ({
  view: HIDDEN_SNAPSHOT,
  raw: HIDDEN_SNAPSHOT,
  setView: (next) => {
    if (next.seq < get().view.seq) return;
    // The same catalogue keeps the array already held: badges drawn from it stay as they are.
    const defs = get().view.markDefs;
    const raw =
      defs !== next.markDefs && sameMarkDefs(defs, next.markDefs)
        ? { ...next, markDefs: defs }
        : next;
    const view = shownView(raw);
    // A tag change under way ends once the list shows it.
    const pending = get().badgePending;
    const settled = pending !== undefined && (view.me?.badge?.crew ?? null) === pending;
    set(settled ? { view, raw, badgePending: undefined } : { view, raw });
    if (!view.enabled && get().open) set({ open: false });
  },
  reshow: () => set((s) => ({ view: shownView(s.raw) })),

  open: false,
  page: "list",
  direction: 1,
  prefillCode: null,
  prefillLink: null,
  returnFocus: null,
  openPanel: (options) => {
    const page = options?.page ?? "list";
    set((s) => ({
      open: true,
      // A refusal from the last sign-in attempt is gone when the panel opens again.
      ...(s.open ? {} : { signInError: null }),
      page,
      direction: DEPTH[page] >= DEPTH[s.page] ? 1 : -1,
      prefillCode: options?.code ?? s.prefillCode,
      // A tab asked for shows for this visit only; a fresh opening shows the player's own pick
      // (CREW-UI: kept across starts), one already open stays where it is.
      ...(options?.tab ? { listTab: options.tab } : s.open ? {} : { listTab: rememberedTab() }),
      // An invite link opens "Ekip kur ya da katıl", where it is looked up.
      ...(options?.link ? { prefillLink: options.link, crewTab: "new" } : {}),
      returnFocus:
        options?.from ??
        (document.activeElement instanceof HTMLElement ? document.activeElement : null),
      teamFrom: null,
    }));
  },
  closePanel: () => set({ open: false, categoryDraft: null, teamIntent: null, listQuery: "" }),
  listQuery: "",
  setListQuery: (listQuery) => set({ listQuery }),
  goTo: (page) =>
    set((s) => ({
      page,
      direction: DEPTH[page] >= DEPTH[s.page] ? 1 : -1,
      categoryDraft: page === "list" ? s.categoryDraft : null,
      // A chat or "Ekip bul" opened from the crew page comes back to it: only the pages beside it
      // end the way back to the chat it was opened from.
      teamFrom: page === "team" || DEPTH[page] > DEPTH.team ? s.teamFrom : null,
    })),
  takePrefill: () => {
    const code = get().prefillCode;
    if (code) set({ prefillCode: null });
    return code;
  },
  takeLink: () => {
    const link = get().prefillLink;
    if (link) set({ prefillLink: null });
    return link;
  },

  signInUrl: null,
  signInError: null,
  setSignIn: (signInUrl, error = null) => set({ signInUrl, signInError: error }),

  inviteCooldown: {},
  coolDown: (id, until) => set((s) => ({ inviteCooldown: { ...s.inviteCooldown, [id]: until } })),

  restoreSettled: true,
  setRestoreSettled: (restoreSettled) => set({ restoreSettled }),

  entryCue: 0,
  cueEntry: () => set((s) => ({ entryCue: s.entryCue + 1 })),

  categoryDraft: null,
  setCategoryDraft: (categoryDraft) => set({ categoryDraft }),

  teamIntent: null,
  openTeam: (intent, crew) => {
    get().goTo("team");
    set((s) => ({ teamIntent: intent ?? null, crewTab: crew ?? s.crewTab }));
  },
  teamFrom: null,
  openTeamFromChat: (crew) => {
    const { chatConv, chatFrom, openTeam } = get();
    openTeam(undefined, crew);
    // From the crew page itself the header is the way back to it; from elsewhere the page is one
    // step deeper, so it slides in as one.
    if (chatConv && chatFrom !== "team") {
      set({ teamFrom: { conv: chatConv, from: chatFrom }, direction: 1 });
    }
  },
  leaveTeam: () => {
    const { teamFrom, goTo, openChat } = get();
    if (!teamFrom) {
      goTo("list");
      return;
    }
    openChat(teamFrom.conv, { from: teamFrom.from });
    set({ direction: -1 });
  },
  takeTeamIntent: () => {
    const intent = get().teamIntent;
    if (intent) set({ teamIntent: null });
    return intent;
  },
  crewTab: null,
  setCrewTab: (crewTab) => set({ crewTab }),

  callPicker: null,
  openCallPicker: (ticked) => set({ callPicker: ticked }),
  closeCallPicker: () => set({ callPicker: null }),

  statusPending: null,
  setStatusPending: (statusPending) => set({ statusPending }),
  badgePending: undefined,
  setBadgePending: (badgePending) => set({ badgePending }),

  callLineClosed: null,
  closeCallLine: (callLineClosed) => set({ callLineClosed }),
  closedCalls: [],
  closeCall: (id) =>
    set((s) =>
      s.closedCalls.includes(id) ? s : { closedCalls: [...s.closedCalls, id].slice(-32) },
    ),
  closedPlans: [],
  closePlan: (id) =>
    set((s) =>
      s.closedPlans.includes(id) ? s : { closedPlans: [...s.closedPlans, id].slice(-32) },
    ),
  callRefusedUntil: 0,
  lastCallAt: null,
  setCallWait: ({ refusedUntil, lastCallAt }) =>
    set((s) => ({
      callRefusedUntil: refusedUntil ?? s.callRefusedUntil,
      lastCallAt: lastCallAt ?? s.lastCallAt,
    })),

  listTab: "friends",
  setListTab: (listTab) => {
    set({ listTab });
    useSocialPrefs.getState().set("listTab", listTab);
  },
  chatConv: null,
  chatFrom: "list",
  openChat: (conv, options) => {
    const s = get();
    const crew = crewOf(conv);
    // The page the panel shows now, when there is one to come back to; the conversation on screen
    // opened again keeps its way back.
    const here = s.open && s.page !== "chat" ? s.page : null;
    const again = s.open && s.page === "chat" && s.chatConv === conv;
    const from = options?.from ?? (again ? s.chatFrom : (here ?? (crew ? "team" : "list")));
    if (!s.open) s.openPanel({ page: "chat" });
    else s.goTo("chat");
    set({
      chatConv: conv,
      chatFrom: from,
      chatFocus: conv,
      // In the chat again that the crew page was opened from: its own way back holds.
      ...(s.teamFrom?.conv === conv ? { teamFrom: null } : {}),
      // Back to the crew page shows the crew the player was on; reached from elsewhere, it shows
      // this chat's crew.
      ...(crew && from === "team" && here !== "team" && !again ? { crewTab: crew } : {}),
    });
  },
  chatFocus: null,
  takeChatFocus: (conv) => {
    if (get().chatFocus !== conv) return false;
    set({ chatFocus: null });
    return true;
  },
  shownElsewhere: {},
  showElsewhere: (conv, on) =>
    set((s) => {
      const count = (s.shownElsewhere[conv] ?? 0) + (on ? 1 : -1);
      const next: Record<string, number> = { ...s.shownElsewhere };
      if (count > 0) next[conv] = count;
      else delete next[conv];
      return { shownElsewhere: next };
    }),
  report: null,
  openReport: (report) => set({ report }),
  closeReport: () => set({ report: null }),
}));

/** Friend preferences kept on this computer (and in the settings backup). */
interface SocialPrefs {
  /** The opt-in screen was accepted (Discord sign-in pressed there), Unix ms. */
  consentAt: number | null;
  favorites: string[];
  notifyFavoriteOnline: boolean;
  notifyFavoriteProjects: boolean;
  /**
   * "Çevrimiçi olunca bildir" chosen for one friend: on (true) or off (false). Friends without an
   * entry follow the favourites' setting ("Favorilerim çevrimiçi olunca").
   */
  onlineAlerts: Record<string, boolean>;
  /** "Ekip çağrıları": a teammate's call shows a toast and a notification (on by default). */
  notifyCrewCalls: boolean;
  /** "Ekip arkadaşların Projects'e girince" (off by default). */
  notifyCrewProjects: boolean;
  /** Back up launcher preferences to the friends service. */
  backup: boolean;
  /** Fingerprint of the last uploaded backup (skips uploads that change nothing). */
  backupFingerprint: string | null;
  /** Home's invitations the player closed (only on this computer, not in the backup). */
  closedHints: HomeHint[];
  /** Folded friend categories and the team section (a view of this computer only: the
   * categories themselves live with the account). */
  collapsed: string[];
  /** "Ekip sohbeti bildirimleri": crew chat messages are told like direct ones (off by default:
   * crew chat only counts unread). */
  notifyCrewChat: boolean;
  /** "Katılma istekleri": a request to join a crew the player answers is told (on by default). */
  notifyJoinRequests: boolean;
  /** "Plan hatırlatmaları": "Geliyorum" and "Belki" ring 10 minutes before (on by default). */
  notifyPlans: boolean;
  /** The list page's tab the player last picked (CREW-UI): a fresh opening of the panel shows it.
   * A view of this computer only, like `collapsed` (not in the backup). */
  listTab: ListTab;
  /** Conversations muted on this computer ("Sessize al"): until when (ms), or null until unmuted. */
  chatMutes: ChatMutes;
  setChatMute: (conv: string, until: number | null | undefined) => void;
  setConsent: () => void;
  toggleFavorite: (id: string) => void;
  setOnlineAlert: (id: string, on: boolean) => void;
  closeHint: (hint: HomeHint) => void;
  toggleCollapsed: (id: string) => void;
  set: <K extends keyof SocialPrefValues>(key: K, value: SocialPrefValues[K]) => void;
}

export type SocialPrefValues = Omit<
  SocialPrefs,
  | "setConsent"
  | "toggleFavorite"
  | "setOnlineAlert"
  | "closeHint"
  | "toggleCollapsed"
  | "set"
  | "setChatMute"
>;

export const useSocialPrefs = create<SocialPrefs>()(
  persist(
    (set) => ({
      consentAt: null,
      favorites: [],
      notifyFavoriteOnline: true,
      notifyFavoriteProjects: true,
      onlineAlerts: {},
      notifyCrewCalls: true,
      notifyCrewProjects: false,
      backup: true,
      backupFingerprint: null,
      closedHints: [],
      collapsed: [],
      notifyCrewChat: false,
      notifyJoinRequests: true,
      notifyPlans: true,
      listTab: "friends",
      chatMutes: {},
      setChatMute: (conv, until) =>
        set((s) => {
          const next: Record<string, number | null> = { ...s.chatMutes };
          if (until === undefined) delete next[conv];
          else next[conv] = until;
          // Timed mutes that ended go (the list stays small).
          const now = Date.now();
          for (const [key, value] of Object.entries(next)) {
            if (value !== null && value <= now) delete next[key];
          }
          return { chatMutes: next };
        }),
      setConsent: () => set({ consentAt: Date.now() }),
      toggleFavorite: (id) =>
        set((s) => ({
          favorites: s.favorites.includes(id)
            ? s.favorites.filter((f) => f !== id)
            : [...s.favorites, id],
        })),
      setOnlineAlert: (id, on) => set((s) => ({ onlineAlerts: { ...s.onlineAlerts, [id]: on } })),
      closeHint: (hint) =>
        set((s) => (s.closedHints.includes(hint) ? s : { closedHints: [...s.closedHints, hint] })),
      toggleCollapsed: (id) =>
        set((s) => ({
          collapsed: s.collapsed.includes(id)
            ? s.collapsed.filter((c) => c !== id)
            : [...s.collapsed, id].slice(-64),
        })),
      set: (key, value) => set({ [key]: value } as Partial<SocialPrefs>),
    }),
    { name: "pl.social", version: 1 },
  ),
);
