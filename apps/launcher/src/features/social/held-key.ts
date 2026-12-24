// SOC-QOL: a held key acts once in the panel.
import type { KeyboardEvent } from "react";

/**
 * Opening a card, a menu or a page by key moves the focus to its first button, and the key's own
 * repeats would press that one too: Enter held in the search opened the friend's card and then
 * started the game. The panel cancels the repeats of Enter and Space for everything in it, its
 * cards and menus too (React hands their events up through their portals), except where the key
 * types. The message field answers for itself (chat/composer.tsx).
 */
export function pressOnce(event: KeyboardEvent<HTMLElement>) {
  if (!event.repeat || (event.key !== "Enter" && event.key !== " ")) return;
  const field = event.target;
  const types =
    field instanceof HTMLTextAreaElement ||
    (event.key === " " && field instanceof HTMLInputElement);
  if (!types) event.preventDefault();
}
