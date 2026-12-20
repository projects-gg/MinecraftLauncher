// How long a launch error's toast stays, and the last launch's error leaving when a new one starts
// (NET-HEAL, REL-2214).
import { toast } from "@pl/ui";
import { isWindowAway, onWindowAwayChange } from "@/lib/window-away";

/**
 * How long a launch error's toast stays with the window in sight: a minute (REL-2214: a 10 s
 * toast after a 70 s wait went unseen). The time counts here, only while the window is in sight
 * (`window-away.ts`): WebView2 reports the page as visible while the window is hidden or
 * minimized, so Sonner's own pause never comes, and a page that slept would fire an overdue timer
 * as it woke. Its button, a swipe or a new launch take it away sooner.
 */
export const LAUNCH_ERROR_TOAST_MS = 60_000;

/** The ids of the launch errors' toasts (the command bar's). */
export const LAUNCH_ERROR_TOASTS = [
  "launch-sign-in",
  "launch-no-account",
  "launch-disk",
  "launch-dropped",
  "launch-retry",
  "launch-path-letters",
  "launch-version",
  "launch-help",
  "launch-error",
] as const;

export type LaunchErrorToast = (typeof LAUNCH_ERROR_TOASTS)[number];

/** The countdown's step; a longer gap (a page that slept, a clock that jumped) counts as at most
 * `MAX_STEP_MS`. */
const STEP_MS = 1_000;
const MAX_STEP_MS = 1_500;

/** Each shown launch error toast's time in sight so far. */
const counted = new Map<string, number>();
let timer: ReturnType<typeof setTimeout> | undefined;
let last = 0;
let followed = false;
/** Bumped by each new launch: a toast shown after an await checks it was not overtaken. */
let generation = 0;

function stop() {
  clearTimeout(timer);
  timer = undefined;
}

/** Counts while a toast is up and the window is in sight; nothing wakes the page otherwise. */
function start() {
  if (timer !== undefined || counted.size === 0 || isWindowAway()) return;
  last = Date.now();
  timer = setTimeout(step, STEP_MS);
}

function step() {
  timer = undefined;
  const now = Date.now();
  const passed = Math.min(Math.max(now - last, 0), MAX_STEP_MS);
  last = now;
  for (const [id, ms] of counted) {
    if (ms + passed >= LAUNCH_ERROR_TOAST_MS) {
      counted.delete(id);
      toast.dismiss(id);
    } else {
      counted.set(id, ms + passed);
    }
  }
  start();
}

function follow() {
  if (followed) return;
  followed = true;
  onWindowAwayChange((away) => {
    if (away) stop();
    else start();
  });
}

/**
 * The options of a launch error's toast `id`: it stays until its button, a swipe, a new launch,
 * or `LAUNCH_ERROR_TOAST_MS` of the window in sight.
 */
export function launchToastOptions(id: LaunchErrorToast) {
  follow();
  counted.set(id, 0);
  start();
  return {
    id,
    duration: Number.POSITIVE_INFINITY,
    onDismiss: () => {
      counted.delete(id);
    },
  };
}

/**
 * For a launch error's toast shown after an await (the disk's advice, the data folder's move
 * suggestion): whether it still belongs to the newest launch, so an older launch's toast never
 * comes up over a newer one.
 */
export function launchErrorTurn(): () => boolean {
  const mine = generation;
  return () => mine === generation;
}

/** A new launch started: the last one's error has been told, its toast goes (or never comes). */
export function dismissLaunchErrors() {
  generation++;
  for (const id of LAUNCH_ERROR_TOASTS) {
    counted.delete(id);
    toast.dismiss(id);
  }
  stop();
}
