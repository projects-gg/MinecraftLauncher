// Disk space: the check before playing and "Yer aç". Short, titles in Title Case.
export const trDisk = {
  /**
   * The launch error's action when the disk cannot hold the download (the message itself comes
   * from the launcher): opens Settings → Veri, where the cleanup shows how much room it makes.
   */
  makeSpace: "Yer Aç",
  /** A disk too full for the game (DISK-ROOM): the line under the launcher's message. */
  room: {
    /** Another disk of this computer has room; the button ("Veri Klasörünü Taşı") moves it there. */
    otherDisk: "{{drive}} diskinde {{free}} boş. Veri klasörünü oraya taşı.",
    /** The launcher cannot make enough room: what is still missing on this disk. */
    short: "Bu diskte {{short}} daha yer açman gerekiyor.",
    /** Opens Windows' storage settings, where the system frees space. */
    storageSettings: "Depolama Ayarları",
  },
};
