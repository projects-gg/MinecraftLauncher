// PACK-EDIT: the player's own versions of the official pack's mods (Modlar → Önerilenler) and what
// the launcher fixes by itself before a launch. Short, "sen"; buttons, chips and the dialog title in
// Title Case (owner, 7 Nov), notes as sentences. No file names, ids or version jargon beyond the
// number the player picks.
export const trPackEdit = {
  /** Quiet link on a recommended mod's row (shown while `features.packEdit` is on). */
  change: "Sürümü Değiştirin",
  changeFor: "{{name}} sürümünü değiştirin",
  /** Note under a row: the player picked the version. */
  chosen: "{{version}} sürümünü kullanıyorsunuz.",
  /** Note under a row: the launcher moved it up for the player's mods. */
  needed: "{{names}} için {{version}} sürümüne geçildi.",
  /** Note under a row whose mod the player's own jar replaces. */
  standIn: "Mod klasörüne eklediğiniz kopya kullanılıyor.",
  /** Button beside the note: back to the pack's version. */
  back: "Paketin Sürümüne Dönün",
  backDone: "{{name}} paketin sürümüne döndü.",
  dialog: {
    title: "{{name}} Sürümleri",
    /** The one sentence: what happens to the choice later (not obvious). */
    description: "Paket daha yeni bir sürüme geçene kadar seçtiğiniz sürüm kullanılır.",
    inPack: "Paketteki",
    inUse: "Kullanılan",
    beta: "Beta",
    use: "Bu Sürümü Kullanın",
    useBack: "Paketin Sürümüne Dönün",
    cancel: "Vazgeçin",
    installing: "Kuruluyor",
    done: "{{name}} {{version}} kuruldu.",
    empty: "Bu Minecraft sürümü için başka sürüm yok.",
    failed: "Sürümler yüklenemedi. İnternet bağlantınızı kontrol edip tekrar deneyin.",
    retry: "Tekrar Deneyin",
    published: "{{when}} yayımlandı",
  },
  /** Launch toasts: what the launcher fixed before the game started. */
  fixed: {
    upgraded: "{{name}} güncellendi",
    upgradedMany: "{{count}} mod güncellendi",
    upgradedWhy: "{{names}} için gerekiyordu.",
    turnedOff: "{{name}} iki kez yüklüydü, fazla kopyası kapatıldı.",
    turnedOffMany: "{{count}} mod iki kez yüklüydü, fazla kopyaları kapatıldı.",
    undo: "Geri Alın",
    undone: "Kopya geri açıldı. Bir dahaki açılışta size sorulacak.",
    undoLater: "Kopya, oyunu bir dahaki açışınızda geri açılır ve size sorulur.",
    details: "Ayrıntılar",
  },
};
