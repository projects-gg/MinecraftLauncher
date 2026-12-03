// "Sunucu Hesapların" in the account center (SRV-ACC): the player's accounts on the Projects
// server's site, added as username accounts in one press. One calm row, no explanation beyond the
// names (the owner: "over explanation olmamalı"); Title Case on the title and the buttons (the
// owner, 7 Nov 2026), sentences stay sentence case. Player names never take a suffix, and the rest
// is counted in words: "Tilki_42 +2" read as a sum (design.md §7, two figures side by side).
export const trServerAccounts = {
  /** The row's title. */
  title: "Sunucu Hesaplarınız",
  /** The title over a single name. */
  titleOne: "Sunucu Hesabınız",
  /** After the names that fit: "x7Ender, Gece_Kusu ve 3 hesap daha". */
  more: "ve {{count}} hesap daha",
  /** Adds every name of the row (more than one). */
  addAll: "Hepsini Ekleyin",
  /** Adds the row's one name. */
  addOne: "Ekleyin",
  /** Keeps quiet until the list changes. */
  notNow: "Şimdi Değil",
  /** In place of the names once they were added, beside "Geri Al". */
  added: "{{count}} hesap eklendi",
  /** Takes the accounts just added out again. */
  undo: "Geri Alın",
  /** Screen readers, after the press. */
  addedAnnounce: "{{count}} hesap eklendi.",
  /** Screen readers, after "Geri Al". */
  undoneAnnounce: "Eklenen hesaplar kaldırıldı.",
  addFailed: "Hesaplar eklenemedi. Tekrar deneyin.",
  undoFailed: "Hesaplar kaldırılamadı. Tekrar deneyin.",
};
