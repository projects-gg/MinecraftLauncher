// Settings → Genel "Hızlı Kaynak Paketi Yükleme" (FASTPACK). Short, titles in Title Case, "siz"
// (the owner, 30 Nov 2026; the setting's name in Title Case, the owner, 7 Nov 2026). The line
// under the switch says what it does; where it does nothing, the reason takes its place and names
// the thing, and the switch is held off and dimmed (lead, 29 Oct, TASTE-SWEEP FASTPACK-L r1:
// "kaynak paketi" as everywhere else in the launcher and the game).
export const trFastPack = {
  /** The switch: on by default, shown while Studio's `features.fastPacks` is on. */
  setting: "Hızlı Kaynak Paketi Yükleme",
  /** What it does, under the switch while it works for the install Play opens. */
  help: "Sunucuya girerken gelen kaynak paketini daha çabuk yükler.",
  /** In place of `help` while the launcher's pack has no fast-pack mod for the version Play opens. */
  missing: "Minecraft {{version}} için henüz yok.",
  /** In place of `help` while Play opens an install the launcher does not manage (the player's own). */
  notHere: "Yalnız Projects paketiyle kurulan oyunlarda çalışır.",
  /** The switch under it (PACK-MEMORY): on by default, in effect only with the one above. */
  remember: "Sunucuların Kaynak Paketleri Hatırlansın",
  /**
   * What it does, under it while it works: the conditions first, the result once, on one line (the
   * lines it swaps with are one line each; 449 px at 12.5 px).
   */
  rememberHelp: "Son 7 günde girdiğiniz sunucuya doğrudan bağlanınca paketi açılışta yüklenir.",
  /**
   * In place of `rememberHelp` while the player has turned the switch above off. Where the install
   * holds that one, its own reason (`missing`, `notHere`) takes the place instead.
   */
  rememberOff: "Hızlı Kaynak Paketi Yükleme açıkken çalışır.",
};
