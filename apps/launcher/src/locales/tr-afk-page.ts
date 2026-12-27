// AFK-PAGE: an AFK account's own page (docs/tasks/afk-page.md): its frame, and what its settings hold
// now in one line each. Short, titles in Title Case, no codes.
export const trAfkPage = {
  tabs: { settings: "Ayarlar", live: "Canlı" },
  /** The other accounts' heads beside the way back. */
  others: "Diğer hesaplar",
  moreAccounts: "Diğer Hesaplar",
  /** An account this computer has too: which of its two sets the page shows. */
  place: { label: "Hesabın yeri", here: "Bu Bilgisayar", cloud: "Bulut" },
  /** The page of a 7/24 Bulut account while nobody is signed in to Friends. */
  signedOut: "Bu hesap için Arkadaşlar'a giriş yapın",
  /** The groups of "Diğer Ayarlar". */
  groups: {
    connection: "Bağlantı",
    game: "Oyun İçi",
    tasks: "Tekrarlanan Komutlar",
    log: "Uyarılar ve Günlük",
  },
  /** A question's line, beside the ones it shares with 7/24 Bulut (`setup.account.answers`). */
  answers: {
    /** A list that is switched off. */
    off: "Kapalı",
    /** "Diğer Ayarlar": what of it is on. */
    on: "Açık: {{list}}",
    allOff: "Hepsi kapalı",
    /** Reply rules that are all patterns: no phrase to show. */
    rules: "{{count}} kural",
    autoStart: "otomatik bağlanma",
    relog: "yeniden bağlanma",
    antiAfk: "AFK engelleme",
    eat: "otomatik yemek",
    inventory: "envanter",
    movement: "hareket",
    tasks: "{{count}} tekrarlanan komut",
    alerts: "sohbet uyarıları",
    chatLog: "sohbet günlüğü",
  },
  /** What the login commands' "Gelişmiş" holds. */
  login: {
    everyJoin: "{{delay}} sn arayla, her girişte",
    firstOnly: "{{delay}} sn arayla, yalnız ilk girişte",
  },
  /** When a repeated command runs; its first letter is raised where it starts the line. */
  task: {
    fresh: "Yeni Komut",
    everyJoin: "her girişte",
    firstJoin: "ilk girişte",
    between: "{{min}} ile {{max}} arayla",
    same: "{{time}} arayla",
    never: "Hiç çalışmaz",
  },
  rule: {
    fresh: "Yeni Kural",
    noReply: "Yanıt yok",
    /** Who writes the server's own lines, in the example under a rule. */
    server: "Sunucu",
    sound: "Bildirim sesi",
  },
};
