// A press anywhere on an account's card opens its page (AFK-PAGE); its own buttons, links and boxes
// keep their press, and so do its menus (React hands their presses up through the card) and words the
// player is selecting. The keyboard has the button of the card's name.
import type { MouseEvent } from "react";

export function cardPress(open: () => void) {
  return (event: MouseEvent<HTMLElement>) => {
    const target = event.target as HTMLElement;
    if (!event.currentTarget.contains(target)) return;
    if (target.closest("button, a, input, [role=checkbox]")) return;
    if (window.getSelection()?.toString()) return;
    open();
  };
}

/** The card's look while it opens something: a step lighter under the pointer. */
export const CARD_OPENS =
  "cursor-pointer after:pointer-events-none after:absolute after:inset-0 after:rounded-[inherit] after:transition-colors after:duration-150 hover:after:bg-white/[0.025]";
/** The button of a card's name. */
export const CARD_NAME =
  "block max-w-full cursor-pointer truncate rounded-sm text-left outline-none focus-visible:ring-2 focus-visible:ring-gold-300";
