// SHEET-UX: an AFK account's settings panel (desktop and 7/24 Bulut) in a few sections, its change
// bar, and the card's settings button while edits wait unsaved (docs/tasks/sheet-ux.md).
export const trAfkPanel = {
  /** The rail, by what the player asks: where it connects, what it types, what it does, ... */
  sections: {
    connection: "Bağlantı",
    commands: "Komutlar",
    /** Not "Oyunda": that is the card's word for an account in the game. */
    game: "Oyun İçi",
    replies: "Otomatik Yanıt",
    /** Not "Kayıt": the servers' /kayıt is signing up. */
    log: "Uyarılar ve Günlük",
  },
  /** A rail section holding edits not saved yet (read after its name). */
  unsavedSection: "kaydedilmemiş değişiklik var",
  /** The card's settings button while the panel was closed with edits in it. */
  settingsUnsaved: "Ayarlar, kaydedilmemiş değişiklik var",
  /** A list row's switch, right beside it ("Komutu kullan" is its name). */
  use: "Kullanılsın",
  /**
   * A line's secret switch while it is not secret yet (pressed, it says "Gizli"). Never "Gizle":
   * that word folds a question away (TASTE-SWEEP SETUP-UX-L r1, one word for one job).
   */
  makeSecret: "Gizli Yapın",
  ruleOrdinal: "{{n}}. kural",
  commandOrdinal: "{{n}}. komut",
  /** The change bar's region. */
  barLabel: "Kaydedilmemiş değişiklikler",
  /**
   * Under the one address field ("mc.sunucu.net:25570"), when the port is out of range. The colon
   * by its name and its sign: "iki nokta" alone read as the address's dots.
   */
  portRange: "İki nokta üst üsteden (:) sonraki sayı 1 ile 65535 arasında olmalı.",
  /** Two numbers of one wait: "5 sn ile 10 sn arası". */
  rangeJoin: "ile",
  rangeAfter: "arası",
  /** A scheduled task's "every 300–600 sn". */
  interval: "Aralık",
  /** A running desktop account's plain save, beside "Kaydet ve yeniden bağlan". */
  saveOnly: "Yalnız Kaydedin",
  /**
   * The toast after a close with edits waiting (a closed panel reads as a saved one); waiting, not
   * failed ("kaydedilmedi" read as an error).
   */
  kept: {
    title: "{{name}} ayarlarındaki değişiklikler bekliyor",
    body: "Kaydetmek için ayarları yeniden açın.",
  },
  /** A desktop scheduler task (the client's "send" stays out of sight). */
  task: {
    line: "Komut ya da Mesaj",
    linePlaceholder: "/kit günlük",
    /** An action of the client's own kind ("log …", "script …"), kept as written. */
    raw: "İstemci Komutu",
    onJoin: "Ne Zaman",
    every: "Her Girişte",
    first: "Yalnız İlk Girişte",
    never: "Yalnız Aralıkla",
    neverRuns: "Bu görev hiç çalışmaz: girişte ya da aralıkla çalışmasını seçin.",
  },
  /** Under a cloud account's login line after the machine stopped it for a wrong password. */
  wrongPassword: "Sunucu bu şifreyi kabul etmedi. Doğrusunu yazın.",
  /** The same while the line is kept in the cloud: its field opens with "Değiştir". */
  wrongPasswordSealed: 'Sunucu bu şifreyi kabul etmedi. "Değiştirin"e basın, doğrusunu yazın.',
  /**
   * An auto-reply rule's card, desktop and 7/24 Bulut, in the site's words (afk.projects.gg): a
   * plain phrase by default, a pattern only on the way for those who know it.
   */
  rule: {
    match: "Mesajda Geçen Söz",
    pattern: "Özel Kalıp",
    patternPlaceholder: "(?i)^!davet \\w+$",
    patternHelp: "Düzenli ifade. Büyük küçük harf fark etmesin diye başına (?i) yazın.",
    writeMyself: "Kalıbı Kendim Yazacağım",
    toPlain: "Düz Söze Dönün",
    /** A pattern ProBot AI made shows as its sentence under this label (7/24 Bulut). */
    matchWhen: "Ne zaman yanıt verir?",
    showPattern: "Kalıbı Gösterin",
    hidePattern: "Kalıbı Gizleyin",
    /** Named by what it does, as on afk.projects.gg ("ProBot AI … kalıp kurar"). */
    askAi: "ProBot AI ile Kalıp Kurun",
    /** Says what it changes: the secret reply beside it has its own "Değiştir" (TASTE-2). */
    change: "Kalıbı Değiştirin",
    /**
     * The pattern helper (7/24 Bulut only; the service's "Pattern helper"): the player's own
     * words in, one plain sentence and example messages out. Its refusals come worded from the
     * launcher's command, in the site's words.
     */
    helper: {
      title: "ProBot AI",
      prompt: "Hangi mesajlara yanıt versin? Kendi sözlerinizle yazın.",
      placeholder: "Örnek: biri tp ya da ışınla yazınca",
      ask: "Oluşturun",
      asking: "Hazırlanıyor",
      catches: "Yanıt Verir",
      misses: "Yanıt Vermez",
      // Not the rule's own "Kullan" switch in the same card (TASTE-2).
      use: "Bu Kalıbı Kullanın",
      retry: "Tekrar Deneyin",
      close: "Kapatın",
      tooLong: "En çok 200 karakter yazabilirsiniz.",
    },
    cooldown: "İki Yanıt Arası",
    ownerOnly: "Yalnız Bana Yanıt Versin",
    /** The cloud: the player's own name from above the rules. */
    ownerOnlyHelp: "Yalnız {{name}} yazınca çalışır.",
    ownerFirst: "Önce yukarıda oynadığınız hesabın adını yazın.",
    /** The desktop: the client takes the launcher's account as its owner. */
    ownerDesktop: "Yalnız launcher'da oynadığınız hesap yazınca çalışır.",
    /** The desktop's three replies, each to its own kind of message. */
    emptyReply: "Boş bıraktığınız yerde yanıt verilmez.",
    insert: "Yanıta Ekleyin",
    sender: "Yazanın Adı",
    insertSender: "Yanıta yazanın adını ekleyin",
  },
};
