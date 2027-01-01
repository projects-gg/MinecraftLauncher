import { useSyncExternalStore } from "react";

/**
 * The season skins (SEASON-2220): which one the root wears. The colours are `seasons.css`'s, keyed
 * off `data-season`; the drawn trims (`components/season-trim.tsx`) read the skin here. No skin is
 * the brand's own look, with no attribute and no trim in the page.
 */
export type SeasonSkin =
  | "winter"
  | "valentine"
  /** The month of Ramazan; `ramadan` is its bayram. */
  | "ramadan-month"
  | "ramadan"
  | "april-fools"
  | "easter"
  | "sacrifice"
  | "holiday"
  | "halloween"
  | "event";

/** The skin asked for last, and the one the page has on (they part while a fade is starting). */
let wanted: SeasonSkin | null = null;
let worn: SeasonSkin | null = null;
const watchers = new Set<() => void>();

type StartTransition = (options: { update: () => void; types: string[] }) => ViewTransition;

/** The browser's typed view transitions, or null where there are none (the skin changes in place). */
function typedTransition(): StartTransition | null {
  if (typeof document === "undefined" || typeof document.startViewTransition !== "function") {
    return null;
  }
  if (!globalThis.CSS?.supports?.("selector(:active-view-transition-type(a))")) return null;
  return document.startViewTransition.bind(document) as unknown as StartTransition;
}

/** The attribute and everything drawn follow `wanted` (a later change may have come meanwhile). */
function dress() {
  worn = wanted;
  if (typeof document !== "undefined") {
    const root = document.documentElement;
    if (worn) root.dataset.season = worn;
    else delete root.dataset.season;
  }
  for (const run of [...watchers]) run();
}

/**
 * Dresses the page in `skin` (null: the brand's look). With `fade` the window cross-fades to it;
 * without, it is simply there (the first paint). The same skin again does nothing. `flush` runs
 * the update so React has drawn it when it returns (`flushSync`): the fade's new picture then has
 * the trims already.
 */
export function setSeasonSkin(
  skin: SeasonSkin | null,
  {
    fade = false,
    flush = (run) => run(),
  }: { fade?: boolean; flush?: (run: () => void) => void } = {},
): void {
  if (skin === wanted) return;
  wanted = skin;
  const start = fade && document.visibilityState === "visible" ? typedTransition() : null;
  if (!start) {
    dress();
    return;
  }
  const transition = start({ update: () => flush(dress), types: ["season"] });
  transition.ready.catch(() => {});
  transition.finished.catch(() => {});
}

export function seasonSkin(): SeasonSkin | null {
  return worn;
}

function subscribe(run: () => void): () => void {
  watchers.add(run);
  return () => watchers.delete(run);
}

/** The skin the page wears; renders again only when it changes. */
export function useSeasonSkin(): SeasonSkin | null {
  return useSyncExternalStore(subscribe, seasonSkin, () => null);
}
