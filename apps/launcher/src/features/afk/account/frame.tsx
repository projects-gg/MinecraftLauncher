// The page of one AFK account, whichever place it runs in (AFK-PAGE): the way back and the other
// accounts, the head with what the account does now and its one next step, and its tabs. Esc goes back
// as the mouse's back button does (WebView2 follows the history itself); edits left behind wait as a
// draft and one quiet toast says so.
import { ArrowLeft } from "@phosphor-icons/react";
import { focusPanel, type TabItem, TabPanel, Tabs, useMotionPrefs } from "@pl/ui";
import { getRouteApi, useRouter } from "@tanstack/react-router";
import { type ReactNode, useEffect, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import { AfkHead } from "../afk-head";
import { draftKey, remindKept } from "../settings/drafts";
import { useBackToList } from "./nav";
import { type AccountPlace, type AccountSearch, type AccountTab, isAccountPath } from "./search";
import { PAGE_HEAD } from "./shared-head";
import type { Sibling } from "./subject";
import { AccountSwitcher } from "./switcher";

const route = getRouteApi("/afk/$place/$accountId");

/** Anything open above the page takes Escape for itself. */
const OVERLAY =
  '[role="dialog"], [role="alertdialog"], [role="menu"], [role="listbox"], [data-radix-popper-content-wrapper]';

/** Esc: out of a field first, then back to the list. */
function useEscape(back: () => void) {
  useEffect(() => {
    const onKey = (event: KeyboardEvent) => {
      if (event.key !== "Escape" || event.defaultPrevented || event.repeat) return;
      if (document.querySelector(OVERLAY)) return;
      const active = document.activeElement;
      if (
        active instanceof HTMLInputElement ||
        active instanceof HTMLTextAreaElement ||
        (active instanceof HTMLElement && active.isContentEditable)
      ) {
        active.blur();
        return;
      }
      back();
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [back]);
}

/** The address's own changes: they replace the entry, so "back" still means the list. */
export function useAccountSearch() {
  const search = route.useSearch();
  const navigate = route.useNavigate();
  const change = (next: AccountSearch) =>
    void navigate({
      search: (old) => ({ ...old, tab: undefined, view: undefined, fix: undefined, ...next }),
      replace: true,
      state: true,
    });
  return { search, change };
}

export function AccountFrame({
  place,
  id,
  name,
  server,
  siblings,
  aside,
  status,
  actions,
  tab,
  tabs,
  onTab,
  children,
}: {
  place: AccountPlace;
  id: string;
  name: string;
  server: string;
  siblings: Array<Sibling & { current: boolean }>;
  /** Beside the name (which of an account's two places this is). */
  aside?: ReactNode;
  /** What it does now, under the name. */
  status: ReactNode;
  actions: ReactNode;
  tab: AccountTab;
  tabs: Array<TabItem<AccountTab>>;
  onTab: (tab: AccountTab) => void;
  /** Its tabs; `focus`: the open one was opened to be used at once (its field takes the focus). */
  children: (focus: boolean) => ReactNode;
}) {
  const { t } = useTranslation();
  const { layout } = useMotionPrefs();
  const router = useRouter();
  const back = useBackToList();
  useEscape(back);
  // Arriving on a tab, or pressing it, means to use it; walking the tabs with the arrows does not.
  const [focus, setFocus] = useState(true);
  const pressed = useRef(false);

  // What was pressed to come here is gone: the keyboard goes on from the page's title, unless a tab
  // opened to be used took it (no ring after a mouse press: `focusPanel`).
  const title = useRef<HTMLHeadingElement>(null);
  useEffect(() => {
    if (title.current && document.activeElement === document.body) focusPanel(title.current);
  }, []);

  // Leaving the account with edits in it: they wait, and it says so once.
  const words = useRef({ t, name });
  words.current = { t, name };
  useEffect(
    () => () => {
      if (isAccountPath(router.state.location.pathname, place, id)) return;
      const key = draftKey(place === "here" ? "desktop" : "cloud", id);
      remindKept(words.current.t, key, words.current.name);
    },
    [router, place, id],
  );

  return (
    <div
      className="flex min-h-0 flex-1 flex-col px-page pt-2"
      onPointerDownCapture={() => {
        pressed.current = true;
      }}
      onKeyDownCapture={() => {
        pressed.current = false;
      }}
    >
      <div className="mb-2 flex min-h-[30px] items-center justify-between gap-4">
        <button
          type="button"
          onClick={back}
          className="-ml-1.5 flex cursor-pointer items-center gap-1.5 rounded-md px-1.5 py-1 text-[12.5px] text-ash-300 outline-none transition-colors hover:text-bone-50 focus-visible:ring-2 focus-visible:ring-gold-300"
        >
          <ArrowLeft size={14} aria-hidden /> {t("afk.title")}
        </button>
        <AccountSwitcher siblings={siblings} tab={tab} />
      </div>
      <header className="flex items-center gap-4">
        {/* Its card's head, carried here and back; in reduced motion the page only fades. */}
        <span className="flex shrink-0" style={layout ? PAGE_HEAD : undefined}>
          <AfkHead nickname={name} size={52} />
        </span>
        <div className="min-w-0 flex-1">
          <div className="flex items-center gap-3">
            <h1
              ref={title}
              tabIndex={-1}
              className="page-title truncate rounded-sm outline-none focus-visible:ring-2 focus-visible:ring-gold-300"
            >
              {name}
            </h1>
            {aside}
          </div>
          <div className="mt-0.5 flex min-h-5 flex-wrap items-center gap-x-4 gap-y-1">
            <p
              className="max-w-[28ch] truncate text-[12.5px] text-ash-300"
              title={server}
              data-selectable
            >
              {server}
            </p>
            {status}
          </div>
        </div>
        <div className="flex shrink-0 items-center gap-2">{actions}</div>
      </header>
      <Tabs
        value={tab}
        onValueChange={(next) => {
          setFocus(pressed.current);
          onTab(next);
        }}
        label={name}
        items={tabs}
        className="mt-3"
      >
        {children(focus)}
      </Tabs>
    </div>
  );
}

/** A tab that fills the page's height with a surface of its own (the live view, AFK+). */
export function SurfacePanel({
  value,
  solid = false,
  children,
}: {
  value: AccountTab;
  /** Item pixels stay crisp only on a solid surface (docs/design.md §6 "Cloud inventory"). */
  solid?: boolean;
  children: ReactNode;
}) {
  return (
    <TabPanel value={value} className="flex flex-col overflow-hidden pt-3 pb-4">
      <div
        className={
          solid
            ? "flex min-h-0 flex-1 flex-col overflow-hidden rounded-[var(--radius-panel)] bg-obsidian-900 ring-1 ring-white/7 ring-inset"
            : "glass flex min-h-0 flex-1 flex-col overflow-hidden rounded-[var(--radius-panel)]"
        }
      >
        {children}
      </div>
    </TabPanel>
  );
}
