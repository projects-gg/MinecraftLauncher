// The toast of a disk too full for the game or a download (DISK-ROOM). It asks the launcher what
// actually helps and offers that: the cleanup when it frees what is missing ("Yer Aç"), moving the
// data folder to another disk of this computer that has room ("Veri Klasörünü Taşı": Settings →
// Veri ve Depolama opens its move with that place picked), else how much is still missing, with the
// cleanup when it frees a fair part of it or Windows' storage settings. A fresh install has nothing
// to clean: its "Yer Aç" could not help, and a new player with a full disk never reached the game.
import { toast } from "@pl/ui";
import { useDataMove } from "@/features/settings/data-move";
import { api, type RoomAdvice } from "@/lib/api";
import { formatBytes } from "@/lib/format";
import i18n from "@/lib/i18n";
import { usePrefs } from "@/stores/prefs";
import { openMakeSpace } from "./make-space";

/** The launcher weighs the cleanup and the other disks first; past this the toast shows as before. */
export const ADVICE_WAIT_MS = 2_500;

/** A figure and its unit stay on one line of the toast, as in the launcher's own sizes. */
function size(bytes: number): string {
  return formatBytes(bytes).replace(" ", String.fromCharCode(0xa0));
}

/** What a full disk's toast shows: its button, a second line when there is more to say. */
export interface RoomToast {
  action: "makeSpace" | "moveData" | "storageSettings";
  line?: { key: string; values: Record<string, string> };
  /** The place "Veri Klasörünü Taşı" opens with. */
  target?: string;
}

/** How long a cleanup that could not free enough counts as tried. */
const CLEANED_MS = 30 * 60_000;
/** When the player last went to such a cleanup. */
let partCleanupAt: number | null = null;

/**
 * `again` (CRASH-2220: one computer met the full disk five times): the player went to the cleanup
 * that only frees a part a moment ago and the disk is still full, so Windows' storage settings come.
 */
export function roomToast(advice: RoomAdvice | null, again = false): RoomToast {
  if (!advice || advice.kind === "cleanup") return { action: "makeSpace" };
  if (advice.kind === "move") {
    return {
      action: "moveData",
      target: advice.target,
      line: {
        key: "disk.room.otherDisk",
        values: { drive: advice.drive, free: size(advice.freeBytes) },
      },
    };
  }
  const line = advice.shortBytes
    ? { key: "disk.room.short", values: { short: size(advice.shortBytes) } }
    : undefined;
  // The cleanup still frees a fair part: the launcher's own way first.
  if ((advice.cleanup && !again) || !advice.storageSettings) return { action: "makeSpace", line };
  return { action: "storageSettings", line };
}

/** How long a full disk's toast stays and what happens when it goes (a launch error's, `launch-toast.ts`). */
export interface RoomToastTiming {
  duration: number;
  onDismiss?: () => void;
}

/** Asks the launcher what helps, with a time limit (the toast never waits long for its button). */
async function adviceFor(details: string): Promise<RoomAdvice | null> {
  const timeout = new Promise<null>((resolve) => setTimeout(() => resolve(null), ADVICE_WAIT_MS));
  const asked = api.data.roomAdvice(details, usePrefs.getState().cleanupSetDays).catch(() => null);
  return Promise.race([asked, timeout]);
}

/**
 * Shows the toast of a launch or an install that a disk could not hold (`DISK-DOLU`): the
 * launcher's `message` (how much is needed and free), what helps below it and its button.
 */
export async function showRoomToast(
  message: string,
  details: string,
  id: string,
  /**
   * How long it stays, asked once the advice came (a launch's error: `launchToastOptions`); `null`
   * when it should not come up at all any more (a newer launch started meanwhile).
   */
  timing?: () => RoomToastTiming | null,
) {
  const advice = await adviceFor(details);
  const now = Date.now();
  const again = partCleanupAt !== null && now >= partCleanupAt && now - partCleanupAt < CLEANED_MS;
  const shown = roomToast(advice, again);
  const time = timing?.();
  if (time === null) return;
  const partOnly = advice !== null && advice.kind !== "cleanup" && shown.action === "makeSpace";
  const t = i18n.t.bind(i18n);
  const action =
    shown.action === "moveData" && shown.target
      ? {
          label: t("dataSettings.moveDialog.title"),
          onClick: () => {
            if (shown.target) useDataMove.getState().request(shown.target);
            openMakeSpace();
          },
        }
      : shown.action === "storageSettings"
        ? {
            label: t("disk.room.storageSettings"),
            onClick: () => {
              api.data
                .openStorageSettings()
                .catch((error: unknown) =>
                  toast.error(error instanceof Error ? error.message : String(error)),
                );
            },
          }
        : {
            label: t("disk.makeSpace"),
            onClick: () => {
              if (partOnly) partCleanupAt = Date.now();
              openMakeSpace();
            },
          };
  toast.error(message, {
    id,
    duration: time?.duration ?? (shown.line ? 15_000 : 10_000),
    onDismiss: time?.onDismiss,
    description: shown.line ? t(shown.line.key, shown.line.values) : undefined,
    action,
  });
}
