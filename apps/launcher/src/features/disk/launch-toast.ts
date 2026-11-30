// How long a launch error's toast stays, and the last launch's error leaving when a new one starts
// (NET-HEAL, REL-2214).
import { toast } from "@pl/ui";

/**
 * How long a launch error's toast stays while the window is in sight: a minute (REL-2214: a 10 s
 * toast after a 70 s wait went unseen). Sonner pauses it while the window is hidden and while the
 * pointer rests on it; its button, or a new launch, takes it away sooner.
 */
export const LAUNCH_ERROR_TOAST_MS = 60_000;

/** The ids of the launch errors' toasts (the command bar's). */
export const LAUNCH_ERROR_TOASTS = [
  "launch-sign-in",
  "launch-no-account",
  "launch-disk",
  "launch-dropped",
  "launch-path-letters",
  "launch-version",
  "launch-help",
  "launch-error",
] as const;

/** A new launch started: the last one's error has been told, its toast goes. */
export function dismissLaunchErrors() {
  for (const id of LAUNCH_ERROR_TOASTS) toast.dismiss(id);
}
