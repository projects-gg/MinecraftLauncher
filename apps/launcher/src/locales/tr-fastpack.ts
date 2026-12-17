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
  /** In place of `help` while the launcher's pack has no fast-pack mod for the version Play opens. */
  missing: "Minecraft {{version}} için henüz yok.",
  /** In place of `help` while Play opens an install the launcher does not manage (the player's own). */
  notHere: "Yalnız Projects paketiyle kurulan oyunlarda çalışır.",
  /** The switch under it (PACK-MEMORY): on by default, shown only while the one above is on and works. */
  remember: "Sunucuların Kaynak Paketleri Hatırlansın",
  /**
   * What it does, under it: the conditions first, the result last. The command bar's switch is named
   * word for word and in quotes, so the sentence still reads and the name matches the bar (one name
   * per action, design.md §7), and the server is the one the bar shows under it ("seçili").
   * "Kaynak paketi" in full, as in the titles.
   */
  rememberHelp:
    "“Doğrudan Sunucuya Bağlansın” açıksa ve seçili sunucuya son 7 günde girdiyseniz, kaynak paketi oyun açılırken yüklenir.",
};
