// CRASH-ENDS: the crash dialog's next steps when the same crash comes back (lighter graphics, the
// game files) and, at the end, what is left to the player.
export const trCrashEnds = {
  viewOff: "Görüş Mesafesini Düşürün",
  shaderOff: "Shader'ı Kapatın",
  soundOff: "Varsayılan Ses Aygıtına Dönün",
  splashOff: "Forge Yükleme Ekranını Kapatın",
  viewDone: "Görüş mesafesi {{count}} oldu.",
  shaderDone: "Shader kapatıldı.",
  soundDone: "Oyun sesi varsayılan aygıttan gelecek.",
  splashDone: "Forge yükleme ekranı kapatıldı.",
  /** CRASH-2220: a crash the launcher answers by itself, in one line. */
  cover: {
    again: "Oyun açılamadı, yeniden açılıyor.",
    /** Its window had shown. */
    closed: "Oyun kapandı, yeniden açılıyor.",
    files: "Bozuk oyun dosyaları onarılıyor, oyun yeniden açılıyor.",
    repairing: "Oyun açılamadı, eksik modlar kuruluyor.",
    repairingFiles: "Modlar onarılıyor.",
    installed: "{{names}} kuruldu, oyun yeniden açılıyor.",
    /** Once that game has ended, with "Geri Alın". */
    added: "{{names}} kuruldu.",
    repaired: "Bozuk mod dosyaları yenilendi, oyun yeniden açılıyor.",
    splash: "Forge yükleme ekranı kapatıldı, oyun yeniden açılıyor.",
    undo: "Geri Alın",
    undone: "Değişiklik geri alındı.",
  },
  /** The driver's own page, and what to do there. */
  driverPage: "Sürücüyü İndirin",
  driverHow: "{{vendor}} sitesinden ekran kartı sürücüsünü indirip kurun, sonra tekrar oynayın.",
  files: "Dosyaları Onarın ve Oynayın",
  filesLead: "Bir oyun dosyası bozulmuş olabilir.",
  packsLead: "Kaynak paketlerinizden biri sorunlu olabilir.",
  heavyLead: "Oyun bilgisayarınıza ağır gelmiş olabilir.",
  shaderLead: "Shader ekran kartı sürücünüzle çalışmamış olabilir.",
  mipmapsLead: "Mipmap ayarı oyunu kapatmış olabilir.",
  frozenLead: "Oyun bu modda donup kalmış olabilir.",
  drawing: "Bu, oyun görüntüyü çizerken oldu.",
  noMoreMemory: "Bu bilgisayar oyuna daha fazla bellek veremiyor.",
  memoryTitle: "Bilgisayarınızın belleği doldu",
  memoryLead: {
    packs: "Kaynak paketleri kapalıyken oyun daha az bellek kullanır.",
    mipmaps: "Mipmap kapalıyken oyun daha az bellek kullanır.",
    shader: "Shader kapalıyken oyun daha az bellek kullanır.",
    viewDistance: "Görüş mesafesi kısayken oyun daha az bellek kullanır.",
  },
  modList: "Mod Listesine Gidin",
  openHelp: "Sorun Yardımcısı'nı Açın",
  left: {
    driver: "Ekran kartı sürücünüzü güncelleyip tekrar oynayın.",
    macUpdate:
      "Mac'te ekran kartı sürücüsü macOS ile güncellenir. macOS'u güncelleyip tekrar oynayın.",
    memory:
      "Bilgisayarınızın belleği bu oyuna yetmiyor. Oynarken tarayıcı gibi diğer programları kapalı tutun.",
    fewerMods: "Bu bilgisayar bu kadar modu kaldıramıyor. Bazı modları kapatıp tekrar oynayın.",
    ownMods: "Eklediğiniz modlardan biri sorunlu olabilir. Onları tek tek kapatıp deneyin.",
    programs:
      "Oyunun üstünde çalışan program arka planda açık kalmış olabilir. Onu kapatıp tekrar oynayın.",
    security:
      "Güvenlik yazılımınız oyunu engelliyor olabilir. Launcher'ı onun istisnalarına ekleyip tekrar oynayın.",
    sound:
      "Kulaklığınızı çıkarıp takın ya da bilgisayarınızda başka bir ses çıkışı seçin, sonra tekrar oynayın.",
    support: "Sorun Yardımcısı'ndaki özeti kopyalayıp destek kanalına gönderin.",
  },
};
