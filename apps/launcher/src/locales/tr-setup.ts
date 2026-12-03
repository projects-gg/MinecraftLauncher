// The 7/24 Bulut settings as questions (SETUP-UX, SETUP-UX-L, 28 Oct 2026): the first setup asks
// one question a step, afterwards the same questions sit in one quiet list, each with its answer in
// plain words and "Değiştir". The questions, their order and their answers are afk.projects.gg's
// (its tr-setup.ts, QA-FIX-L), so the site and the launcher ask the same thing the same way; the
// fields under them keep their own words (tr-afkplus.ts `afkPlus.settings`, tr-cloud-afk.ts
// `cloudAfk.settings`). Sentences are put together in features/afk/cloud/setup/answers.ts; a
// fragment that starts with a comma or a space follows another one there. Root key `setup`.
export const trSetup = {
  change: "Değiştirin",
  // An open question folds with this (the site's word: "Kapat" read as closing the panel).
  close: "Gizleyin",
  advanced: "Gelişmiş",
  // The list's last row before the launcher's own "Bildirimler": what no question holds.
  other: "Diğer Ayarlar",
  unsaved: "Kaydedilmemiş değişiklik var",
  marked: "Düzeltilecek alan var",
  chatCaption: "Sohbette böyle görünür",
  pmCaption: "Özel mesajda böyle görünür",
  later: "Daha Sonra",
  back: "Geri",
  next: "Devam",
  count: "{{step}} / {{total}}",
  questionsLabel: "Ayar Soruları",
  stepsLabel: "Kurulum adımları",

  plus: {
    title: "ProBot AI'ı Kurun",
    railFoot: "Başlatana kadar kimseye yazmaz.",
    start: "Başlatın",
    starting: "Başlatılıyor",
    started: "ProBot AI çalışmaya başladı",
    changeLater: "Hepsini sonra Ayarlar'dan değiştirebilirsiniz.",
    resume: "Kuruluma Devam Edin",
    // Under the title: where it works, in one line (the old first step's place).
    where: "{{server}} sunucusunda konuşur ve anlaşır.",
    // The talk preview: another player sells what the first buy order buys (an elytra without
    // one), ProBot AI offers in the chosen tone, never past one deal's limit. A gamer tag.
    previewPlayer: "Kuzgun_21",
    chatThem: "elytra satıyorum",
    chatSell: "{{item}} satıyorum",
    // The offer as it writes it: {{amount}} "32.000" in full words, "32k" like a player; {{amountDat}}
    // with its ending ("32.000'e", "32k'ya").
    samples: {
      friendly: "Merhaba, {{amount}} olur mu?",
      brief: "{{amount}}?",
      polite: "Merhaba, {{amount}} sizin için uygun olur mu?",
      playful: "Selam, {{amountDat}} el sıkışalım mı?",
    },
    samplesPlayer: {
      friendly: "slm knk, {{amount}} olur mu",
      brief: "{{amount}}?",
      polite: "merhaba, {{amount}} olur mu?",
      playful: "{{amountDat}} anlaşalım mı xd",
    },
    questions: {
      orders: "Ne alıp satsın?",
      money: "Ne kadar harcayabilsin?",
      act: "ProBot AI ne yapsın?",
      chat: "Sohbette ne yapsın?",
      talk: "Nasıl konuşsun?",
      who: "Kimlere cevap versin?",
      time: "Ne zaman çalışsın?",
      // The launcher's own last row (the phone and this computer get the notices).
      notify: "Bildirimler",
    },
    ledes: {
      orders: "Kendi sözlerinizle yazın, ProBot AI siparişe çevirir.",
      money: "Yalnız oyundaki parayla harcar, bu sınırları asla aşmaz.",
      chat: "İsterseniz etkin siparişlerinizi genel sohbette duyurur.",
      talk: "Özel mesajlara bu tarzda cevap verir. Sorulursa yapay zekâ olduğunu söyler.",
    },
    // "Limits or no buying" is one choice, said the positive way (the phone's switch, TASTE-SWEEP
    // SETUP-UX-L r1): off, the amounts wait quietly and typing one turns it back on.
    buy: "Alım Yapsın",
    buyHelp: "Kapalıyken aradığınızı bulunca yalnız haber verir.",
    required: 'İki tutarı da yazın ya da "Alım yapsın"ı kapatın.',
    // Under the total limit, always (the site's and the phone's words); in Ayarlar the reset sits
    // right under it, so the line stops at what happens.
    totalHelp: "Bütün alımların toplamı. Dolunca alım durur, Ayarlar'dan sıfırlarsınız.",
    totalHelpSettings: "Bütün alımların toplamı. Dolunca alım durur.",
    // Over the tone in Ayarlar: the setup says it in its fifth step's lede.
    saysAi: "Sorulursa yapay zekâ olduğunu söyler.",
    // How far the limits go with the first buy order's item, in the game's slots.
    fits: "Bu sınırlarla",
    fitDeal: "Tek anlaşmada {{count}} {{item}}",
    fitTotal: "Toplamda {{count}} {{item}}",
    fitWhole: "Siparişin tamamı tek anlaşmaya sığar: {{count}} {{item}}",
    fitTotalWhole: "Toplamda siparişin tamamı: {{count}} {{item}}",
    fitAt: "Tanesi {{price}} olursa.",
    // The meter under the money answer.
    spentOfTotal: "Toplam sınırdan {{amount}} harcandı",
    sellOnly: "Satış için harcama gerekmez",
    noOrders: "Sipariş yok",
    active: "Etkin",
    // Under "Alış" and "Satış" in "ProBot AI ne yapsın?".
    sidesHelp: { buy: "Kapatırsanız hiçbir şey almaz.", sell: "Kapatırsanız hiçbir şey satmaz." },
    // "Sohbette ne yapsın?": on means it scans the chat and writes to a seller once (both on by
    // default, said, not hidden); off keeps the scan and stops the writing.
    writeSellers: "Aradığınız Eşya Satılığa Çıkınca Satıcıya Bir Kez Yazsın",
    // The answers under each question.
    answers: {
      orders: "{{count}} sipariş: {{names}}",
      money: "Tek anlaşmada {{perDeal}}, toplam {{total}}",
      noBuying: "Alım yapmaz, aradığınızı bulunca haber verir.",
      reply: "Pazarlık etmez, teklifleri size iletir.",
      ask: "Pazarlık eder, anlaşınca size sorar.",
      deal: "Sınırlarının içinde sormadan tamamlar.",
      dealAsks: "{{amount}} üstü alımlarda önce size sorar.",
      // Both sides are the default: said only when one is off.
      buyOnly: "Yalnız alır.",
      sellOnly: "Yalnız satar.",
      neither: "Alış ve satış kapalı.",
      // {{every}}: "saatte", "2 saatte", "45 dakikada" (`everyHour`, `everyHours`, `everyMinutes`).
      ads: "{{every}} bir ilan verir",
      noAds: "İlan vermez",
      // An older service (no interval): the ads are on, nothing more to say.
      adsPlain: "İlan verir",
      adsStopped: "Bugün ilan vermez",
      writes: ", aradığınız eşya satılığa çıkınca satıcıya bir kez yazar.",
      scans: ", satış ilanlarını tarar.",
      noScan: ".",
      // After the chat's sentence while "Sipariş menüsünü kontrol etsin" is on (DONUT-ORDER).
      menu: " Sipariş menüsünü de kontrol eder.",
      tone: "{{preset}}, oyuncu gibi",
      whoAll: "Herkesin her özel mesajına cevap verir",
      whoAllFriends: "Arkadaşlarınızın her özel mesajına cevap verir",
      whoTrade: "Herkesin takas mesajlarına cevap verir",
      whoTradeFriends: "Arkadaşlarınızın takas mesajlarına cevap verir",
      whoOff: "Yalnız hazır cevaplar verir",
      away: ", başka mesajlara uzakta olduğunu söyler.",
      noAway: ".",
      blocked: " {{count}} oyuncuyu engellediniz.",
      always: "Her zaman",
      hours: "Yalnız seçtiğiniz saatlerde",
      // {{when}} comes with its ending ("30 Ekim'e").
      onBreak: "{{when}} kadar molada",
      more: "Kontör tasarrufu, günlük özet",
      moreNoSaver: "Günlük özet",
      notifyOn: "Hepsi açık",
      notifySome: "{{count}} bildirim kapalı",
      notifyQuiet: ", sessiz saatler açık",
    },
    // What each question's "Gelişmiş" holds, said while it is folded.
    adv: {
      money: "Günlük sınır, en az kalacak bakiye",
      moneyCurrency: "Günlük sınır, en az kalacak bakiye, para birimi",
      act: "Ödeme, onay bekleme süresi",
      actNoPay: "Onay bekleme süresi",
      // The setup's third step folds the two rare ones (TASTE-SWEEP SETUP-UX-L r1).
      actSetup: "Takastan sonra",
      actSetupDeal: "İlk anlaşmada onay sınırı, takastan sonra",
      chat: "Satış ilanlarını tarama",
      // After `chat` while the ad's text can be chosen (ads on, more than one in the profile).
      chatText: ", ilan metni",
      talk: "Tanıtım yazısı, mesaj etiketi, dil, konu sınırı",
    },
    ads: {
      note: "Sunucu spam saymasın diye her ilanı biraz farklı yazar, uyarı gelirse daha seyrek ilan verir.",
      everyHour: "saatte",
      everyHours: "{{n}} saatte",
      everyMinutes: "{{n}} dakikada",
    },
  },

  account: {
    title: "Hesabınızı Hazırlayın",
    finish: "Kuruluma Devam Edin",
    done: "Bitirin",
    // Under "Bitir" while the account runs: saving reconnects it.
    reconnects: "Kaydedince hesap yeniden bağlanır.",
    questions: {
      server: "Nereye girsin?",
      login: "Nasıl giriş yapsın?",
      join: "Girince ne yapsın?",
      replies: "Biri yazınca ne desin?",
    },
    ledes: {
      server: "Hesabınız bu sunucuya girer ve orada AFK kalır.",
      login: "Sunucu şifre soruyorsa giriş komutunu yazın. Bu bilgisayarda şifrelenip gönderilir.",
      join: "Girişten sonra sırayla yazar.",
      replies: "Sohbette bir söz geçince hesabınız yanıt verir.",
    },
    answers: {
      server: "{{host}}, sürüm {{version}}",
      versionAuto: "otomatik",
      login: "Girişte {{text}} yazar",
      // Two or more rows: never one.
      loginMany: "Girişte {{n}} gizli komut yazar",
      noLogin: "Giriş komutu yok",
      join: "{{delay}} sn sonra {{text}} yazar",
      joinMany: "{{n}} komut yazar: {{text}} ve diğerleri",
      noJoin: "Bir şey yazmaz",
      replies: "{{count}} kural: {{words}}",
      noReplies: "Yanıt vermez",
      // The launcher's "Diğer ayarlar" (the name you play with is under the replies' "Gelişmiş").
      more: "AFK engelleme, tekrarlanan komutlar, konsol dili, oyuncu adı",
    },
    // Under "Yalnız bana yanıt versin" while the name it listens to is not written yet.
    ownerFirst: "Önce Gelişmiş'te oynadığınız hesabın adını yazın.",
    loginAdd: "Giriş Komutu Ekleyin",
    // In an empty login row: what such a command looks like.
    loginPlaceholder: "/login şifreniz",
    loginEmpty: "Sunucu şifre sormuyorsa boş bırakabilirsiniz.",
    repeatTitle: "Tekrarlanan Komutlar",
    behaviourTitle: "Davranış",
    // Two ready-made rules: the replies players set up most.
    ready: "Hazır Kurallar",
    templates: {
      away: {
        title: 'Biri "selam" yazınca uzakta olduğunu söylesin',
        reply: 'Yanıtı: "Merhaba, şu an klavye başında değilim."',
        match: "selam",
        text: "Merhaba, şu an klavye başında değilim.",
      },
      login: {
        title: 'Sunucu "giriş yap" deyince şifrenizi yazsın',
        reply: "Yanıtı: giriş komutunuz, gizli",
        match: "giriş yap",
      },
    },
    add: "Ekleyin",
    added: "Eklendi",
    chatThem: "selam",
  },
};
