// Every row of Settings, for Ctrl+K: a player types a setting's name (today's, the one it had before,
// or their own words for it) and lands on the row (`useSettingLanding`). Titles are the rows' own, so
// a renamed setting is found by its new name at once; its old name joins the words here.
// "Grafik ve FPS", "Performans Modu", "Animasyonlar Azaltılsın", Java, the cleanup, the support bundle
// and the troubleshooter have entries of their own in the palette. palette-actions.test.ts checks that
// each row is found by its name and its words, setting-rows.test.ts that each one exists on a page.
import type { SectionId } from "./sections";

/** What has to be on for a row to be on its page. */
export type RowNeed =
  | "friends"
  | "signedIn"
  | "crews"
  | "inCrew"
  | "streamer"
  | "voice"
  | "share"
  | "canShare"
  | "fastPacks"
  | "iasSync"
  | "crewCapes"
  | "notMac";

export interface SettingRow {
  /** The row's `setting` (`Row`, `WideRow`). */
  id: string;
  section: SectionId;
  /** The row's own title: a key of the locale files. */
  title: string;
  /**
   * The heading it stands under (a key), which the palette shows beside it: "Oyun Açılınca" says
   * little without "Launcher". A row of a page without headings, or one that is itself a group,
   * goes with its page's name.
   */
  group?: string;
  /** Search words beside the title: older names first, then what players call it, tr and en. */
  words: readonly string[];
  needs?: RowNeed;
}

/**
 * The `setting` of a row that goes by a preference's own key: "passwordEye" is "password-eye". The
 * route takes lowercase words and dashes only (router.tsx) and drops any other `focus`.
 */
export function settingId(key: string): string {
  return key.replace(/[A-Z]/g, (letter) => `-${letter.toLowerCase()}`);
}

