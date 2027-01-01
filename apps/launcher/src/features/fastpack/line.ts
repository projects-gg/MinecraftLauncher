import type { FastPacksView, FastPacksWork } from "@/bindings";

/** What the switch does for the install Play opens; a view that could not be read claims nothing. */
export function fastPackLine(view: FastPacksView | undefined): FastPacksWork {
  return view?.shown ? view.work : "works";
}

/** The line under the title and the switch, for that install. */
export type FastPackRowState = {
  /** The line's i18n key: what it does, or in its place why it does nothing there. */
  help: "fastPack.help" | "fastPack.missing" | "fastPack.notFabric" | "fastPack.modOff";
  /** The Minecraft version "fastPack.missing" names. */
  version?: string;
  checked: boolean;
  disabled: boolean;
};

/**
 * Where it works, the line says what it does and the switch follows the player's preference.
 * Where it does nothing, the reason takes the line's place and names the thing (the Minecraft
 * version, Fabric, the overlay's switch), and the switch is held off and dimmed like the other held switches
 * (lead, 29 Oct, TASTE-SWEEP FASTPACK-L r1). The preference is kept, not changed, so it is back
 * on the installs where it works. A version the row does not know claims nothing.
 */
export function fastPackRow(
  on: boolean,
  work: FastPacksWork,
  mcVersion: string | undefined,
): FastPackRowState {
  let help: FastPackRowState["help"] = "fastPack.help";
  if (work === "notFabric") help = "fastPack.notFabric";
  else if (work === "modOff") help = "fastPack.modOff";
  else if (work === "noVersion" && mcVersion) help = "fastPack.missing";
  const held = help !== "fastPack.help";
  return { help, version: mcVersion, checked: on && !held, disabled: held };
}

/** The switch under it, "Sunucuların Kaynak Paketleri Hatırlansın" (PACK-MEMORY). */
export type PackMemoryRowState = {
  /**
   * Whether the row shows: only while the switch above is on and works for the install Play opens.
   * It comes and goes with that one, as a switch's own fields do, so it never stands as a switch
   * the player cannot use: turned off or held, the line above says all there is, once
   * (PACK-MEMORY's unanchored looks, rounds 3 and 4).
   */
  shown: boolean;
  checked: boolean;
};

/**
 * It works only through the switch above (the launch hands it to the overlay mod only while the
 * fast packs are in effect), so it shows only while they are; its own preference is kept for when
 * they are on again.
 */
export function packMemoryRow(fast: FastPackRowState, on: boolean): PackMemoryRowState {
  return { shown: fast.checked && !fast.disabled, checked: on };
}
