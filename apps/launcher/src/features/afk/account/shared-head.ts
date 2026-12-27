// The head that carries an account from its card to its page and back (AFK-PAGE): one of the view
// transition's own pictures (styles.css, "afk-head"), so the page opens out of the card pressed. The
// name sits on one card only while a change to or from its page runs: elsewhere a head scrolled out
// of the list would be drawn over the page. None in reduced motion and Performance mode.
import { focusPanel } from "@pl/ui";
import { type CSSProperties, useEffect } from "react";
import type { AccountPlace } from "./search";

const NAME = "afk-head";
/** Longer than the change back to the list takes. */
const SETTLED_MS = 700;

let opened: string | null = null;
/** The page that was open last, until the list is back (`useCardFocus`). */
let left: string | null = null;

/** An account's head by the page it opens. */
export const headKey = (place: AccountPlace, id: string) => `${place}:${id}`;

const still = () => document.documentElement.dataset.motion === "reduce";

function paint() {
  for (const head of document.querySelectorAll<HTMLElement>("[data-afk-head]")) {
    const own = opened !== null && head.dataset.afkHead?.split(" ").includes(opened);
    head.style.viewTransitionName = own ? NAME : "";
  }
}

/** An account's page opens: back on the list, the keyboard goes on from its card. */
export function rememberCard(place: AccountPlace, id: string) {
  left = headKey(place, id);
}

/** On the list, once its cards are there: the card come back from takes the focus the page had. */
export function useCardFocus(ready: boolean) {
  useEffect(() => {
    if (!ready || left === null) return;
    const key = left;
    left = null;
    if (document.activeElement !== document.body) return;
    const head = [...document.querySelectorAll<HTMLElement>("[data-afk-head]")].find((one) =>
      one.dataset.afkHead?.split(" ").includes(key),
    );
    // The name beside it opens the page (while choosing, the card's box stands first).
    const card = head?.parentElement?.querySelector<HTMLElement>("button");
    if (card) focusPanel(card);
  }, [ready]);
}

/** Before the page of an account opens: its card's head goes along. */
export function carryHead(place: AccountPlace, id: string) {
  opened = still() ? null : headKey(place, id);
  paint();
}

/** On a card's head: the pages it opens (an account in both places has two). */
export function cardHead(...keys: string[]): { "data-afk-head": string; style: CSSProperties } {
  const own = opened !== null && keys.includes(opened);
  return {
    "data-afk-head": keys.join(" "),
    style: { viewTransitionName: own ? NAME : undefined },
  };
}

/** On the page's head. */
export const PAGE_HEAD: CSSProperties = { viewTransitionName: NAME };

/** On the list: the head that came back lets go of its name once it is there. */
export function useHeadSettles() {
  useEffect(() => {
    const timer = window.setTimeout(() => {
      opened = null;
      paint();
    }, SETTLED_MS);
    return () => window.clearTimeout(timer);
  }, []);
}
