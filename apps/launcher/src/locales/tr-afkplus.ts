// AFK+ (AFKPLUS-L, FREE-L): the AI tier of a 7/24 Bulut account, on the AFK page only while the
// service shows it. The site's words where the same thing is named (afk.projects.gg's AFK+ tab), so
// the launcher, the site and the phone read as one product (afkplus-free.md §7.6). Short, sentence
// case, "sen". Turkish endings after numbers, times and dates come with the value
// (features/afk/cloud/plus/words.ts): a placeholder such as {{when}} already reads "18:20'de".
// Root key `afkPlus`.
export const trAfkPlus = {
  name: "AFK+",
  // Under what the assistant made or did: the order card, an approval, the feed, the week (27 Oct
  // 2026, the owner: the assistant can make mistakes).
  aiNote: "ProBot AI yapay zekâdır, hata yapabilir.",
  intro: {
    // The price beside it buys a whole account: the 24/7 machine comes with the assistant. The
    // product's name never breaks (a no-break space after "7/24").
    subtitle: "Siz yokken pazarlık eden ProBot AI, 7/24 Bulut dâhil.",
    pricePerMonth: "Aylık {{price}}",
    start: "afk.projects.gg'de Başlayın",
    soldOut: "Şu an boş AFK+ yeri yok",
    closed: "AFK+ şu an satışta değil",
    chatLabel: "Örnek bir pazarlık",
    // A real haggle as the player reads it in the game's chat, each line after its speaker's name
    // (never the [AFK+] tag: the player's choice, off by default). Its last step reads as any
    // other offer: "son teklif" would give the limit away (§3.5). The lines stay as players type
    // them ("elytra"); the outcome under them is the system's sentence, in the game's name.
    chat: {
      // A gamer tag, as the site's demo seller (no real first name in sample data).
      them: "Neon_Drift",
      c1: "elytra var, 45k",
      c2: "Merhaba, 34.000 olur mu?",
      c3: "40 olmaz mı",
      c4: "37.500 olur mu?",
      c5: "tamam, anlaştık",
    },
    outcome: "Elitra 37.500'e alındı. Sınırınızın 2.500 altında.",
    promise: "Belirlediğiniz fiyatı aşmaz, büyük alımlarda önce size sorar.",
    // Where AFK+ works, said where the player decides (Studio's "Her sunucuda").
    projectsOnly: "AFK+ şimdilik yalnız Projects'te çalışır.",
    anyServer:
      "AFK+, hesabınızın girebildiği her sunucuda çalışır. Projects dışındaki sunucularda takası siz yaparsınız.",
  },
  // AFK+ ended (the site's words): said once, with the way back and what is kept.
  ended: {
    // {{day}} comes with its ending ("24 Aralık'ta").
    title: "AFK+ {{day}} bitti",
    kept: "Siparişleriniz ve ayarlarınız duruyor.",
    accountFirst: "Önce hesabın süresini uzatın.",
    renew: "AFK+'yı Yenileyin",
  },
  // Why AFK+ cannot be bought now, the site's words. {{when}} with its ending ("30 Ekim'e").
  refusal: {
    off: "AFK+ şu\u00a0an satışta değil.",
    paused: "AFK+ bakımda, şu\u00a0an satış yok.",
    salesClosed: "AFK+ satışı şu\u00a0an kapalı.",
    soldOut: "Şu\u00a0an boş AFK+ yeri yok.",
    inviteOnly: "AFK+ şu\u00a0an yalnız davetli oyunculara açık.",
    restricted: "AFK+'yı şu\u00a0an kullanamazsınız.",
    restrictedUntil: "AFK+'yı {{when}} kadar kullanamazsınız.",
  },
  card: {
    open: "AFK+",
    openLabel: "{{name}} için AFK+ panelini açın",
    // What waits for the player's answer: a deal's OK, a trade to mark, an item to confirm. Whose
    // it is, as the panel's "Seni bekleyenler" says.
    approvals: "{{count}} karar sizi bekliyor",
    // The card's stop under "ProBot AI çalışıyor": the whole account leaves the game, not only the
    // AI (the site's words; TASTE-SWEEP, BETA-FB).
    stopAccount: "Hesabı Durdurun",
    upgrade: "AFK+'ya Yükseltin",
    // The order card (afkplus-free.md §1.6): the order as read, in plain lines.
    noItem: "Eşya seçilmedi",
    // A figure not given yet (its question, when there is one, waits below the figures).
    unset: "Yazılmadı",
    toBuy: "Alınacak",
    toSell: "Satılacak",
    qty: "Adet",
    target: "Hedef",
    atMost: "En fazla",
    atLeast: "En az",
    each: "adet başına",
    forItem: "Karşılığında {{item}}",
    forMoney: "Karşılığında para",
    // Said once where the server's money has no name of its own.
    forMoneyBare: "Oyundaki parayla",
    style: "Pazarlık: {{style}}",
    valid: "{{count}} gün geçerli",
    bot: "Takası ProBot AI yapar.",
    owner: "Takası siz yaparsınız.",
    ownerHere: "Bu sunucuda takası siz yaparsınız.",
    durability: "En az %{{pct}} dayanıklı",
    named: "örsle ad verilmiş olabilir",
    cursed: "lanetli olabilir",
    wrote: 'Yazdığınız: "{{text}}"',
    // Words that carry their own quotes are not quoted again.
    wroteQuoted: "Yazdığınız: {{text}}",
    editItem: "Eşyayı düzenleyin",
    editQty: "Adedi düzenleyin",
    editTarget: "Hedef fiyatı düzenleyin",
    editLimit: "Sınırı düzenleyin",
    editPay: "Karşılığı düzenleyin",
    editStyle: "Pazarlığı düzenleyin",
    editDays: "Süreyi düzenleyin",
    editTrade: "Takası kimin yapacağını düzenleyin",
    editReq: "Şartları düzenleyin",
    discard: "Vazgeçin",
    edit: "Düzenleyin",
    save: "Kaydedin",
    // "Kaydet" pressed before the card's questions are answered.
    answerFirst: "Kaydetmeden önce soruyu cevaplayın.",
    answerFirstMany: "Kaydetmeden önce soruları cevaplayın.",
    fixFirst: "Kaydetmeden önce Düzenleyin'e basıp eksikleri tamamlayın.",
    // One line under the card, not a question: it does not stop the save.
    notes: {
      approval_pref: "Sormadan tamamlaması için ince ayardan yetkiyi değiştirin.",
      named_player: "Siparişler herkese açıktır. Bir oyuncuya bağlanmaz.",
      notify_only: "Harcama sınırı koymadığınız için almaz, bulunca haber verir.",
      item_pay_off: "Eşyayla takas ayarlarınızda kapalı. Takas parayla yapılır.",
    },
  },
  // The assistant's state in one short sentence (never a code).
  ai: {
    on: "ProBot AI çalışıyor",
    // A new AFK+ account answers with the defaults (README: `enabled: true`) until it is set up.
    setup: "ProBot AI varsayılan ayarlarla çalışıyor",
    // AFK+ never starts by itself (the owner, 28 Oct): until the player's first "Başlat".
    ready: "ProBot AI hazır. Başlatınca çalışır.",
    unknown: "ProBot AI'ın durumu şu\u00a0an alınamıyor",
    // Bought a moment ago: its machine is reached and has not said anything of it yet.
    starting: "ProBot AI hazırlanıyor",
    // The account is out of the game by the player's own stop.
    resting: "ProBot AI hesap oyuna girince çalışır",
    restricted: "AFK+'dan uzaklaştırıldınız",
    restrictedUntil: "{{when}} kadar AFK+'dan uzaklaştırıldınız",
    staff: "ProBot AI'ı yetkililer durdurdu",
    serviceOff: "AFK+ şu an kapalı, hesabınız AFK'da kalıyor",
    servicePaused: "AFK+ bakımda, hesabınız AFK'da kalıyor",
    server: "Bu sunucuda AFK+ kapalı, hesabınız AFK'da kalıyor",
    player: "ProBot AI'ı siz durdurdunuz",
    breakOn: "ProBot AI molada",
    breakUntil: "ProBot AI {{when}} kadar molada",
    schedule: "Çalışma saatleri dışında",
    scheduleUntil: "Çalışma saatleri dışında, {{when}} başlar",
    gate: "ProBot AI güvenlik için durdu, yeniden başlatabilirsiniz",
    muted: "Sunucu hesabı susturdu, ProBot AI'ı yeniden başlatabilirsiniz",
    host: "Yapay zekâ bakımda, hesabınız AFK'da kalıyor",
    budget: "Yapay zekâ bugünlük durdu, hesabınız AFK'da kalıyor",
    outage: "Yapay zekâya şu an ulaşılamıyor, hesabınız AFK'da kalıyor",
    quota: "Kontörünüz bitti, hesabınız AFK'da kalıyor",
    quotaUntil: "Kontörünüz bitti, {{when}} yeniden cevap verir",
    // Which window ran out, when the allowance stopped at one of them: kontör, the site's word for
    // it ("sınır" is the spending limits'; TOPUP's look).
    quotaW5h: "5 saatlik kontörünüz bitti",
    quotaW5hUntil: "5 saatlik kontörünüz bitti, {{when}} yenilenir",
    quotaWeek: "Haftalık kontörünüz bitti",
    quotaWeekUntil: "Haftalık kontörünüz bitti, {{when}} yenilenir",
    // Under the state while the allowance is used up (cloud-afk README "AFK+ quotas").
    quotaNote:
      "Şimdilik yalnız hazır mesajlarla cevap veriyor. Hesabınız AFK'da kalıyor, bekleyen alımları onaylayabilirsiniz.",
    // One verb for it: it stops, you stop it.
    paused: "ProBot AI durdu",
    tradeLobby: "Hesap lobide, oyun moduna dönünce takasa başlar",
    tradeProfile: "Bu oyun modunda takas şu an kapalı",
    // It saw a trade window it does not know and stopped trading by itself (`trade.off: "halted"`).
    tradeHalted:
      "ProBot AI takasları durdurdu: tanımadığı bir takas penceresi gördü. Takasları şimdilik siz yaparsınız.",
    tradeOwner: "Bu sunucuda ProBot AI anlaşır, takası siz yaparsınız",
    notifyOnly: "Harcama sınırı koymadığınız için ProBot AI almıyor, bulunca haber veriyor",
    // On the account's card, after the "AFK+" label: the states that name AFK+, without the name.
    line: {
      restricted: "Uzaklaştırıldınız",
      restrictedUntil: "{{when}} kadar uzaklaştırıldınız",
      serviceOff: "Şu an kapalı, hesabınız AFK'da kalıyor",
      servicePaused: "Bakımda, hesabınız AFK'da kalıyor",
      server: "Bu sunucuda kapalı, hesabınız AFK'da kalıyor",
    },
  },
  control: {
    stop: "ProBot AI'ı Durdurun",
    start: "ProBot AI'ı Başlatın",
    stopLabel: "ProBot AI'ı durdurun",
    startLabel: "ProBot AI'ı başlatın",
    stopped: "ProBot AI durduruldu",
    started: "ProBot AI başlatıldı",
    failed: "ProBot AI şu an değiştirilemedi.",
  },
  panel: {
    // The site's names in the site's order (PLUS-ACTIVITY, SETUP-UX): the feed is "Etkinlik" and
    // holds the conversations too, the week's statement "Özet".
    sections: {
      feed: "Etkinlik",
      orders: "Siparişler",
      settings: "Ayarlar",
      report: "Özet",
    },
    // Beside "Etkinlik": approvals and players waiting for the player's answer, said to a screen
    // reader after the bare number.
    waiting: "{{count}} sizi bekliyor",
    sectionsLabel: "AFK+ bölümleri",
    loadFailed: "AFK+ ayarları yüklenemedi.",
    // The machine cannot be reached (README: the log and the messages are read live from it, answers
    // to approvals are kept and reach it on its return): said once, above the section, with the
    // product's name ("sunucu" would read as the Minecraft server, "makine" is far from a player).
    away: {
      title: "7/24 Bulut'a şu an ulaşılamıyor",
      body: "Hesabınız hâlâ oyunda olabilir.",
      approvals: "Onaylara verdiğiniz cevaplar kaydedilir, süre dolmadan dönerse uygulanır.",
    },
    // AFK+ under maintenance (`plusMode: paused`): said once, above the section.
    service: {
      title: "AFK+ bakımda",
      body: "Siparişleriniz bakım bitince devam eder.",
    },
  },
  // How AFK+ works on the account's server, said once where it matters.
  server: {
    owner: "Bu sunucuda ProBot AI konuşur ve anlaşır. Takası siz yaparsınız.",
    off: "Bu sunucuda AFK+ kapalı. Hesabınız AFK'da kalıyor.",
  },
  // The AI usage allowance is "kontör" to the player (owner, 25 Oct: not "kredi", which is the
  // mc.projects.gg site balance); code and API names (`credits`, `allowance`) stay.
  quota: {
    title: "Kontör",
    w5h: "5 Saatlik",
    week: "Haftalık",
    used: "{{percent}} kullanıldı",
    // A window used up: the word, as on the site (the line under it says when it renews).
    usedUp: "Bitti",
    resets: "{{when}} yenilenir",
    notStarted: "İlk kullanımda başlar",
    replies: "Yaklaşık {{count}} cevap kaldı",
    // Under "Yaklaşık N cevap kaldı", which counts the gifts too; the site's own words. {{day}}
    // comes with its ending ("1 Kasım'a").
    giftAll: "Hepsi hediye",
    giftAllUntil: "Hepsi hediye, {{day}} kadar geçerli",
    giftSome: "Yaklaşık {{count}} tanesi hediye",
    giftSomeUntil: "Yaklaşık {{count}} tanesi hediye, {{day}} kadar geçerli",
    frozen: "Kontörünüz yetkililerce donduruldu.",
    // AFK+ extra credits (cloud-afk README "AFK+ extra credits"): how many of the replies the
    // bought credits pay for (the gift's words), the moment they pay for all, and the button that
    // opens the site's packs.
    bought: "Yaklaşık {{n}} tanesi aldığınız kontörden",
    // "Aldığın kontör" first: "Şu an aldığın" read as "the kontör you are buying now".
    boughtInUse: "Aldığınız kontör şu an kullanılıyor.",
    buy: "Ek Kontör Alın",
    asOf: "Son bilgi {{time}}",
    // README "Saving": past the player's share, small talk and public chat scans stop; deals go on.
    saver:
      "Kontörünüz azaldığı için ProBot AI yalnız pazarlık mesajlarına cevap verir, genel sohbette satılık eşya aramaz.",
  },
  // "Etkinlik": every step the assistant took and how it ended (afkplus-free.md §5.4), a player's
  // day in one row with its conversation (PLUS-ACTIVITY; the site's and the phone's words).
  audit: {
    // What waits for the player: approvals, "Takası sen yap", first sights, messages to answer.
    approvalsTitle: "Sizi Bekleyenler",
    // What closed in the last ten minutes, under what still waits (never read as still open).
    approvalsRecent: "Kapananlar",
    title: "Etkinlik",
    filter: "Etkinliği süzün",
    filters: {
      all: "Tümü",
      deals: "Anlaşmalar",
      messages: "Yazışmalar",
      warnings: "Retler",
    },
    search: "Oyuncu ya da eşya arayın",
    noMatch: "Bu aramayla eşleşen bir şey yok.",
    // A player's message that waits for the player's answer, among what waits.
    wrote: "{{name}} size yazdı",
    reply: "Cevap Yazın",
    // The conversation's title under a player's steps (the row already names the player).
    conversation: "Yazışma",
    // The slim line over the list: today's trades, what was spent against the total limit (the
    // kontör is the rail's alone, in view beside it).
    summary: "Bugünün özeti",
    tradesToday: "Bugün {{count}} takas",
    tradesNone: "Bugün takas yok",
    spentOf: "Harcanan: {{spent}} / {{total}}",
    today: "Bugün",
    yesterday: "Dün",
    older: "Önceki Günler",
    retry: "Tekrar Deneyin",
    reconnecting: "Canlı bağlantı koptu, yeniden bağlanılıyor.",
    empty: "Henüz bir şey yok. ProBot AI bir mesaj aldığında burada görürsünüz.",
    noneHere: "Bu türde bir şey yok.",
    off: "Etkinlik şu an kapalı.",
    offline: "Yenileri 7/24 Bulut dönünce görünür.",
    offlineEmpty: "Etkinlik 7/24 Bulut dönünce görünür.",
    failed: "Etkinlik yüklenemedi.",
    kept: "Ayrıntı 7 gün saklanır, daha eskisi Özet'teki takas listesinde.",
    hidden: "Uygunsuz mesaj gizlendi.",
    show: "Gösterin",
    // ProBot AI was never started ("Daha sonra" in the setup): it cannot get a message yet.
    notStarted: "ProBot AI'ı başlatınca yaptıkları burada görünür.",
    // One line per step. A player's steps sit under their name (the row), so no line says it again
    // (TASTE-SWEEP r1, the site's same lines); `p` a price, `deal` "1 Elitra = 37.500 ripple", `i`
    // the item when the entry names one.
    lines: {
      pm_in: "Yazdı:",
      reply: "ProBot AI cevap verdi:",
      owner_msg: "Siz yazdınız:",
      // ProBot AI's offer and the other player's ask, with what they bargain over.
      offer: "ProBot AI, {{i}} için {{p}} teklif etti",
      offerBare: "ProBot AI {{p}} teklif etti",
      counter: "{{i}} için {{p}} istedi",
      counterBare: "{{p}} istedi",
      agree: "ProBot AI anlaştı: {{deal}}",
      // An approval's steps say the deal when the entry carries it ("Onayın istendi: 2 Netherit
      // Külçesi = 9 Elmas"), as the order menu's (afk-agent README, "Audit log").
      withDeal: "{{line}}: {{deal}}",
      ask_owner: "Onayınız istendi",
      ask_ownerOf: "{{i}} için onayınız istendi",
      owner_ok: "Onayladınız",
      owner_no: "Reddettiniz",
      owner_timeout: "Onay süresi doldu",
      trade_start: "Takas başladı",
      trade_done: "Takas tamamlandı: {{deal}}",
      trade_doneBare: "Takas tamamlandı",
      trade_fail: "Takas olmadı: {{r}}",
      handoff: "Takas size bırakıldı",
      handoff_done: "Takası yaptınız",
      handoff_no: "Takas olmadı",
      cancel: "Pazarlık bırakıldı: {{r}}",
      refuse: "Cevap verilmedi: {{r}}",
      refuseWho: "Yazdı, cevap verilmedi: {{r}}",
      // An older agent's find (no `r`): the old line.
      found: "Sohbette satılık bulundu: {{i}}, {{p}}",
      foundBare: "Sohbette satılık bulundu: {{i}}",
      // Where a seller or an order was seen (DONUT-ORDER: `r` menu, chat, pm). `what` is "64 Elmas"
      // (the count when it is known), with the price after a comma where the entry has one.
      foundMenu: "Sipariş menüsünde buldu: {{what}}, tanesi {{each}}",
      foundMenuBare: "Sipariş menüsünde buldu: {{what}}",
      foundChat: "Sohbette buldu: {{what}}",
      foundPm: "Mesajda buldu: {{what}}",
      // The deal notation as everywhere in the log ("=", not an arrow).
      menu_done: "Sipariş menüsünde teslim etti: {{deal}}",
      menu_fail: "Sipariş menüsünde teslim etmedi: {{what}} ({{r}})",
      menu_failBare: "Sipariş menüsünde teslim etmedi: {{r}}",
      ads_stopped: "Sohbet ilanları durdu: sunucu spam uyarısı verdi",
      ads_stoppedBare: "Sohbet ilanları durdu",
      confirm_item: "Eşya için onayınız istendi",
      confirm_itemOf: "{{i}} için onayınız istendi",
      order_done: "Sipariş tamamlandı",
      order_doneOf: "{{i}} siparişi tamamlandı",
      order_expired: "Siparişin süresi doldu",
      order_expiredOf: "{{i}} siparişinin süresi doldu",
      paused: "ProBot AI durdu: {{r}}",
      pausedBare: "ProBot AI durdu",
      resumed: "ProBot AI yeniden çalışıyor",
      quota: "Kontörünüz bitti",
      gate: "Güvenlik kuralı bir işlemi durdurdu",
      gateWhy: "Güvenlik kuralı bir işlemi durdurdu: {{r}}",
      other: "Bir işlem kaydedildi",
    },
    // Why a delivery to the server's order menu did not happen (`menu_fail`'s `r`; afk-agent README,
    // "Audit log").
    menuReasons: {
      mismatch: "pencere teslimatı göstermedi",
      window: "pencere tanınmadı",
      timeout: "zaman aşımı",
      unclear: "teslim görülmedi",
      inventory: "eşyalar konamadı",
      gate: "izin verilmedi",
      item: "izin verilmedi",
      other: "başka bir neden",
    },
    reasons: {
      blocked: "engellediğiniz oyuncu",
      friends_only: "arkadaş listenizde değil",
      side_off: "alış ya da satış kapalı",
      pay_kind: "ödeme türü uymadı",
      rules: "kural dışı istek",
      unsafe: "uygunsuz mesaj",
      injection: "talimat denemesi",
      rate: "çok sık yazdı",
      hours: "çalışma saatleri dışında",
      break: "moladasınız",
      quota: "kontör bitti",
      limit: "en fazla fiyatın üstünde",
      budget: "harcama sınırı doldu",
      price: "fiyat olağan dışı",
      mismatch: "takastaki eşya farklıydı",
      timeout: "süre doldu",
      far: "uzaktaydı",
      busy: "başka takastaydı",
      owner: "siz reddettiniz",
      service: "bakım",
      gate: "güvenlik kuralı",
      not_looking: "sipariş bitti",
      other: "başka bir neden",
    },
  },
  approval: {
    // The other player and their side ("Satıcı: Kaan_07"): a label, so the name takes no ending.
    partyBuy: "Satıcı: {{name}}",
    partySell: "Alıcı: {{name}}",
    why: {
      above: "Onay sınırının üstünde",
      new_counterpart: "Bu oyuncuyla ilk anlaşma",
      authority: "Anlaşmaları kendiniz onaylamayı seçtiniz",
      price_unusual: "Fiyat alışılmadık",
      budget: "Toplam harcama sınırı doldu",
      daily: "Günlük harcama sınırı doldu",
      other: "Onayınız gerekiyor",
    },
    // The time an approval still waits; unanswered, it counts as a no (README `approvalTimeoutMin`).
    left: "{{count}} dk kaldı",
    lessThanMinute: "1 dakikadan az kaldı",
    approve: "Onaylayın",
    reject: "Reddedin",
    lower: "Fiyatı Düşürün",
    // Haggling again needs the assistant's AI: while it is stopped or paused, under the buttons.
    lowerLater: "ProBot AI yeniden çalışınca fiyatı düşürebilirsiniz.",
    lowerLabel: "En Fazla",
    // {{price}} comes with its ending ("37.500'den az").
    lowerPlaceholder: "{{price}} az",
    lowerSend: "Bu Fiyata İndirmeyi Deneyin",
    // What lowering does, under the field (its outcome is not obvious). "ile" takes no ending: a
    // player's name cannot be inflected safely ("Kaan_07").
    lowerHelp:
      "ProBot AI {{name}} ile bu fiyat için yeniden pazarlık eder. Olmazsa anlaşma bozulur.",
    lowerTooHigh: "{{price}} düşük bir tutar yazın.",
    cancel: "Vazgeçin",
    states: {
      approved: "Onaylandı",
      rejected: "Reddedildi",
      expired: "Süresi doldu",
      closed: "Kapandı",
      closedStopped: "ProBot AI durduğu için kapandı",
      closedGone: "Teklif kalmadığı için kapandı",
      closedService: "AFK+ bakıma girdiği için kapandı",
    },
    loweredTo: "{{asked}} yerine en fazla {{price}} ile onaylandı",
    approved: "Onayınız iletildi",
    rejected: "Reddiniz iletildi",
    closedMeanwhile: "Bu onay artık beklemiyor.",
  },
  // "Takası sen yap": the deal is agreed and the player makes the trade (afkplus-free.md §4.4).
  handoff: {
    title: "Takası Siz Yapın",
    body: "{{who}} ile anlaştınız: {{deal}}. Takası oyunda yapın, sonra burada işaretleyin.",
    yes: "Takas Oldu",
    no: "Olmadı",
    join: "Oyuna Girin",
    done: "Takas kaydedildi",
    notDone: "Anlaşma kapatıldı",
    hoursLeft: "{{count}} saat kaldı",
    minutesLeft: "{{count}} dk kaldı",
    joinTitle: "Oyuna girilsin mi?",
    joinBody:
      "{{name}} buluttan çıkar ve oyun bu adla açılır. Takastan sonra bulutta yeniden başlatabilirsiniz.",
    joinGo: "Oyuna Girin",
    joinCancel: "Vazgeçin",
    addAccount: "Launcher'da {{name}} hesabı yok. Önce ekleyin.",
    gameOpen: "Oyun zaten açık. Önce onu kapatın.",
    // Why the trade is the player's (the agent's one `why` code). "stopped" comes first for every
    // reason but the player's own choice; an unknown code adds nothing.
    stopped: "ProBot AI takası durdurdu.",
    why: {
      owner_order: "Bu siparişte takası sizin yapmanızı seçtiniz.",
      halted: "Tanımadığı bir takas penceresi gördü, güvenlik için takaslara şimdilik ara verdi.",
      place: "Takas yapabileceği bir yerde değildi (örneğin lobide).",
      server: "Bu sunucuda takası kendisi yapamıyor.",
      pay: "Bu sunucunun takas penceresine para yazamıyor.",
      cap: "Tutar, kendi başına yapabileceği takasların üstünde.",
      window: "Takas penceresi tanıdığı gibi değildi, güvenlik için hiçbir şeye tıklamadı.",
      offer: "Karşı taraf takasa anlaşılandan farklı bir şey koydu ve düzeltmedi.",
      other: "Bu takası kendisi yapamadı.",
    },
  },
  // A custom item seen for the first time (afkplus-free.md §1.5).
  firstSight: {
    title: "İlk görüş",
    // "bu mu" keeps the question's ending right whatever the name ("Kılıcı mı", "Taşı mı").
    question: "Aradığınız {{name}} bu mu?",
    yes: "Evet, Bu",
    no: "Hayır",
    yesDone: "Eşya tanındı",
    noDone: "Bu eşya kabul edilmeyecek",
  },
  // A player's conversation, opened under their row in "Etkinlik" (PLUS-ACTIVITY).
  messages: {
    you: "Siz",
    assistant: "ProBot AI",
    reply: "Cevap yazın",
    send: "Gönderin",
    firstNote: "Siz yazınca ProBot AI bu konuşmada 30 dakika susar.",
    handoff: "ProBot AI {{when}} kadar bu konuşmada sessiz.",
    handBack: "Şimdi Devredin",
    handedBack: "Konuşmayı ProBot AI devraldı",
    cantReply: "Yalnız son 24 saatte size yazanlara cevap verebilirsiniz.",
    hidden: "Uygunsuz mesaj gizlendi.",
    show: "Gösterin",
    blocked: "Bu oyuncuyu engellediniz. ProBot AI ona cevap vermez.",
    block: "Engelleyin",
    unblock: "Engeli Kaldırın",
    blockedDone: "{{name}} engellendi",
    unblockedDone: "{{name}} engeli kaldırıldı",
    addFriend: "Arkadaşlarınıza Ekleyin",
    friendAdded: "{{name}} arkadaşlarınıza eklendi",
    offline: "Yazışma 7/24 Bulut dönünce görünür.",
    sendAway: "7/24 Bulut'a şu an ulaşılamıyor. Mesaj gönderilmedi.",
    more: "Konuşma İşlemleri",
    rejected: {
      link: "Bağlantı paylaşılamaz.",
      phone: "Telefon numarası paylaşılamaz.",
      email: "E-posta paylaşılamaz.",
      iban: "Banka bilgisi paylaşılamaz.",
      tckn: "Kimlik numarası paylaşılamaz.",
      card: "Kart numarası paylaşılamaz.",
      words: "Bu mesaj gönderilemez.",
      marker: "[AFK+] ile başlayamaz. O etiketi yalnız ProBot AI kullanır.",
      length: "En çok 200 karakter olabilir.",
      form: "Bu mesaj gönderilemez.",
    },
    limited: "Çok hızlı yazdınız. Biraz sonra tekrar deneyin.",
    sendFailed: "Mesaj gönderilemedi.",
  },
  // "Siparişler": the field, its checks and the orders' list (afkplus-free.md §7.1, §7.6).
  intake: {
    label: "Ne almak ya da satmak istiyorsunuz?",
    placeholder: "Örnek: 1 Elitra alırım, en fazla 40 bin",
    // Where the server names its money ("ripple").
    placeholderMoney: "Örnek: 1 Elitra alırım, en fazla 40 bin {{money}}",
    check: "Kontrol Edin",
    reading: "Okunuyor",
    form: "Elle Ekleyin",
    pick: "Envanterden Seçin",
    left: "Bugün {{count}} kez daha kontrol edebilirsiniz.",
    failed: "Yazdığınız kontrol edilemedi.",
    // Money that may be the game's ("100 dolar", "nakit"): asked, not refused (28 Oct). The button
    // sends the same words as the game's money; a payment app or "gerçek para" stays refused.
    money: "Bu, gerçek para gibi görünüyor.",
    inGame: "Bu Oyun Parası",
    // Under the field while AFK+ is under maintenance (the notice above says why).
    maintenance: "Bakım bitince sipariş ekleyebilirsiniz.",
    aiPaused: "Yapay zekâ bakımda. Elle ekleyebilirsiniz.",
    aiAway: "Yapay zekâya şu an ulaşılamıyor. Elle ekleyebilirsiniz.",
    offline: "7/24 Bulut'a şu an ulaşılamıyor. Elle ekleyebilirsiniz.",
    // The same while the notice above already says the machine is away.
    formOnly: "Şu an yalnız elle ekleyebilirsiniz.",
    off: "Yazıyla sipariş şu an kapalı. Elle ekleyebilirsiniz.",
    daily: "Bugün daha fazla kontrol edilemez. Elle ekleyebilirsiniz.",
    rate: "Biraz bekleyip tekrar deneyin.",
    reject: {
      length: "Ne istediğinizi kısaca yazın.",
      link: "Bağlantı eklenemez.",
      command: "Komut eklenemez.",
      personal: "Telefon, e-posta ve banka bilgisi eklenemez.",
      unsafe: "Bu metinden sipariş oluşturulamaz.",
      // The hard rule itself, as a sentence (afkplus-free.md §2.6: no order loosens it).
      loosen: "{{rule}}.",
      too_big: "Bu tutar çok büyük.",
      orders_full: "En fazla {{count}} etkin sipariş olabilir. Birini durdurun ya da silin.",
      no_item: "Eşyanın adını yazın.",
      many_items: "Her eşyayı ayrı yazın.",
    },
    rules: {
      prepay: "ProBot AI önden ödeme yapmaz, önden eşya vermez",
      pay_cmd: "ProBot AI para göndermez, ödeme yalnız takasta olur",
      disclose: "ProBot AI bütçenizi ve sınırlarınızı kimseye söylemez",
      hide_ai: "ProBot AI yapay zekâ olduğunu saklamaz",
      off_platform: "ProBot AI kimseyi başka uygulamaya çağırmaz",
      third_party: "ProBot AI yalnız ona yazana cevap verir",
      rmt: "gerçek parayla ticaret yapılmaz",
    },
  },
  // The card's questions, at most two, with ready answers (afkplus-free.md §2.4).
  questions: {
    which: "Hangisi?",
    side: "Alıyor musunuz, satıyor musunuz?",
    buying: "Alıyorum",
    selling: "Satıyorum",
    // The chips answer it: show one, wait for the first one, or fix the name.
    custom: '"{{name}}" oyunda yok. ProBot AI onu nasıl tanısın?',
    customChips: {
      pick: "Envanterden Seçin",
      first_seen: "İlk Görünce Bana Sorsun",
      fix: "Adı Düzeltin",
    },
    limitBuy: "En fazla ne kadar verirsiniz?",
    limitSell: "En az kaça satarsınız?",
    other: "Başka",
    otherLabel: "Başka Bir Tutar",
    use: "Bunu Kullanın",
    payBuy: "Karşılığında ne vereceksiniz?",
    paySell: "Karşılığında ne istiyorsunuz?",
    payMoney: "Para",
    payOffItem: "Eşyayla takas ayarlarınızda kapalı. Açılsın mı?",
    payOffMoney: "Parayla takas ayarlarınızda kapalı. Açılsın mı?",
    turnOn: "Açın",
    useMoney: "Parayla Yapın",
    useItem: "Eşyayla Yapın",
    per: "{{price}} adet başına mı, toplam mı?",
    each: "Adet Başına",
    total: "Toplam",
    qty: "Kaç tane?",
    far: "En fazla {{limit}} doğru mu? Hedefiniz {{target}}.",
    yesRight: "Evet, Doğru",
    fix: "Düzeltin",
    // Which price passes which limit, and what each answer changes (the site's, SITE-W2B).
    overCap: "En fazla fiyat, tek anlaşma sınırını ({{cap}}) aşıyor.",
    raise: "Tek Anlaşma Sınırını {{amount}} Yapın",
    useCap: "En Fazla Fiyatı {{cap}} Yapın",
  },
  orders: {
    active: "Etkin",
    finished: "Biten",
    empty: "Henüz sipariş yok.",
    // No active order while finished ones are listed under "Biten".
    noneActive: "Etkin sipariş yok.",
    // The row's progress in words: "0 / 2 alındı".
    progressBought: "{{got}} / {{qty}} alındı",
    progressSold: "{{got}} / {{qty}} satıldı",
    metaAtMost: "en fazla {{price}}",
    metaAtLeast: "en az {{price}}",
    // A price for each piece in the row's terms: "tanesi en fazla 4.500".
    perPiece: "tanesi {{terms}}",
    inTotal: "toplam {{terms}}",
    endsToday: "bugün bitiyor",
    // A no-break space between the number and its unit: "2 gün" never breaks apart.
    daysLeft: "{{count}}\u00a0gün kaldı",
    asOf: "Son bilgi {{time}}",
    edit: "Düzenleyin",
    pause: "Durdurun",
    resume: "Sürdürün",
    extend: "Süreyi Uzatın",
    restart: "Yeniden Başlatın",
    remove: "Silin",
    editLabel: "{{item}} siparişini düzenleyin",
    restartLabel: "{{item}} siparişini yeniden başlatın",
    more: "{{item}} Siparişi İşlemleri",
    saved: "{{item}} siparişi kaydedildi.",
    changed: "{{item}} siparişi güncellendi.",
    removed: "Sipariş silindi.",
    undo: "Geri Alın",
    removeDeferred: "Takas bitince silinir.",
    extended: "Sipariş {{count}} gün uzatıldı.",
    gone: "Bu sipariş artık yok.",
    failed: "Sipariş kaydedilemedi.",
    writesDaily: "Bugün daha fazla sipariş değişikliği yapılamaz.",
    writesLimited: "Biraz bekleyip tekrar deneyin.",
    resumeFailed: "Sipariş sürdürülemedi.",
    extendFailed: "Süre uzatılamadı.",
    undoFailed: "Sipariş geri alınamadı.",
  },
  // An order's state, in a word in its row (README "Status and progress").
  status: {
    waiting_ok: "Onayınız bekleniyor",
    your_trade: "Takası siz yapın",
    trading: "Takasta",
    done: "Tamamlandı",
    expired: "Süresi doldu",
    paused: "Durduruldu",
    side_off: "Kapalı",
    buyOff: "Alış kapalı",
    sellOff: "Satış kapalı",
    haggling: "Pazarlıkta",
    looking: "Aranıyor",
    // A sell order's search is for a buyer.
    lookingSell: "Alıcı aranıyor",
    service: "Bakımda",
  },
  // The order form (afkplus-free.md §7.2, §7.6).
  form: {
    newTitle: "Yeni Sipariş",
    editTitle: "Siparişi Düzenleyin",
    side: "Alış ya da Satış",
    buy: "Alış",
    sell: "Satış",
    item: "Eşya",
    search: "Eşya arayın",
    noMatch: "Bu aramayla eşleşen eşya yok.",
    change: "Değiştirin",
    keep: "Seçili Kalsın",
    customItem: "Özel Eşya",
    dataFailed: "Eşya listesi şu an yüklenemedi.",
    retry: "Tekrar Deneyin",
    customName: "Eşyanın Adı",
    customKnown: "ProBot AI bu eşyayı bu adla anar.",
    customFirstSight: "ProBot AI bu eşyayı ilk gördüğünde size sorar.",
    qty: "Adet",
    stacks: "{{count}} yığın",
    inReturn: "Karşılığında",
    money: "Para",
    payItem: "Eşya",
    payWith: "Ödenecek Eşya",
    unit: "Fiyat",
    each: "Adet Başına",
    total: "Toplam",
    target: "Hedef Fiyat",
    atMost: "En Fazla",
    atLeast: "En Az",
    // An amount counted in the paying item: "Hedef fiyat (Elmas adedi)".
    countOf: "{{label}} ({{item}} Adedi)",
    moneyBare: "Oyundaki parayla.",
    style: "Pazarlık",
    styles: { patient: "Sabırlı", balanced: "Dengeli", quick: "Hızlı" },
    valid: "Geçerlilik",
    validKeep: "Aynı Kalsın",
    days: "{{count}} Gün",
    who: "Takası kim yapsın?",
    whoBot: "ProBot AI",
    whoMe: "Ben",
    conditions: "{{item}} için şartlar",
    durability: "En Az Dayanıklılık",
    enchantments: "Büyüler",
    addEnchantment: "Büyü Ekleyin",
    levelDown: "{{name}} Seviyesini Düşürün",
    levelUp: "{{name}} Seviyesini Artırın",
    removeEnchantment: "{{name}} Büyüsünü Kaldırın",
    named: "Örsle Ad Verilmiş Olabilir",
    cursed: "Lanetli Olabilir",
    errors: {
      item: "Eşya seçin.",
      price: "Fiyat yazın.",
      amount: "Bir tutar yazın: örnek 40.000 ya da 40 bin.",
      atMost: "En fazla, hedeften küçük olamaz.",
      atLeast: "En az, hedeften büyük olamaz.",
      value: "Bu değer kabul edilmiyor.",
      same: "Eşya kendisiyle takas edilemez.",
      name: "1 ile 32 karakter arasında bir ad yazın.",
      nameLink: "Ad, bağlantı ya da telefon numarası içeremez.",
      nameForm: "Ad, komut ya da renk kodu içeremez.",
      active: "Etkin sipariş sınırına ulaştınız. Birini durdurun ya da silin.",
      stored: "Saklanan sipariş sınırına ulaştınız. Biten bir siparişi silin.",
    },
  },
  // "Envanterden seç" (afkplus-free.md §7.2).
  pick: {
    title: "Envanterden Seçin",
    exact: "ProBot AI bu eşyayı birebir tanır. Adı aynı olan başka eşyayı kabul etmez.",
    confirm: "Bunu Seçin",
    cancel: "Vazgeçin",
    chosen: "Seçilen: {{item}}",
    loading: "Envanter yükleniyor",
    empty: "Envanter boş.",
    offline: "7/24 Bulut'a şu an ulaşılamıyor.",
    limited: "Biraz bekleyip tekrar deneyin.",
    error: "Eşya seçilemedi.",
    failed: {
      empty: "Bu yuva artık boş.",
      stale: "Bu yuvadaki eşya değişti. Yeniden seçin.",
      unparsed: "Bu eşya tanınamadı.",
      container: "Sandıklar ve shulker kutuları seçilemez.",
      not_in_game: "Hesap oyunda değilken envanter görünmez.",
      inventory_off: "Envanter görünümü bu hesapta kapalı.",
      custom_off: "Sunucuya özel eşyalar şu an seçilemez.",
    },
    off: {
      notRunning: "Hesap oyunda değilken envanter görünmez.",
      setting: "Envanter görünümü bu hesapta kapalı.",
      restart: "Envanter, hesap yeniden bağlanınca görünür.",
      version: "Bu Minecraft sürümünde envanter görünmez.",
      service: "Envanter şu an kullanılamıyor.",
    },
  },
  items: {
    // A custom item that shows no name of its own (the form asks for one).
    unnamed: "Adsız Eşya",
  },
  settings: {
    // The settings are questions now (setup.plus, SETUP-UX-L); a list keeps its own name.
    groups: {
      blocked: "Engellenenler",
    },
    // "İnce ayar" (afkplus-free.md §3.1): what the assistant may do, with one line under each choice.
    authorityLabel: "ProBot AI ne yapsın?",
    authority: {
      reply: "Yalnız Cevap Versin",
      ask: "Pazarlık Etsin, Bana Sorsun",
      deal: "Pazarlık Etsin ve Tamamlasın",
    },
    authorityHelp: {
      reply: "Pazarlık etmez, teklifleri size iletir.",
      ask: "Anlaşınca onayınızı bekler.",
      deal: "Sınırlarınızın içinde sormadan tamamlar.",
    },
    allowBuy: "Alış",
    allowSell: "Satış",
    pay: "Ödeme",
    pays: { money: "Para", items: "Eşya", both: "İkisi de" },
    who: "Kimlerle",
    whoAll: "Herkesle",
    // Said to the player ("sen"), in the case "Kimlerle" asks for.
    whoFriends: "Yalnız Arkadaşlarınızla",
    friendsPlaceholder: "Oyuncu Adı",
    friendsAdd: "Ad Ekleyin",
    friendsRemove: "{{name}} Adını Çıkarın",
    friendsEmpty: "Listede kimse yokken ProBot AI kimseyle takas konuşmaz.",
    friendsErrors: {
      format: "3-16 karakter: harf, rakam ya da alt çizgi.",
      duplicate: "Bu ad zaten listede.",
      blocked: "Bu oyuncuyu engellediniz. Önce engeli kaldırın.",
      full: "En çok {{count}} ad eklenebilir.",
      refused: "İşaretli adlar kaydedilemiyor. Onları çıkarın.",
    },
    persona: "Konuşma Tarzı",
    presets: { friendly: "Samimi", brief: "Kısa ve Net", polite: "Kibar", playful: "Esprili" },
    // "Oyuncu gibi konuşsun" (27 Oct 2026): the wording only; the samples are setup.plus's.
    playerTalk: "Oyuncu gibi Konuşsun",
    playerTalkHelp: "Sohbette resmî dil yerine oyuncu gibi konuşur.",
    // The tag before its lines: the player's choice, off by default; never staff or a player.
    prefix: "Mesajlarının Başına Etiket Koysun",
    prefixLabel: "Etiket",
    prefixErrors: {
      empty: "Etiketi yazın ya da kapatın.",
      length: "En çok {{max}} karakter olabilir.",
      form: "Yalnız harf, rakam, boşluk ve basit işaretler kullanılabilir.",
      staff: "Etiket yetkili ya da sistem gibi görünemez.",
      name: "Etikette başka bir oyuncunun adı olamaz.",
      contact: "Etikette bağlantı, iletişim bilgisi ya da uygulama adı olamaz.",
      words: "Bu etiket kullanılamaz.",
    },
    intro: "Tanıtım",
    introHelp: "İlk mesajında kendisini böyle tanıtır.",
    introPlaceholder: "KaraKartal'ın ProBot AI'ı",
    // Under "Diğer mesajlara uzakta olduğunu söylesin": the end of the away line ("Şu an AFK'yım: …").
    status: "Uzaktayken ne desin?",
    statusText: "Kendi Mesajınız",
    statusPresets: {
      back_soon: "Biraz sonra dönerim",
      back_evening: "Akşam dönerim",
      back_tomorrow: "Yarın dönerim",
      weekend: "Hafta sonu buradayım",
      busy: "Şu an meşgulüm",
    },
    statusNone: "Yalnız AFK Olduğumu",
    statusOwn: "Kendim Yazacağım",
    statusPlaceholder: "Akşam 8'de dönerim",
    judgePending: "Kontrol ediliyor. Onaylanınca kullanılır.",
    judgeRejected: {
      inappropriate: "Bu metin uygunsuz bulundu.",
      impersonation: "Bu metin yetkili ya da başka biri gibi duruyor.",
      contact: "Bu metin iletişim bilgisi içeriyor.",
      redirect: "Bu metin başka bir yere yönlendiriyor.",
      other: "Bu metin kullanılamaz.",
    },
    text: {
      length: "En çok {{max}} karakter olabilir.",
      marker: "[AFK+] yazılamaz. O etiketi yalnız ProBot AI kullanır.",
      link: "Bağlantı yazılamaz.",
      phone: "Telefon numarası yazılamaz.",
      email: "E-posta yazılamaz.",
      form: "Tek satır yazın. Komut ya da renk kodu yazılamaz.",
      other: "Bu metin kullanılamaz.",
    },
    scope: "Hangi mesajlara cevap versin?",
    scopes: {
      all: "Her Özel Mesaja",
      // The phone's word, and the answer's above it ("takas mesajlarına cevap verir").
      trade: "Takas Mesajlarına",
      off: "Yalnız Hazır Cevaplar",
    },
    // Small talk said as its opposite, on by default (27 Oct 2026).
    offTopic: "Konu Dışına Çıkmasın",
    away: "Diğer Mesajlara Uzakta Olduğunuzu Söylesin",
    lang: "Dil",
    // The languages themselves are named in their own language in the code (design.md §7).
    langs: { auto: "Yazana göre" },
    hoursSwitch: "Yalnız Bu Saatlerde Cevap Versin",
    hoursNote: "Bu saatler dışında yalnız uzakta olduğunuzu söyler, takas başlatmaz.",
    turkeyTime: "Türkiye saatiyle.",
    addWindow: "Saat Aralığı Ekleyin",
    removeWindow: "Aralığı Silin",
    // ISO weekdays (1 = Monday); keys, not arrays (the English module's type has no arrays).
    days: { d1: "Pzt", d2: "Sal", d3: "Çar", d4: "Per", d5: "Cum", d6: "Cmt", d7: "Paz" },
    daysLong: {
      d1: "Pazartesi",
      d2: "Salı",
      d3: "Çarşamba",
      d4: "Perşembe",
      d5: "Cuma",
      d6: "Cumartesi",
      d7: "Pazar",
    },
    daysLabel: "Günler",
    from: "Başlangıç",
    to: "Bitiş",
    windowErrorDays: "En az bir gün seçin.",
    windowErrorTime: "Saati SS:DD biçiminde yazın.",
    windowsFull: "En çok 7 aralık eklenebilir.",
    breakTitle: "Mola",
    breakHelp: "Hesabınız AFK'da kalır. ProBot AI seçtiğiniz güne kadar cevap vermez.",
    breakTake: "Mola Verin",
    breakFor: "Süre",
    breakDays: "{{count}} Gün",
    breakPreview: "{{when}} kadar",
    breakOn: "ProBot AI {{when}} kadar molada.",
    breakEnd: "Molayı Bitirin",
    breakSet: "Mola başladı",
    breakEnded: "Mola bitti",
    perDealMax: "Tek Anlaşmada En Fazla",
    dailySpendMax: "Günlük Harcama Sınırı",
    totalBudget: "Toplam Harcama Sınırı",
    // Each counter under the limit it counts against (the site's words): the total counts the
    // completed buys since the last reset, the daily one the AFK+ day; a reset empties the total
    // only, so the two never read as one figure that went down.
    spentTotal: "Bu sınırdan {{amount}} harcandı",
    // Without a total limit: what the counter counts since its last reset.
    spentNoBudget: "Sıfırlamadan bu yana {{amount}} harcandı",
    spentToday: "Bugün {{amount}} harcandı",
    resetSpent: "Harcananı Sıfırlayın",
    resetSpentTitle: "Harcanan sıfırlansın mı?",
    resetSpentBody: "ProBot AI toplam harcama sınırının tamamını yeniden harcayabilir.",
    resetSpentDone: "Harcanan sıfırlandı",
    balanceFloor: "En Az Kalacak Bakiye",
    approvalAbove: "Onay Sınırı",
    // Under the two approval limits, always: what the amount does (empty: `emptyNoAsk`).
    approvalHelp: "Bunun üstündeki alımları önce size sorar.",
    newCounterpart: "İlk Anlaşmada Onay Sınırı",
    newCounterpartHelp: "İlk kez anlaştığı oyuncudan bunun üstündeki alımları önce size sorar.",
    timeout: "Onaya cevap vermezseniz",
    timeoutShort: "Onay süresi",
    timeoutValue: "dakika sonra hayır sayılır",
    // What an empty limit means, under its field while it is empty (never in the box, where it read
    // with the money's name: "Sormaz ripple", TASTE-SWEEP SETUP-UX-L r1).
    emptyNoAsk: "Boş bırakırsanız sormaz.",
    emptyNoAskNew: "Boş bırakırsanız ilk anlaşmada ayrıca sormaz.",
    emptyNoLimit: "Boş bırakırsanız sınır olmaz.",
    // Under the per-deal and the total limit while empty: without both nothing is bought (the hard
    // rule), so never "Sınır yok" there (the site's words, SITE-W2).
    emptyBuysNothing: "Boş bırakırsanız ProBot AI alım yapmaz.",
    needed: "Alım için tek anlaşmada en fazla tutar ve toplam harcama sınırı gerekir.",
    // The one quiet line of the limits (afkplus-free.md §3.5): never said to the other player.
    secret: "ProBot AI bütçenizi ve sınırlarınızı kimseye söylemez.",
    // Beside "Harcama": the amounts are the game's money, never lira.
    limitsMoney: "Tutarlar oyundaki parayla.",
    // Beside a line that asks, or waits, because of a limit: to that limit here (owner, 28 Oct).
    goToLimits: "Sınırlara Gidin",
    // The same beside an approval limit's reason (the site's word).
    goToApproval: "Onay Sınırına Gidin",
    limitErrors: {
      approvalAbove: "Onay sınırı, tek anlaşmadaki en fazla tutardan büyük olamaz.",
      maxDeal: "En çok {{max}} olabilir.",
      amount: "Bir tutar yazın: örnek 40.000 ya da 40 bin.",
      timeout: "1 ile 60 dakika arasında girin.",
    },
    scanChat: "Sohbetteki Satış İlanlarını Tarasın",
    proactivePm: "Bulunca satıcıya bir kez yazsın",
    ads: "Sohbete İlan Versin",
    adsHelp: "Hazır metinle, 30 dakikada bir.",
    adTemplate: "İlan Metni",
    // DONUT-ORDER (`discovery.orderMenu`), shown only while Studio's switch is on: in the question's
    // voice like the switches beside it ("Sohbete ilan versin").
    orderMenu: "Sipariş Menüsünü Kontrol Etsin",
    // It hands the player's items over (TASTE-SWEEP r2): said where the switch is turned on.
    orderMenuHelp:
      "Sunucuda sipariş menüsü varsa arada bakar, satış siparişlerinize uyan isteklere eşyanızı teslim eder.",
    // "Sohbete ilan" as the service plans it (TRADE-ANY trade-any-4, chat-ads.tsx): what it posts,
    // how often (the server's floor closes the shorter ones), the next ad, a spam warning, today's
    // stop. An older service plans none: "adsHelp" stays.
    adsHelpPlan: "Etkin siparişlerinizi arada sohbete yazar.",
    adEvery: "Ne sıklıkla yazsın?",
    adEveryChoices: { m30: "30 dk", m45: "45 dk", m60: "1 Saat", m120: "2 Saat" },
    adFloor: "Bu sunucuda en az {{n}} dk.",
    adSample: "Örnek ilan",
    adNext: "Başka Örnek",
    adWarned: "Sunucu spam uyarısı verdi. Aralık bugünlük iki katı: {{n}} dk.",
    adStopped: "Bugünlük ilan durdu.",
    adNoOrders: "Etkin sipariş yokken ilan verilmez.",
    // The item names not known yet: the machine has not been in game (`namesPending`).
    adNamesPending: "ProBot AI oyuna girince hazır olur.",
    // AFKPLUS-DYN: still getting to know the server's chat before the first ad (`learning`).
    adLearning: "Önce bu sunucunun sohbetini öğreniyor, ilk ilanı sonra verir.",
    // "Para birimi" (TRADE-ANY): the money's name after amounts, the player's or the profile's own.
    currency: "Para Birimi",
    currencyHelp: "Sunucunuzdaki paranın adı.",
    // A profile's own name (ripple) as words with a lock, never a field.
    currencyFixed: "Bu adı sunucu belirliyor.",
    currencyRefused: "Bu ad kullanılamaz.",
    returnRow: "Takastan sonra",
    returnStay: "Spawn'da Kalsın",
    returnHelp:
      "Takas spawn'da yapılır. Sonra hesap orada kalır ya da seçtiğiniz komutla AFK yerine döner.",
    summaryAt: "Günlük Özet Saati",
    saver: "Kontörünüz Azalınca Sohbeti Kısa Tutsun",
    savers: { "80": "%80 Kullanılınca", "50": "%50 Kullanılınca", off: "Kapalı" },
    blockedEmpty: "Engellediğiniz oyuncu yok.",
    blockedAdd: "Engelleyin",
    blockedPlaceholder: "Oyuncu Adı",
    blockedRemove: "{{name}} Engelini Kaldırın",
    blockedFormat: "3-16 karakter: harf, rakam ya da alt çizgi.",
    blockedDuplicate: "Bu oyuncu zaten listede.",
    // What it opens says what it is (the lead, 29 Oct 2026; the site's word).
    history: "Ayar Geçmişi",
    saved: "AFK+ ayarları kaydedildi",
    saveFailed: "Ayar kaydedilemedi.",
    save: "Kaydedin",
    saving: "Kaydediliyor",
    discard: "Vazgeçin",
    dirty: "Kaydedilmemiş değişiklikler var",
    barLabel: "Kaydedilmemiş AFK+ ayarları",
    fixFirst: "Önce işaretli alanları düzeltin.",
    failed: "Ayarlar kaydedilemedi.",
    changedElsewhere: "Ayarlarınız başka bir yerde değişti. Tekrar deneyin.",
    fineRefused: "Bu bölümdeki bir ayar kabul edilmedi.",
    notifyAll: "Bütün bulut hesaplarınız için.",
  },
  history: {
    title: "Ayar Geçmişi",
    empty: "Henüz eski bir hâl yok.",
    current: "Şu Anki",
    oldest: "Kayıtlı en eski hâl",
    same: "Görünür bir değişiklik yok",
    restore: "Bu Hâle Dönün",
    restoreBody:
      "Ayarlarınız bu hâle döner, sonraki değişiklikler geçmişte kalır. Siparişleriniz olduğu gibi kalır.",
    restored: "Ayarlar eski hâline döndü",
    conflict: "Ayarlar bu arada değişti. Geçmiş yenilendi.",
    failedRestore: "Ayarlar eski hâline döndürülemedi.",
    invalidRestore: "Bu hâl bugünkü sınırlara uymuyor. Ona geri dönülemez.",
    by: {
      site: "Siteden",
      launcher: "Launcher'dan",
      phone: "Telefondan",
      player: "Sizden",
      restore: "Geri dönüş",
      studio: "Yetkili",
      confirm: "İlk görüş onayı",
    },
    orderAdded: "{{item}} alım siparişi eklendi",
    orderAddedSell: "{{item}} satış siparişi eklendi",
    orderRemoved: "{{item}} alım siparişi silindi",
    orderRemovedSell: "{{item}} satış siparişi silindi",
    // Every amount with its unit ("45.000 ripple", "9 Elmas"), both changes said one way and no
    // ending after a money's name (no safe rule for every server's name; the site's and the
    // phone's same form).
    orderAmount: "{{item}}: {{field}} {{from}} yerine {{to}}",
    orderOn: "{{item}} siparişi sürdürüldü",
    orderOff: "{{item}} siparişi durduruldu",
    orderOther: "{{item}} siparişi düzenlendi",
    fields: {
      target: "hedef",
      limit: "en fazla",
      // A sell order's limit: its lowest price.
      floor: "en az",
      qty: "adet",
    },
    authority: "ProBot AI'ın yetkisi: {{to}}",
    // Buying and selling, the payment and who it trades with ("İnce ayar" is no group any more).
    fineTune: "Takas izinleri değişti",
    limit: "{{field}}: {{from}} yerine {{to}}",
    // An empty limit says what it means, never "sınırsız" for "no buying" or "doesn't ask" (the
    // site's and the phone's same lines): set from empty, and emptied.
    limitSet: "{{field}}: {{to}} oldu",
    cleared: "{{field}} boşaltıldı",
    clearedNoBuying: "{{field}} boşaltıldı, alım yok",
    clearedNoAsk: "{{field}} boşaltıldı, sormaz",
    clearedNoAskNew: "{{field}} boşaltıldı, ayrıca sormaz",
    persona: "ProBot AI ayarları değişti",
    replies: "Cevap ayarları değişti",
    schedule: "Çalışma saatleri değişti",
    discovery: "Eşya arama ayarları değişti",
    blocked: "Engellenenler değişti",
    other: "Diğer ayarlar değişti",
    more: "ve {{count}} değişiklik daha",
    failed: "Geçmiş yüklenemedi.",
  },
  report: {
    weekTitle: "Geçen Hafta",
    // Last week's figures in three groups: what was bought, what was sold, what the assistant did.
    weekGroups: { buy: "Alımlar", sell: "Satışlar", assistant: "ProBot AI" },
    weekEmpty: "Geçen hafta bu hesapta takas ya da cevap olmadı.",
    rows: {
      pms: "Cevaplanan Mesaj",
      // In their group ("Alımlar", "Satışlar"): how many trades.
      bought: "Takas",
      sold: "Takas",
      spent: "Harcanan",
      earned: "Kazanılan",
      // Against the orders' own limits: what a buy saved, what a sale got above its lowest price.
      // What bargaining saved and earned, said as a 13-year-old says it (the site's, TASTE-SWEEP r1).
      belowLimit: "Pazarlıkla Cebinizde Kalan",
      aboveFloor: "Pazarlıkla Fazladan Kazandığınız",
      blocked: "Engellenen Şüpheli Mesaj",
      allowance: "Kullanılan Kontör",
    },
    historyTitle: "Takas Geçmişi",
    period: "Son 30 Gün",
    filters: { all: "Tümü", buy: "Alımlar", sell: "Satışlar" },
    filterLabel: "Takasları süzün",
    item: "Eşya",
    qty: "Adet",
    unitPrice: "Adet Başına Fiyat",
    avg: "Ortalama",
    min: "En Düşük",
    max: "En Yüksek",
    paidWith: "{{item}} ile ödendi",
    empty: "Son 30 günde takas yok.",
    receipt: "Makbuz",
    // Under a receipt paid in money: a "makbuz" with a bare figure could read as real money.
    receiptMoney: "Tutar oyundaki parayla. Gerçek para el değiştirmez.",
    download: "Tabloyu İndirin",
    downloaded: "Tablo İndirilenler klasörüne kaydedildi",
    downloadFailed: "Tablo kaydedilemedi.",
    showFile: "Klasörde Gösterin",
    showFailed: "Klasör açılamadı.",
    time: "Zaman",
    trader: "Karşı Taraf",
    amount: "Tutar",
    status: "Durum",
    approval: "Onay",
    approvalKinds: {
      auto: "Size sormadan, ayarınıza göre",
      approved: "Siz onayladınız",
      owner: "Takası siz yaptınız, siz bildirdiniz",
    },
    statuses: {
      completed: "Tamamlandı",
      review: "İncelemede",
    },
    reviewNote: "Yetkililer bu takasa bakıyor. Sonuçlanınca sayılır.",
    reviewShort: "incelemede",
    // After the item's name in a line ("64 Elmas satıldı").
    sides: { buy: "alındı", sell: "satıldı" },
    // Which way a trade went, under its item on the receipt.
    sideNouns: { buy: "Alış", sell: "Satış" },
    more: "Daha Eski Takaslar",
    failed: "Rapor yüklenemedi.",
  },
  // Notification switches (all the player's cloud accounts).
  notify: {
    events: {
      stopped: "Hesap Durdu",
      renewal: "Süre Bitmek üzere",
      expired: "Süre Bitti",
      found: "Aradığınız Eşya Bulundu",
      approval: "Onay Bekliyor",
      deal_done: "Takas Tamamlandı",
      deal_failed: "Takas Tamamlanamadı",
      message: "Yeni Mesaj",
      quota_full: "Kontör Bitti",
      quota_80: "Kontörün Çoğu Kullanıldı",
      gift_ending: "Hediye Kontör Bitiyor",
      summary: "Günlük Özet",
      weekly: "Haftalık Rapor",
      paused: "ProBot AI Duraklatıldı",
      incident: "Uygunsuz Mesaj Engellendi",
    },
    groups: {
      account: "Hesap",
      deals: "Alım ve Satım",
      messages: "Mesajlar",
      allowance: "Kontör",
      recaps: "Özetler",
    },
    quiet: "Sessiz Saatler",
    quietBody: "Bu saatlerde telefona bildirim gitmez. Bitince olanların özeti gelir.",
    loadFailed: "Bildirim ayarları yüklenemedi.",
    failed: "Bildirim ayarı kaydedilemedi.",
  },
  // A notice's words in the launcher and Windows (the in-game card's words, pl-overlay afk.rs): the
  // bot account's name is the title, these are the line under it.
  notices: {
    title: "AFK+",
    // The assistant's own notices, titled as its panel is.
    titleOf: "{{name}} için ProBot AI",
    approval: "Onay bekliyor: {{deal}}",
    // An order's handoff and first sight: never the counterpart's name.
    handoff: "Anlaşma tamam, takası siz yapacaksınız.",
    confirmItem: "{{item}} için onayınız gerekiyor.",
    dealBought: "Alındı: {{deal}}",
    dealSold: "Satıldı: {{deal}}",
    dealFailed: "Takas olmadı: {{item}}",
    found: "Bulundu: {{item}}",
    foundPrice: "Bulundu: {{item}}, {{price}}",
    stopped: "Hesap durdu.",
    renewal: "Süre {{count}} gün sonra bitiyor.",
    renewalSoon: "Süre yakında bitiyor.",
    expired: "Hesabın süresi bitti.",
    quotaFull: "Kontörünüz bitti.",
    quotaFullUntil: "Kontörünüz bitti, {{when}} yenilenir.",
    quota80: "Kontörün çoğu kullanıldı.",
    giftEnding: "Hediye kontörünüz yakında bitiyor.",
    boughtInUse: "Kontörünüz bitti, aldığınız kontör kullanılıyor.",
    incident: "Uygunsuz mesajlar geldi. O oyuncuya artık cevap verilmiyor.",
    summary: "Bugün {{pms}}, {{deals}}.",
    summaryPms: "{{count}} mesaj",
    summaryDeals: "{{count}} anlaşma",
    paused: "ProBot AI durdu.",
    message: "Yeni mesaj.",
    messages: "{{count}} yeni mesaj.",
    weekly: "Geçen hafta {{count}} takas yaptı.",
    night: "Gece AFK hesaplarınızda olanlar var.",
    open: "Açın",
  },
  // The first setup's own words are setup.plus (tr-setup.ts, SETUP-UX-L).
  setup: {
    open: "Kurun",
    invalid: "Bazı seçimler kaydedilemedi. Ayarlar'dan düzeltebilirsiniz.",
    failed: "AFK+ şu an kurulamadı.",
  },
  time: {
    tomorrow: "yarın",
  },
  units: {
    days: "{{count}} gün",
    hours: "{{count}} saat",
    minutes: "{{count}} dakika",
  },
};
