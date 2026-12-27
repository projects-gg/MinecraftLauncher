// Brings a question into view where it will lie, not where its glide has it right now: rows move by
// transform while the one above them closes, and the browser's own `scrollIntoView` would aim at
// that passing place and leave the opened question's title off the screen.
import { DOCK_HEIGHT } from "../plus/change-dock";

/** Room over a question's title, so it does not touch the tabs. */
const ABOVE = 12;

/** What a scroller shows and where the element lies in it, by layout alone. */
export interface RevealBox {
  scrollTop: number;
  /** The scroller's height without the save bar's room. */
  room: number;
  top: number;
  height: number;
}

/** Where to scroll to, or null when all of it is on the screen already. */
export function revealTop({ scrollTop, room, top, height }: RevealBox): number | null {
  const start = Math.max(0, top - ABOVE);
  // Cut off above, or longer than the screen: its title comes first.
  if (start < scrollTop || height + ABOVE > room) return start === scrollTop ? null : start;
  const end = top + height - room;
  return end > scrollTop ? end : null;
}

function scrollerOf(element: HTMLElement): HTMLElement | null {
  for (let node = element.parentElement; node; node = node.parentElement) {
    const { overflowY } = getComputedStyle(node);
    if ((overflowY === "auto" || overflowY === "scroll") && node.scrollHeight > node.clientHeight)
      return node;
  }
  return null;
}

function pageTop(element: HTMLElement): number {
  let top = 0;
  for (let node: HTMLElement | null = element; node; node = node.offsetParent as HTMLElement | null)
    top += node.offsetTop;
  return top;
}

/**
 * Scrolls `element`'s own scroller so its start shows, and its end too when both fit; `around`: the
 * room above and below that belongs to it (a field's name and its error).
 */
export function reveal(element: HTMLElement | null | undefined, smooth: boolean, around = 0) {
  const scroller = element && scrollerOf(element);
  if (!scroller) return;
  const top = revealTop({
    scrollTop: scroller.scrollTop,
    room: scroller.clientHeight - DOCK_HEIGHT - 16,
    top: pageTop(element) - pageTop(scroller) - around,
    height: element.offsetHeight + 2 * around,
  });
  if (top !== null) scroller.scrollTo({ top, behavior: smooth ? "smooth" : "auto" });
}

/** The question called `id`, for the links that lead to it. */
export function revealQuestion(id: string) {
  reveal(document.getElementById(`question-${id}`), false);
}

/**
 * The first field to fix in the question called `id`, with the caret in it, once the question and the
 * row that holds it have opened; the question itself when it marks no field.
 */
export function revealProblem(id: string, tries = 12) {
  const field = document
    .getElementById(`question-${id}`)
    ?.querySelector<HTMLElement>('[aria-invalid="true"]');
  if (field) {
    field.focus({ preventScroll: true });
    reveal(field, false, 28);
  } else if (tries > 0) {
    requestAnimationFrame(() => revealProblem(id, tries - 1));
  } else {
    revealQuestion(id);
  }
}
