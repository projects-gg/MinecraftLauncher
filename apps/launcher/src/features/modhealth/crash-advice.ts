import type { TFunction } from "i18next";
import type { CrashAdvice } from "@/bindings";
import type { CrashKind } from "@/lib/api/modhealth-types";

/**
 * CRASH-NATIVE: the words a crash itself points at (`crashNative.<key>`), in place of its kind's: a
 * driver, a program over the game, a security program, the sound, a computer short of memory. A
 * freeze that keeps coming back gets the stronger steps. `null`: the kind's own words.
 */
export function adviceKey(
  kind: CrashKind | undefined,
  advice: CrashAdvice | null | undefined,
  repeated: number | undefined,
): string | null {
  const again = (repeated ?? 1) >= 2;
  if (advice === "freezeMemory") return again ? "freezeMemoryAgain" : advice;
  if (advice) return advice;
  return kind === "notResponding" && again ? "freezeAgain" : null;
}

/** The advice's title, else `fallback` (the kind's). */
export function adviceTitle(t: TFunction, key: string | null, fallback: string): string {
  return key ? t(`crashNative.${key}.title`, { defaultValue: fallback }) : fallback;
}

/** The advice's hint, else `fallback` (the kind's). */
export function adviceHint(t: TFunction, key: string | null, fallback: string): string {
  return key ? t(`crashNative.${key}.hint`, { defaultValue: fallback }) : fallback;
}
