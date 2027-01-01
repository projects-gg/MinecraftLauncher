// CRASH-JAVA: the crash dialog for textures that did not fit, a mod that hid the loading screen,
// memory the computer cannot give, and the changes it makes in the game's options.
export const trCrashJava = {
  titles: {
    texturesTooLarge: "Dokular ekran kartına sığmadı",
  },
  hints: {
    texturesTooLarge:
      "Kaynak paketlerinin ya da modların dokuları, ekran kartınızın yükleyebileceğinden büyük.",
    outOfMemoryFull:
      "Bu bilgisayar oyuna daha fazla bellek veremiyor. Daha az kaynak paketi ve modla oyun daha az bellek ister.",
  },
  reasons: {
    skipsLoading: "Yükleme ekranını atlıyor, oyun hazır olmadan açılıyor",
    frozenIn: "Oyun donduğunda çalışıyordu",
  },
  packsOff_one: "Kaynak Paketini Kapatın",
  packsOff_other: "Kaynak Paketlerini Kapatın",
  mipmapsOff: "Mipmap'i Kapatın",
  packsDone_one: "Kaynak paketiniz kapatıldı.",
  packsDone_other: "{{count}} kaynak paketi kapatıldı.",
  mipmapsDone: "Mipmap kapatıldı.",
  undo: "Geri Alın",
  undone: "Ayarlarınız geri alındı.",
};
