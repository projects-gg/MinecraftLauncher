// SOC-ID: the ways into the friends account (Discord and Microsoft), "Bağlı hesaplar" and the
// profile name of a new account. Short, the phone's words; a sentence of explanation only where a step
// cannot be undone (a password typed on the wrong page, what goes with Discord).
export const trIdentity = {
  providers: {
    discord: "Discord",
    microsoft: "Microsoft",
  },
  consent: {
    body: "Discord ya da Microsoft hesabınızla giriş yaparsınız. Arkadaşlarınız sizin adınızı, profil fotoğrafınızı ve ne oynadığınızı görür. E-postanız ve şifreniz bize gelmez.",
    microsoft: "Microsoft ile Giriş Yapın",
    /** Over Microsoft while it signs in only the accounts it is linked to. */
    linkedWay: "Microsoft hesabınızı bağladıysanız",
    /** Home's invitation once Microsoft opens accounts too (no brand). */
    signIn: "Giriş Yapın",
    waitingMicrosoft: "Tarayıcıda Microsoft'a giriş yapın",
    waitingMicrosoftNote: "Giriş yapınca burada devam edersiniz.",
    waitingMicrosoftHint:
      'Giriş yaptıysanız tarayıcıdaki "Projects Launcher\'a Dön" düğmesine basın.',
    password: "Şifrenizi yalnız Microsoft'un kendi sayfasında girin.",
    notLinked:
      "Bu Microsoft hesabı henüz bağlı değil. Önce Discord ile giriş yapın, sonra Arkadaş ayarları'ndan bağlayın.",
    providerOff: "Şu an Microsoft ile giriş yapılamıyor. Başka bir yolla deneyin.",
  },
  name: {
    title: "Arkadaşlarınız sizi hangi adla görsün?",
    label: "Adınız",
    rules: "3–16 karakter: harf, rakam, boşluk ya da alt çizgi (_)",
    save: "Devam Edin",
    close: "Şimdi Değil",
    invalid: "Adınız 3–16 karakter olmalı: harf, rakam, boşluk ya da alt çizgi (_).",
    rejected: "Bu ad kullanılamıyor.",
    tooMany: "Adınızı bugün daha fazla değiştiremezsiniz.",
    providerOff: "Şu an adınızı değiştiremezsiniz.",
    offline: "Şu an kaydedilemedi. Biraz sonra tekrar deneyin.",
    failed: "Ad kaydedilemedi. Tekrar deneyin.",
    saved: "Adınız kaydedildi.",
  },
  settings: {
    name: "Profil Adı",
    change: "Değiştirin",
    save: "Kaydedin",
    cancel: "Vazgeçin",
    linked: "Bağlı Hesaplar",
    linkedOn: "{{date}} bağlandı",
    remove: "Kaldırın",
    link: {
      discord: "Discord Hesabınızı Bağlayın",
      microsoft: "Microsoft Hesabınızı Bağlayın",
    },
    /** A session's line: "Son kullanım dün, Microsoft ile girildi". */
    viaMicrosoft: "Microsoft ile girildi",
  },
  remove: {
    title: "{{provider}} bağlantısı kaldırılsın mı?",
    /**
     * What goes with Discord, however the account was opened (MS-REST: the skin needs a linked
     * Discord; AFK-MS: 7/24 Bulut needs none).
     */
    discord: "Discord fotoğrafınız, Projects skininiz ve forumdaki ekip etiketiniz de kalkar.",
    confirm: "Kaldırın",
    cancel: "Vazgeçin",
  },
  waiting: {
    microsoft: "Tarayıcıda Microsoft'a giriş yapın",
    microsoftNote: "Giriş yapınca burada devam edersiniz.",
    discord: "Tarayıcıda Discord'u onaylayın",
    discordNote: "Onaylayınca burada devam edersiniz.",
    password: "Şifrenizi yalnız Microsoft'un kendi sayfasında girin.",
    reopen: "Tarayıcıyı Yeniden Açın",
    cancel: "Vazgeçin",
  },
  done: {
    linked: "{{provider}} bağlandı.",
    removed: "{{provider}} bağlantısı kaldırıldı.",
  },
  /** HESAP-KURTARMA: the merge card under "Bağlı Hesaplar" when the way in is on another account. */
  merge: {
    lead: "Bu {{provider}} hesabı başka bir Projects hesabına bağlı:",
    created: "{{date}} açıldı",
    lastSeen: "En son {{date}} kullanıldı",
    /** Its ways in, as a list: "Discord ve Microsoft ile giriliyor". */
    ways: "{{ways}} ile giriliyor",
    bringsTitle: "Bu Hesaba Taşınanlar",
    brings: {
      way: "{{provider}} ile giriş",
      friends_one: "{{count}} arkadaş",
      friends_other: "{{count}} arkadaş",
      crews_one: "{{count}} ekip",
      crews_other: "{{count}} ekip",
      badges_one: "{{count}} rozet",
      badges_other: "{{count}} rozet",
      minecraft: "Minecraft bağlantısı ve Projects skini",
    },
    merge: "Hesapları Birleştirin",
    cancel: "Vazgeçin",
    ok: "Tamam",
    confirm: {
      title: "Hesaplar birleştirilsin mi?",
      body: "{{name}} hesabı kapanır, arkadaşları ve ekipleri bu hesaba geçer. O hesabın mesajları silinir ve bu geri alınamaz.",
      merge: "Hesapları Birleştirin",
      cancel: "Vazgeçin",
    },
    why: {
      otherWays:
        "Bu hesaba {{other}} ile de giriliyor. Birleştirmek için önce o hesaptan {{provider}} bağlantısını kaldırın:",
      otherWaysAny:
        "Bu hesaba başka bir yolla da giriliyor. Birleştirmek için önce o hesaptan {{provider}} bağlantısını kaldırın:",
      step1: "O hesaba {{other}} ile giriş yapın.",
      step1Any: "O hesaba diğer giriş yoluyla girin.",
      step2: "Bağlı Hesaplar'dan {{provider}} bağlantısını kaldırın.",
      step3: "Bu hesaba dönüp {{provider}} hesabınızı yeniden bağlayın.",
      otherWaysHelp: "O hesaba giremiyorsanız destek kanalına yazın.",
      restricted:
        "O hesap askıya alınmış ya da yasaklanmış. Hesapları yalnız yetkililer birleştirebilir. Destek kanalına yazın.",
      protected:
        "Hesaplardan biri yetkili hesabı. Bunları yalnız sunucu sahibi birleştirebilir. Destek kanalına yazın.",
      other: "Bu hesapları yalnız yetkililer birleştirebilir. Destek kanalına yazın.",
    },
    done: "Hesaplar birleştirildi. {{provider}} artık bu hesaba bağlı.",
    errors: {
      stale:
        "Bu arada hesaplardan birinde bir şey değişti. {{provider}} hesabınızı yeniden bağlamayı deneyin.",
      tooMany: "Çok fazla denediniz. Biraz sonra tekrar deneyin.",
      offline: "Şu an bağlanılamıyor. Biraz sonra tekrar deneyin.",
      failed: "Hesaplar birleştirilemedi. Biraz sonra tekrar deneyin.",
    },
  },
  errors: {
    providerOff: "Şu an {{provider}} hesabı bağlanamıyor.",
    exists: "Hesabınıza zaten bir {{provider}} hesabı bağlı.",
    notFound: "Bu hesap artık bağlı değil.",
    last: "Son bağlı hesabınızı kaldıramazsınız.",
    taken: "Bu {{provider}} hesabı başka bir Projects hesabına bağlı.",
    proofFailed: "Bağlı hesaplarınızdan biriyle giriş yapın.",
    unavailable: "Bu {{provider}} hesabı şu an bağlanamıyor.",
    expired: "Tamamlanamadı. Tekrar deneyin.",
    tooMany: "Bugün daha fazla değişiklik yapamazsınız.",
    offline: "Şu an bağlanılamıyor. Biraz sonra tekrar deneyin.",
    failed: "Bir sorun oluştu. Biraz sonra tekrar deneyin.",
  },
  notice: {
    linkedTitle: "Hesabınıza {{provider}} bağlandı",
    /** "Diğer cihazlardan çıkış yap" is the sessions' own button (one name per action). */
    linked: "Siz yapmadıysanız kaldırın ve diğer cihazlardan çıkış yapın.",
    removedTitle: "Hesabınızdan {{provider}} bağlantısı kaldırıldı",
    removed: "Siz yapmadıysanız diğer cihazlardan çıkış yapın.",
    open: "Bağlı Hesaplara Bakın",
    ok: "Tamam",
  },
  /** A limited account that is new itself (opened with Microsoft): its own words. */
  limited: {
    title: "Hesabınız yeni olduğu için {{date}} tarihine kadar:",
    crewFound: "Hesabınız yeni olduğu için ekip kuramazsınız. {{when}}",
    backup: "Hesabınız yeni olduğu için ayar yedeği {{date}} tarihine kadar kapalı.",
    link: "Hesabınız yeni olduğu için davet bağlantısı oluşturamazsınız. {{when}}",
    plans: "Hesabınız yeni olduğu için plan yapamazsınız. {{when}}",
    links: "Hesabınız yeni olduğu için bağlantı gönderemezsiniz. {{when}}",
  },
};
