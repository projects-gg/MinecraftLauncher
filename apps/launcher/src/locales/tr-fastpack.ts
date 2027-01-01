// Settings → Genel "Hızlı Kaynak Paketi Yükleme" (FASTPACK). Short, titles in Title Case, "siz"
// (the owner, 30 Nov 2026; the setting's name in Title Case, the owner, 7 Nov 2026). The line
// under the switch says what it does; where it does nothing, the reason takes its place and names
// the thing, and the switch is held off and dimmed (lead, 29 Oct, TASTE-SWEEP FASTPACK-L r1:
// "kaynak paketi" as everywhere else in the launcher and the game).
export const trFastPack = {
  /** The switch: on by default, shown while Studio's `features.fastPacks` is on. */
  setting: "Hızlı Kaynak Paketi Yükleme",
  /** What it does, under the switch while it works for the install Play opens. */
  help: "Sunucuya girerken çıkan kaynak paketi yükleme ekranını kısaltır.",
  /** In place of `help` while nothing of it is made for the Minecraft version Play opens. */
  missing: "Minecraft {{version}} için henüz yok.",
  /** In place of `help` while Play opens an install that is not Fabric. */
  notFabric: "Yalnız Fabric kurulumlarında çalışır.",
  /** In place of `help` while the overlay mod is out of the player's own installs (tr-overlay.ts). */
  modOff: '"Oyun İçi Katman" açıkken çalışır.',
  /** The switch under it (PACK-MEMORY): on by default, shown only while the one above is on and works. */
  remember: "Sunucuların Kaynak Paketleri Hatırlansın",
  /**
   * What it does, under it: which servers, then the result. With the command bar's direct join the
   * pack loads with the game's start, from the game's own menu as the server lets the player in
   * (PACK-2220); both are "earlier", so neither is explained. "Kaynak paketi" in full, as in the titles.
   */
  rememberHelp: "Son 7 günde girdiğiniz sunucuların kaynak paketi daha erken yüklenir.",
};
