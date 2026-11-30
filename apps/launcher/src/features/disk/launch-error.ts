import { needsSignIn } from "@/features/accounts/sign-in";

/** The launcher's code for a disk that cannot hold the download (`CmdError::DISK_FULL`). */
export const DISK_FULL = "DISK-DOLU";

/**
 * The launcher's code for a launch straight into a world the player's other game has open
 * (PLAY-AGAIN, `launch::WORLD_OPEN`): nothing started, nothing to copy.
 */
export const WORLD_OPEN = "DUNYA-ACIK";

/**
 * The launcher's code for a launch whose connection dropped on the way while the internet was
 * there (`CmdError::CONNECTION_DROPPED`, NET-HEAL): what came is kept, the toast offers to go on.
 */
export const CONNECTION_DROPPED = "AG-KOPTU";

/** The launcher's code for a launch with no account to play with (`launch.rs`). */
export const NO_ACCOUNT = "HESAP-YOK";

/**
 * The launcher's code for a data folder whose path Java cannot read on this computer
 * (`CmdError::PATH_LETTERS`, CRASH-DIAG): the toast offers to move it.
 */
export const PATH_LETTERS = "YOL-HARF";

/**
 * The launcher's codes for a launch whose Minecraft version Mojang's list does not have
 * (`CmdError::version_missing`) or whose mod loader has nothing for that version
 * (`version_repair::LOADER_UNAVAILABLE`): the toast opens the instance's version list (VER-MISS; the
 * troubleshooter checks neither).
 */
export const VERSION_MISSING = "SURUM-YOK";
export const LOADER_UNAVAILABLE = "YUKLEYICI-YOK";

/**
 * The code of a launch error. The app's API keeps it on the first line of the details
 * (`lib/api/tauri.ts`), so "Ayrıntıları kopyala" copies it along; anything else reads as no code.
 * Microsoft's own error names follow the first part as they are ("MSA-invalid_grant").
 */
export function launchErrorCode(details: string): string {
  const first = (details.split("\n", 1)[0] ?? "").trim();
  return /^[A-Z][A-Z0-9]*(?:-[A-Za-z0-9_]+)*$/.test(first) ? first : "";
}

/**
 * What a launch error's toast offers: room on a full disk ("Yer aç"), a new sign-in for a session
 * only that fixes ("Yeniden giriş yap"), an account when there is none ("Hesap ekle"), a data
 * folder Java cannot read moved ("Veri Klasörünü Taşı"), another version for one that is not to be
 * had ("Sürümü Değiştir"), the same launch again after a connection that dropped ("Devam Et"),
 * else the details.
 */
export function launchErrorAction(
  code: string,
): "makeSpace" | "signIn" | "addAccount" | "moveData" | "pickVersion" | "continue" | "copyDetails" {
  if (code === DISK_FULL) return "makeSpace";
  if (code === CONNECTION_DROPPED) return "continue";
  if (code === PATH_LETTERS) return "moveData";
  if (code === VERSION_MISSING || code === LOADER_UNAVAILABLE) return "pickVersion";
  if (needsSignIn(code)) return "signIn";
  if (code === NO_ACCOUNT) return "addAccount";
  return "copyDetails";
}

/**
 * How long a second dropped connection counts as the same trouble (NET-HEAL, review P2-5): the same
 * server failing every time, a filter on the way, a line that keeps breaking.
 */
export const DROP_AGAIN_MS = 10 * 60_000;

/**
 * A connection that dropped again soon after the last time (`lastDrop`, ms): "Devam Et" would fail
 * the same way, so the toast offers the troubleshooter ("Sorunu bul") instead.
 */
export function droppedAgain(now: number, lastDrop: number | null): boolean {
  return lastDrop !== null && now >= lastDrop && now - lastDrop < DROP_AGAIN_MS;
}
