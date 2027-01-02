// "Ekip Pelerini" (CREW-CAPE) without React: the picker's choices as radio values and back.
import type { CapeChoice } from "@/lib/api/capes-types";

/** Radio value of "no cape". */
export const NO_CAPE = "none";
/** Radio value of the crew's own design. */
export const OWN_CAPE = "own";

export function choiceValue(cape: CapeChoice | null): string {
  if (cape === null) return NO_CAPE;
  return cape.kind === "own" ? OWN_CAPE : `design-${cape.id}`;
}

export function choiceOf(value: string): CapeChoice | null {
  if (value === OWN_CAPE) return { kind: "own" };
  const id = Number(value.replace("design-", ""));
  return value.startsWith("design-") && Number.isInteger(id) ? { kind: "design", id } : null;
}

/** The largest file that is read (the app refuses more, commands/capes.rs). */
export const MAX_FILE_BYTES = 2 * 1024 * 1024;
