// The way to an AFK account's page and back (AFK-PAGE). Opening one from the list pushes an entry that
// remembers it; tabs, views and another account replace that entry, so one "back" (the mouse's, Esc,
// the link) always returns to the list as it was.
import { useRouter } from "@tanstack/react-router";
import { useCallback } from "react";
import { usePlusUi } from "../cloud/plus/use-plus";
import { type AccountTarget, accountTo, isAccountPath } from "./search";
import { carryHead, rememberCard } from "./shared-head";

declare module "@tanstack/react-router" {
  interface HistoryState {
    /** The entry before this one is the AFK list. */
    afkList?: boolean;
  }
}

/**
 * Opens an account's page. A conversation or a field that waited in the AFK+ tab belongs to the
 * account it was opened on: another one starts without it.
 */
export function openAccount(router: ReturnType<typeof useRouter>, target: AccountTarget) {
  const { pathname } = router.state.location;
  if (!isAccountPath(pathname, target.place, target.id)) usePlusUi.getState().forget();
  const inside = pathname.startsWith("/afk/");
  if (pathname === "/afk") carryHead(target.place, target.id);
  rememberCard(target.place, target.id);
  void router.navigate({
    ...accountTo(target),
    replace: inside,
    state: inside ? true : { afkList: pathname === "/afk" },
  });
}

export function useOpenAccount(): (target: AccountTarget) => void {
  const router = useRouter();
  return useCallback((target) => openAccount(router, target), [router]);
}

/** Back to the list: its own entry when this page was opened from it, so its scroll stays. */
export function useBackToList(): () => void {
  const router = useRouter();
  return useCallback(() => {
    if (router.history.location.state.afkList) router.history.back();
    else void router.navigate({ to: "/afk", replace: true });
  }, [router]);
}
