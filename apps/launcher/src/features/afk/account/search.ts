// An AFK account's address (AFK-PAGE): `/afk/here/<id>` for an account of this computer,
// `/afk/cloud/<id>` for a 7/24 Bulut one (their ids may collide), with the tab and the live view in
// the search. Light on purpose: the router reads it at the start.
import type { PanelTab } from "../cloud/use-cloud";

/** Where the account runs: this computer, or 7/24 Bulut. */
export type AccountPlace = "here" | "cloud";
export type AccountTab = "settings" | "live" | "plus";

export interface AccountSearch {
  /** The open tab (none: "Ayarlar"). */
  tab?: AccountTab;
  /** What "Canlı" shows (none: the console). */
  view?: PanelTab;
  /** "Şifreyi Düzeltin": the settings open on the login question. Taken once. */
  fix?: "login";
}

export interface AccountTarget extends AccountSearch {
  place: AccountPlace;
  id: string;
}

const TABS: readonly AccountTab[] = ["settings", "live", "plus"];
const VIEWS: readonly PanelTab[] = ["console", "inventory", "movement", "fishing", "mining"];

/** The page's search as the address has it: anything unknown is dropped. */
export function accountSearch(search: Record<string, unknown>): AccountSearch {
  return {
    tab: TABS.find((tab) => tab === search.tab),
    view: VIEWS.find((view) => view === search.view),
    fix: search.fix === "login" ? "login" : undefined,
  };
}

/** The address's place, or null for one that never existed. */
export function accountPlace(place: string): AccountPlace | null {
  return place === "here" || place === "cloud" ? place : null;
}

/** An account's address parts, for a link or a navigation. */
export function accountTo({ place, id, tab, view, fix }: AccountTarget) {
  return {
    to: "/afk/$place/$accountId",
    params: { place, accountId: id },
    search: { tab, view, fix },
  } as const;
}

/** Whether a path is this account's page. */
export function isAccountPath(pathname: string, place: AccountPlace, id: string): boolean {
  return pathname === `/afk/${place}/${encodeURIComponent(id)}`;
}