export const SETTING_ROWS: readonly SettingRow[] = [
  // Genel
  {
    id: "language",
    section: "general",
    title: "settings.general.language",
    group: "settingGroups.launcher",
    words: ["dil", "language", "ingilizce", "english", "türkçe", "turkish"],
  },
  {
    id: "game-start",
    section: "general",
    title: "settings.general.onGameStart",
    group: "settingGroups.launcher",
    words: ["oyun açılınca launcher", "küçülsün", "simge durumu", "gizlensin", "minimize"],
  },
  {
    id: "close-window",
    section: "general",
    title: "tray.closeSetting",
    group: "settingGroups.launcher",
    words: [
      "pencereyi kapatınca launcher",
      "tepsi",
      "arka planda çalışsın",
      "çarpı",
      "tray",
      "quit",
    ],
    needs: "notMac",
  },
  {
    id: "start-on-boot",
    section: "general",
    title: "settings.general.startOnBoot",
    group: "settingGroups.launcher",
    words: ["windows açılınca", "bilgisayar açılışında", "otomatik başlat", "startup", "autostart"],
  },
  {
    id: "notifications",
    section: "general",
    title: "settings.general.notifications",
    group: "settingGroups.launcher",
    words: ["bildirim", "bildirimler", "bildirimleri kapat", "notifications"],
  },
  {
    id: "overlay",
    section: "general",
    title: "overlay.setting",
    group: "settingGroups.inGame",
    words: ["overlay", "katman", "f7", "oyun içi panel", "oyun içi menü", "oyun içi sohbet"],
  },
  {
    id: "emoji",
    section: "general",
    title: "overlay.emojiSetting",
    group: "settingGroups.inGame",
    words: ["emoji", "emojiler", "f9", "ifade", "smiley"],
  },
  {
    id: "crew-capes",
    section: "general",
    title: "crewCape.setting",
    group: "settingGroups.inGame",
    words: ["pelerin", "pelerinler", "ekip pelerini", "cape"],
    needs: "crewCapes",
  },
  {
    id: "tooltip-fit",
    section: "general",
    title: "tweaks.tooltipFit",
    group: "settingGroups.inGame",
    words: ["ipuçlarını ekrana sığdır", "ipucu", "eşya açıklaması", "lore", "taşıyor", "tooltip"],
  },
  {
    id: "screenshot-copy",
    section: "general",
    title: "shotCopy.setting",
    group: "settingGroups.inGame",
    words: ["ekran görüntüsünü kopyala", "pano", "f2", "yapıştır", "clipboard"],
  },
  {
    id: "ias-sync",
    section: "general",
    title: "iasSync.setting",
    group: "settingGroups.inGame",
    words: ["account switcher", "oyunda hesap değiştir"],
    needs: "iasSync",
  },
  {
    id: "dialog-focus",
    section: "general",
    title: "tweaks.dialogFocus",
    group: "settingGroups.serverWindows",
    words: [
      "sunucu pencerelerinde ilk yazı kutusu seçilsin",
      "sunucu pencerelerinde ilk yazı kutusunu seç",
      "giriş penceresi",
      "login",
      "dialog",
    ],
  },
  {
    id: "password-eye",
    section: "general",
    title: "tweaks.passwordEye",
    group: "settingGroups.serverWindows",
    words: [
      "sunucu pencerelerinde şifreler gizlensin",
      "sunucu pencerelerinde şifreleri gizle",
      "şifre",
      "şifre gizle",
      "parola",
      "password",
    ],
  },
  {
    id: "dialog-wheel",
    section: "general",
    title: "tweaks.dialogWheel",
    group: "settingGroups.serverWindows",
    words: [
      "sunucu pencerelerinde fare tekerleği çalışsın",
      "fare",
      "tekerlek",
      "mouse",
      "wheel",
      "scroll",
    ],
  },
  {
    id: "fast-packs",
    section: "general",
    title: "fastPack.setting",
    group: "settingGroups.packs",
    words: ["hızlı kaynak paketi", "doku paketi yavaş", "paket yükleme", "fast pack", "quick pack"],
    needs: "fastPacks",
  },
  {
    id: "pack-memory",
    section: "general",
    title: "fastPack.remember",
    group: "settingGroups.packs",
    words: ["paket hatırlansın", "sunucu paketi", "server pack", "remember"],
    needs: "fastPacks",
  },
  // Görünüm ve Ses
  {
    id: "particles",
    section: "appearance",
    title: "settings.appearance.particles",
    group: "settingGroups.look",
    words: ["parçacık", "parçacıklar", "kıvılcım", "kar", "embers", "particles"],
  },
  {
    id: "season",
    section: "appearance",
    title: "season.title",
    group: "settingGroups.look",
    words: [
      "yılbaşı",
      "bayram",
      "ramazan",
      "kış",
      "cadılar bayramı",
      "sevgililer günü",
      "1 nisan",
      "paskalya",
      "etkinlik teması",
      "season",
      "theme",
    ],
  },
  {
    id: "friends-button",
    section: "appearance",
    title: "placement.friendsButton",
    group: "settingGroups.look",
    words: ["arkadaşlar düğmesinin yeri", "sol menü", "başlık çubuğu", "sidebar", "title bar"],
    needs: "friends",
  },
  {
    id: "sounds",
    section: "appearance",
    title: "settings.appearance.sounds",
    group: "settingGroups.sound",
    words: ["ses", "sesler", "sesi kapat", "launcher sesi", "tık sesi", "sound", "sounds"],
  },
  {
    id: "volume",
    section: "appearance",
    title: "settings.appearance.volume",
    group: "settingGroups.sound",
    words: ["ses seviyesi", "ses kıs", "volume", "sound volume"],
  },
  // Oyun Varsayılanları
  {
    id: "default-memory",
    section: "game",
    title: "settings.game.memory",
    words: ["varsayılan ram", "yeni kurulum belleği", "default memory"],
  },
  {
    id: "snapshots",
    section: "game",
    title: "settings.game.showSnapshots",
    words: ["snapshot", "snapshotlar", "deneme sürümü", "ön sürüm", "pre-release"],
  },
  {
    id: "jvm-args",
    section: "game",
    title: "settings.game.jvmArgs",
    words: ["jvm argümanları", "java argümanları", "başlatma parametresi", "arguments", "flags"],
  },
  // İndirmeler
  {
    id: "concurrent-downloads",
    section: "downloads",
    title: "settings.downloads.concurrent",
    words: [
      "indirme hızı",
      "yavaş indiriyor",
      "indirme",
      "indirmeler",
      "download speed",
      "downloads",
    ],
  },
  {
    id: "verify-files",
    section: "downloads",
    title: "settings.downloads.verify",
    words: ["dosyaları doğrula", "bozuk dosya", "dosya onar", "verify", "repair"],
  },
  {
    id: "prepare",
    section: "downloads",
    title: "prepare.setting",
    words: ["arka planda indir", "önceden indir", "background download"],
  },
  // Güncellemeler
  {
    id: "update-channel",
    section: "updates",
    title: "settings.updates.channel",
    words: ["beta", "beta kanalı", "kararlı", "channel", "stable"],
  },
  {
    id: "update-download",
    section: "updates",
    title: "settings.updates.autoDownload",
    words: ["otomatik güncelleme", "auto update"],
  },
  // Discord
  {
    id: "discord",
    section: "discord",
    title: "discordPlace.enabled",
    words: ["discord durumu", "discord etkinliği", "rich presence", "rpc"],
  },
  {
    id: "discord-place",
    section: "discord",
    title: "discordPlace.showPlace",
    group: "discordPlace.groupGame",
    words: ["discord yer", "nerede oynadığım"],
  },
  {
    id: "discord-address",
    section: "discord",
    title: "discordPlace.showAddress",
    group: "discordPlace.groupGame",
    words: ["discord sunucu adresi", "adresi gizle"],
  },
  {
    id: "discord-pack",
    section: "discord",
    title: "discordPlace.showPack",
    group: "discordPlace.groupGame",
    words: ["discord sürüm", "discord paket"],
  },
  {
    id: "discord-elapsed",
    section: "discord",
    title: "discordPlace.showElapsed",
    group: "discordPlace.groupGame",
    words: ["discord süre", "discord time played"],
  },
  {
    id: "discord-crew",
    section: "discord",
    title: "discordPlace.showCrew",
    group: "discordPlace.groupCrew",
    words: ["discord ekip", "discord crew"],
  },
  {
    id: "discord-crew-count",
    section: "discord",
    title: "discordPlace.showCrewCount",
    group: "discordPlace.groupCrew",
    words: ["discord ekip sayısı"],
  },
  {
    id: "discord-crew-name",
    section: "discord",
    title: "discordPlace.showCrewName",
    group: "discordPlace.groupCrew",
    words: ["discord ekip adı"],
  },
  // Veri ve Depolama
  {
    id: "data-folder",
    section: "data",
    title: "dataSettings.folder",
    group: "settingGroups.storage",
    words: ["veri klasörünü taşı", "launcher'ı başka diske taşı", "taşı", "d diski", "data folder"],
  },
  {
    id: "auto-cleanup",
    section: "data",
    title: "clean.auto",
    group: "dataSettings.cleanup.title",
    words: ["kendiliğinden temizle", "auto cleanup"],
  },
  {
    id: "trash",
    section: "data",
    title: "dataSettings.cleanup.trash.title",
    group: "dataSettings.cleanup.title",
    words: ["çöp kutusunu boşalt", "silinenler", "geri al", "deleted"],
  },
  {
    id: "import-legacy",
    section: "data",
    title: "dataSettings.legacy",
    group: "settingGroups.transfer",
    words: ["eski launcher", "eski dünyalarım", "aktar", "old launcher"],
  },
  {
    id: "import-launcher",
    section: "data",
    title: "import.settings.title",
    group: "settingGroups.transfer",
    words: ["tlauncher", "curseforge", "prism", "resmî launcher", "içe aktar", "import"],
  },
  {
    id: "usage-data",
    section: "data",
    title: "telemetry.setting",
    group: "settingGroups.support",
    words: ["telemetri", "kullanım verisi gönder", "istatistik", "telemetry", "analytics"],
  },
  {
    id: "launcher-reset",
    section: "data",
    title: "launcherReset.title",
    group: "settingGroups.reset",
    words: ["sıfırla", "launcher'ı sıfırla", "baştan başla", "reset"],
  },
  // Arkadaşlar
  {
    id: "friends-privacy",
    section: "friends",
    title: "social.settings.privacy",
    words: ["görüldü", "yazıyor", "oynama süresi", "ekip etiketi", "privacy"],
    needs: "signedIn",
  },
  {
    id: "share-last-seen",
    section: "friends",
    title: "social.settings.shareLastSeen",
    group: "social.settings.privacy",
    words: ["son görülme", "last seen"],
    needs: "signedIn",
  },
  {
    id: "share-server",
    section: "friends",
    title: "social.settings.shareServer",
    group: "social.settings.privacy",
    words: ["sunucu adresim görünmesin", "server address"],
    needs: "signedIn",
  },
  {
    id: "together-time",
    section: "friends",
    title: "crewWave2.together.setting",
    group: "social.settings.privacy",
    words: ["birlikte oynama süresi", "süreleri sil", "time together"],
    needs: "crews",
  },
  {
    id: "streamer",
    section: "friends",
    title: "socNext.streamer.title",
    group: "social.settings.privacy",
    words: ["yayın açarken gizle", "obs", "kodum görünmesin", "streamer mode", "streaming"],
    needs: "streamer",
  },
  {
    id: "friend-alerts",
    section: "friends",
    title: "social.settings.favorites",
    words: ["arkadaş bildirimleri", "favori çevrimiçi olunca", "friend alerts", "favorites"],
    needs: "signedIn",
  },
  {
    id: "crew-alerts",
    section: "friends",
    title: "teams.notify.title",
    words: ["ekibi sessize al", "ekip çağrısı bildirimi", "mute crew", "crew alerts"],
    needs: "inCrew",
  },
  {
    id: "chat-text-size",
    section: "friends",
    title: "chatProd.zoom.label",
    group: "chatProd.settings.title",
    words: ["sohbet yazı boyutu", "yazı küçük", "yazı büyüt", "punto", "text size", "font size"],
    needs: "signedIn",
  },
  {
    id: "settings-backup",
    section: "friends",
    title: "social.settings.backupToggle",
    group: "social.settings.backup",
    words: ["ayar yedeği", "ayarları yedekle", "yedek", "settings backup"],
    needs: "signedIn",
  },
  {
    id: "blocked",
    section: "friends",
    title: "social.settings.blocked",
    words: ["engel", "engellenenler", "engeli kaldır", "blocked", "unblock"],
    needs: "signedIn",
  },
  {
    id: "sessions",
    section: "friends",
    title: "social.settings.sessions",
    words: ["oturumlar", "diğer cihazlardan çık", "cihazlar", "sessions", "devices"],
    needs: "signedIn",
  },
  // Sesli Sohbet
  {
    id: "voice",
    section: "voice",
    title: "voice.settings.enabled",
    words: ["sesli sohbeti kapat", "arama kapat", "voice chat"],
    needs: "voice",
  },
  {
    id: "voice-mic",
    section: "voice",
    title: "voice.settings.mic",
    group: "settingGroups.microphone",
    words: ["mikrofon seç", "mic", "microphone"],
    needs: "voice",
  },
  {
    id: "voice-test",
    section: "voice",
    title: "voice.settings.test",
    group: "settingGroups.microphone",
    words: ["mikrofon testi", "sesim gitmiyor", "sesim çıkmıyor", "mic test"],
    needs: "voice",
  },
  {
    id: "voice-mode",
    section: "voice",
    title: "voice.settings.mode",
    group: "settingGroups.microphone",
    words: ["bas konuş", "konuşunca", "push to talk", "ptt"],
    needs: "voice",
  },
  {
    id: "voice-noise",
    section: "voice",
    title: "voice.settings.noise",
    group: "settingGroups.microphone",
    words: ["gürültü", "arka plan sesi", "noise suppression"],
    needs: "voice",
  },
  {
    id: "voice-output",
    section: "voice",
    title: "voice.settings.output",
    group: "settingGroups.headphones",
    words: ["kulaklık", "hoparlör", "ses gelmiyor", "headphones", "speaker"],
    needs: "voice",
  },
  {
    id: "voice-volume",
    section: "voice",
    title: "voice.level.output",
    group: "settingGroups.headphones",
    words: ["sesli sohbet ses seviyesi", "herkesi kıs", "voice volume"],
    needs: "voice",
  },
  {
    id: "voice-sounds",
    section: "voice",
    title: "voice.sounds.title",
    group: "settingGroups.headphones",
    words: ["katılma ve ayrılma sesleri", "join sounds"],
    needs: "voice",
  },
  {
    id: "voice-ask",
    section: "voice",
    title: "voice.call.askFirst",
    group: "settingGroups.callsAndMessages",
    words: ["aramadan önce sor", "yanlışlıkla arama", "ask before calling"],
    needs: "voice",
  },
  {
    id: "voice-peek",
    section: "voice",
    title: "roomChat.settings.peek",
    group: "settingGroups.callsAndMessages",
    words: ["mesaj önizlemelerini göster", "önizleme", "previews"],
    needs: "voice",
  },
  {
    id: "voice-key-mute",
    section: "voice",
    title: "voice.settings.muteKey",
    group: "voice.settings.shortcuts",
    words: ["mikrofon kısayolu", "susturma tuşu", "mute key"],
    needs: "voice",
  },
  {
    id: "voice-key-deafen",
    section: "voice",
    title: "voice.settings.deafenKey",
    group: "voice.settings.shortcuts",
    words: ["sağırlaştırma tuşu", "deafen key"],
    needs: "voice",
  },
  {
    id: "watch-quality",
    section: "voice",
    title: "shareView.settings.quality",
    group: "shareView.settings.watching",
    words: ["yayın bulanık", "izleme kalitesi", "stream quality"],
    needs: "share",
  },
  {
    id: "watch-duck",
    section: "voice",
    title: "shareView.settings.duck",
    group: "shareView.settings.watching",
    words: ["yayın sesini kıs", "yayın sesi", "duck", "stream volume"],
    needs: "share",
  },
  {
    id: "share-quality",
    section: "voice",
    title: "share.quality.label",
    group: "shareView.settings.sharing",
    words: ["ekran paylaşımı", "ekran paylaşım kalitesi", "yayın aç", "screen share quality"],
    needs: "canShare",
  },
  {
    id: "share-audio",
    section: "voice",
    title: "share.audio.label",
    group: "shareView.settings.sharing",
    words: ["ekran paylaşımı sesi", "oyun sesi paylaşılsın", "screen share sound"],
    needs: "canShare",
  },
];
