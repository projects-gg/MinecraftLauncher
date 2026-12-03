import { pick } from "./mock-lang";
import type { LaunchEvent } from "./types";

/**
 * Preview switches that stop a launch with an error, worded as the launcher sends them
 * (`src-tauri/src/error.rs`; the code on the first line of the details, as `tauri.ts` passes it):
 * `?disk=low` (not enough room, before anything is downloaded), `?disk=full` (the disk fills up
 * during the download) and `?launchError=version|process|file|game|worldOpen`. Also from localStorage
 * (`pl.mock.disk`, `pl.mock.launchError`). `?launchError=signIn` (an expired Microsoft session) and
 * `?launchError=noAccount` (no account to play with) stop it with their own fix on the toast.
 */
function flag(key: string): string {
  try {
    return (
      new URLSearchParams(window.location.search).get(key) ??
      localStorage.getItem(`pl.mock.${key}`) ??
      ""
    );
  } catch {
    return "";
  }
}

/** The launcher keeps a figure and its unit on one line (a no-break space). */
const nb = String.fromCharCode(0xa0);

/** Messages are worded when the stop is sent, in the interface's language at that moment. */
const stops: Record<string, { code: string; message: () => string; details: string }> = {
  low: {
    code: "DISK-DOLU",
    message: () =>
      pick(
        `Diskte yeterli yer${nb}yok. Oyun için 1,2${nb}GB gerekiyor, 300${nb}MB boş.`,
        `There isn't enough space on the disk. The game needs 1.2${nb}GB, but only 300${nb}MB is free.`,
      ),
    details:
      "not enough room: 1288490189 bytes needed for 961893990 bytes to download, 314572800 bytes free",
  },
  full: {
    code: "DISK-DOLU",
    message: () =>
      pick(
        "Diskte yer kalmadı. Biraz yer açıp tekrar deneyin.",
        "The disk is full. Free up some space and try again.",
      ),
    details:
      "I/O error at assets/objects/5f/5ff04807c356f1beed0b86ccf659b44b9983e3fa.part: There is not enough space on the disk. (os error 112)",
  },
  version: {
    code: "SURUM-YOK",
    message: () =>
      pick(
        "Bu Minecraft sürümü bulunamadı. Kurulumun sürümünü değiştirip tekrar deneyin.",
        "This Minecraft version wasn't found. Pick another version for the instance and try again.",
      ),
    details: "Minecraft version 1.21.9 was not found",
  },
  process: {
    code: "SUREC",
    message: () =>
      pick("Oyun başlatılamadı. Tekrar deneyin.", "The game couldn't start. Try again."),
    details: "process error: the Java process could not start",
  },
  file: {
    code: "BULUNAMADI",
    message: () =>
      pick(
        "Gereken bir dosya bulunamadı. Tekrar deneyin.",
        "A file it needs is missing. Try again.",
      ),
    details: "client jar of 1.21.1 not found",
  },
  signIn: {
    code: "MSA-invalid_grant",
    message: () =>
      pick(
        "Oturumunuzun süresi doldu. Microsoft hesabınızla yeniden giriş yapın.",
        "Your session expired. Sign in with your Microsoft account again.",
      ),
    details: "AADSTS70000: The provided grant has expired",
  },
  noAccount: {
    code: "HESAP-YOK",
    message: () =>
      pick(
        "Oynamak için önce bir hesap ekleyin (Ayarlar > Hesaplar).",
        "Add an account first to play (Settings > Accounts).",
      ),
    details: "no account selected",
  },
  /** A launch straight into a world the player's other game has open (PLAY-AGAIN). */
  worldOpen: {
    code: "DUNYA-ACIK",
    message: () => pick("Bu dünya diğer oyunda açık.", "This world is open in your other game."),
    details: "the world's session.lock is held by another game",
  },
  game: {
    code: "OYUN",
    message: () =>
      pick(
        "Oyun hazırlanırken bir sorun oluştu. Tekrar deneyin.",
        "Something went wrong while getting the game ready. Try again.",
      ),
    details: "invalid data: version 1.21.1 has no mainClass",
  },
};

const wait = (ms: number) => new Promise((resolve) => setTimeout(resolve, ms));

/**
 * Runs the chosen stop: some progress first (the room check comes after the metadata, a full
 * disk part-way through the files), then the error. False when no switch is set.
 */
export async function mockLaunchStop(
  onEvent: (e: LaunchEvent) => void,
  job: { cancelled: boolean },
): Promise<boolean> {
  const disk = flag("disk");
  const key = disk === "low" || disk === "full" ? disk : flag("launchError");
  const stop = stops[key];
  if (!stop) return false;
  // A world open in another game, a missing account and a session only a new sign-in fixes are
  // told before anything is downloaded (TELEM-FIX).
  const early = key === "worldOpen" || key === "signIn" || key === "noAccount";
  const steps = key === "full" ? 14 : early ? 0 : 3;
  for (let step = 1; step <= steps; step++) {
    if (job.cancelled) throw new Error("cancelled");
    await wait(110);
    const fraction = step / steps;
    onEvent({
      type: "progress",
      stage: key === "full" ? "assets" : "metadata",
      percent: key === "full" ? 6 + 30 * fraction : 2 * fraction,
      doneFiles: key === "full" ? Math.round(fraction * 1480) : 0,
      totalFiles: key === "full" ? 3204 : 0,
      bytesPerSec: key === "full" ? 11_200_000 : 0,
      etaSecs: key === "full" ? 41 : undefined,
    });
  }
  onEvent({ type: "error", message: stop.message(), details: `${stop.code}\n${stop.details}` });
  return true;
}
