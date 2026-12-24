use pl_lang::{Lang, pick};
use serde::Serialize;

/// Error returned by every command. `message` is friendly text for the UI in the interface's
/// language (`pl_lang`: the backend's own texts are written as Turkish/English pairs); `code` and
/// `details` are only for the "copy details" action (never shown as visible text).
#[derive(Debug, Clone, Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct CmdError {
    pub code: String,
    pub message: String,
    pub details: String,
    /// A finer category than `code` for usage data only (DL-CAUSE: `AG.http5xx.libraries`,
    /// `BULUNAMADI.loader-installer`), closed words; never sent to the page.
    #[serde(skip)]
    pub usage: Option<String>,
}

impl CmdError {
    /// The disk cannot hold what is being downloaded or written: the command bar offers "Yer aç"
    /// (Settings → Veri, the cleanup) instead of copying the details.
    pub const DISK_FULL: &str = "DISK-DOLU";

    pub fn new(
        code: impl Into<String>,
        message: impl Into<String>,
        details: impl Into<String>,
    ) -> Self {
        Self {
            code: code.into(),
            message: message.into(),
            details: details.into(),
            usage: None,
        }
    }

    /// The failure's category for usage data: [`CmdError::usage`] when it has one, else `code`.
    pub fn usage_category(&self) -> &str {
        self.usage.as_deref().unwrap_or(&self.code)
    }

    pub fn internal(details: impl std::fmt::Display) -> Self {
        Self::new(
            "GENEL",
            pick(
                "Beklenmeyen bir sorun oluştu. Tekrar deneyin. Sürerse ayrıntıları destek ekibine gönderin.",
                "Something unexpected went wrong. Try again. If it keeps happening, send the details to support.",
            ),
            details.to_string(),
        )
    }

    /// The disk filled up during a download or an install. Usage data tells it from the check
    /// before a download ([`Self::disk_short`]), which stops in time (CRASH-2220).
    pub fn disk_full(details: impl Into<String>) -> Self {
        let mut error = Self::new(
            Self::DISK_FULL,
            pick(
                "Diskte yer kalmadı. Biraz yer açıp tekrar deneyin.",
                "The disk is full. Free up some space and try again.",
            ),
            details,
        );
        error.usage = Some(format!("{}.write", Self::DISK_FULL));
        error
    }

    /// Before a launch downloads anything: the disk cannot hold it (`needed` with the margin).
    /// "yer yok" keeps a no-break space: split on a toast's lines, "Diskte yeterli yer" read
    /// as its opposite (SMALL12).
    pub fn disk_short(needed: u64, free: u64, details: impl Into<String>) -> Self {
        let lang = Lang::current();
        let (needed, free) = (toast_size(needed, lang), toast_size(free, lang));
        Self::new(
            Self::DISK_FULL,
            lang.pick(
                format!("Diskte yeterli yer\u{a0}yok. Oyun için {needed} gerekiyor, {free} boş."),
                format!(
                    "There isn't enough space on the disk. The game needs {needed}, but only {free} is free."
                ),
            ),
            details,
        )
    }

    /// Before a mod, a modpack or a mod center change downloads or unpacks anything: the disk
    /// cannot hold it (`needed` with the launch's margin; `pl_mc::Error::NoRoom`).
    /// SURUM-YOK: Mojang's list and the disk do not have the version (Mojang's list was asked
    /// again first). The Minecraft version is named when the id is one (`1.20.1`), never a mod
    /// loader's profile id.
    pub fn version_missing(id: &str, details: impl Into<String>) -> Self {
        let message = if is_minecraft_version(id) {
            pick(
                format!("Minecraft {id} bulunamadı. Kurulumun sürümünü değiştirip tekrar deneyin."),
                format!(
                    "Minecraft {id} wasn't found. Pick another version for the instance and try again."
                ),
            )
        } else {
            pick(
                "Bu Minecraft sürümü bulunamadı. Kurulumun sürümünü değiştirip tekrar deneyin.",
                "This Minecraft version wasn't found. Pick another version for the instance and try again.",
            )
            .to_owned()
        };
        Self::new("SURUM-YOK", message, details)
    }

    /// The code of [`Self::path_letters`].
    pub const PATH_LETTERS: &str = "YOL-HARF";

    /// AG-KOPTU: the network was there (a server answered a moment before) when a download or a
    /// request failed on the way (NET-HEAL): the connection broke or a server did not answer.
    /// What came is kept; the launch's toast offers "Devam Et" (the same launch again).
    pub const CONNECTION_DROPPED: &str = "AG-KOPTU";

    /// [`Self::CONNECTION_DROPPED`] for a failure that is not a [`pl_mc::Error`] (the pack's files).
    pub fn connection_dropped(details: impl Into<String>) -> Self {
        Self::new(
            Self::CONNECTION_DROPPED,
            connection_dropped_message(),
            details,
        )
    }

    /// AG-SUNUCU: the internet works (a server answered just now) but a server the launch needed
    /// did not (NET-OFFLINE): Mojang's, the mod loader's, Modrinth or ours, out of reach on its own
    /// (down for a while, kept away by a filter, a VPN or an antivirus). The launch's toast offers
    /// "Tekrar Deneyin"; the same failure again soon brings the troubleshooter.
    pub const SERVICE_UNREACHABLE: &str = "AG-SUNUCU";

    /// PAKET-AG: the Projects pack (its index, manifest or files) could not be downloaded for a
    /// network failure. While the internet works it becomes [`Self::SERVICE_UNREACHABLE`]
    /// (UPD-RETRY: it used to send the player to check a connection that worked).
    pub const PACK_OFFLINE: &str = "PAKET-AG";

    /// A launch's AG-YOK (or the pack's [`Self::PACK_OFFLINE`]) while the internet works:
    /// [`Self::SERVICE_UNREACHABLE`], naming whose server it was (`loader`: the instance's, for its
    /// server's name). Usage data keeps the closed words of the AG-YOK or PAKET-AG
    /// (`AG-SUNUCU.dns.mojang`, `AG-SUNUCU.offline.version`, `AG-SUNUCU.timeout.projects`).
    pub fn service_unreachable(self, loader: pl_mc::loaders::LoaderKind) -> Self {
        let detail = self
            .usage
            .as_deref()
            .and_then(|usage| {
                usage
                    .strip_prefix("AG-YOK.")
                    .or_else(|| usage.strip_prefix("PAKET-AG."))
            })
            .unwrap_or("unknown")
            .to_owned();
        let message = service_message(pl_mc::Service::of_detail(&detail), loader, Lang::current());
        Self {
            code: Self::SERVICE_UNREACHABLE.to_owned(),
            message,
            details: self.details,
            usage: Some(format!("{}.{detail}", Self::SERVICE_UNREACHABLE)),
        }
    }

    /// YOL-HARF: the data folder's path has a letter Java cannot read on this computer, so the game
    /// cannot run from it (CRASH-DIAG). OYNA's toast offers "Veri Klasörünü Taşı" with a place of
    /// English letters picked; a folder `PROJECTS_LAUNCHER_DATA_DIR` pins cannot move from the
    /// launcher and keeps the longer text.
    pub fn path_letters(details: impl Into<String>) -> Self {
        let message = if crate::commands::data::pinned_by_environment() {
            pick(
                "Java, veri klasörünün yolundaki bazı harfleri (ş, ğ gibi) bu bilgisayarda okuyamıyor. Ayarlar'daki Veri ve Depolama bölümünden veri klasörünü yolunda yalnız İngilizce harfler olan bir yere taşıyın (örneğin C:\\Projects), sonra tekrar deneyin.",
                "Java can't read some letters (such as ş or ğ) in the data folder's path on this computer. In Settings, under Data and Storage, move the data folder to a place whose path has only English letters (for example C:\\Projects), then try again.",
            )
        } else {
            pick(
                "Java bu bilgisayarda veri klasörünün yolundaki bazı harfleri (ş, ğ gibi) okuyamıyor, klasörü başka bir yere taşıyın.",
                "Java can't read some letters (such as ş or ğ) in the data folder's path on this computer, so move the folder.",
            )
        };
        Self::new(Self::PATH_LETTERS, message, details)
    }

    pub fn no_room(needed: u64, free: u64, details: impl Into<String>) -> Self {
        let lang = Lang::current();
        let (needed, free) = (toast_size(needed, lang), toast_size(free, lang));
        Self::new(
            Self::DISK_FULL,
            lang.pick(
                format!("Diskte yeterli yer\u{a0}yok. Bunun için {needed} gerekiyor, {free} boş."),
                format!(
                    "There isn't enough space on the disk. This needs {needed}, but only {free} is free."
                ),
            ),
            details,
        )
    }
}

/// The line of [`CmdError::CONNECTION_DROPPED`]: what happened and that what came is kept (the
/// launch's toast drops the closing "Tekrar deneyin." beside its "Devam Et").
fn connection_dropped_message() -> &'static str {
    pick(
        "Bağlantı yarıda koptu ya da sunucu yanıt vermedi. İnen dosyalar saklandı. Tekrar deneyin.",
        "The connection dropped or a server didn't answer. What came is kept. Try again.",
    )
}

/// The line of [`CmdError::SERVICE_UNREACHABLE`]: whose server is out of reach, that the internet
/// itself works, and to try again (the launch's toast drops that last sentence beside its button).
fn service_message(
    service: pl_mc::Service,
    loader: pl_mc::loaders::LoaderKind,
    lang: Lang,
) -> String {
    use pl_mc::Service;
    use pl_mc::loaders::LoaderKind;
    let (tr, en) = match service {
        Service::Mojang => ("Minecraft'ın sunucularına", "Minecraft's servers"),
        Service::Loader => match loader {
            LoaderKind::Fabric => ("Fabric'in sunucusuna", "Fabric's server"),
            LoaderKind::Quilt => ("Quilt'in sunucusuna", "Quilt's server"),
            LoaderKind::Forge => ("Forge'un sunucusuna", "Forge's server"),
            LoaderKind::NeoForge => ("NeoForge'un sunucusuna", "NeoForge's server"),
            LoaderKind::Vanilla => ("Mod yükleyicinin sunucusuna", "The mod loader's server"),
        },
        Service::Modrinth => ("Modrinth'e", "Modrinth"),
        Service::Projects => ("Projects sunucularına", "Projects' servers"),
        Service::Other => ("Bir indirme sunucusuna", "A download server"),
    };
    lang.pick(
        format!("{tr} şu an ulaşılamıyor, internetiniz çalışıyor. Tekrar deneyin."),
        format!("{en} can't be reached right now, though your internet works. Try again."),
    )
}

/// A Minecraft version as players know it (`1.20.1`, `26.3`, `24w14a`, `1.21-pre1`), not a mod
/// loader's profile id.
fn is_minecraft_version(id: &str) -> bool {
    (3..=24).contains(&id.len())
        && id.starts_with(|c: char| c.is_ascii_digit())
        && id
            .chars()
            .all(|c| c.is_ascii_digit() || c.is_ascii_lowercase() || c == '.' || c == '-')
        && !["forge", "fabric", "quilt", "loader", "optifine"]
            .iter()
            .any(|loader| id.contains(loader))
}

/// "1,2 GB" with a no-break space: a figure and its unit stay on one line of the toast.
fn toast_size(bytes: u64, lang: Lang) -> String {
    pl_mc::install::space::format_size(bytes, lang).replace(' ', &char::from(0xA0_u8).to_string())
}

impl From<pl_auth::AuthError> for CmdError {
    fn from(error: pl_auth::AuthError) -> Self {
        Self::new(
            error.code(),
            error.user_message(Lang::current()),
            error.details(),
        )
    }
}

impl From<pl_content::Error> for CmdError {
    fn from(error: pl_content::Error) -> Self {
        if error.is_offline() {
            Self::new(
                "ICERIK-AG",
                pick(
                    "Haberlere ulaşılamadı. İnternet bağlantınızı kontrol edin.",
                    "Couldn't reach the news. Check your internet connection.",
                ),
                error.to_string(),
            )
        } else {
            Self::new(
                "ICERIK",
                pick("Haberler yüklenemedi.", "The news couldn't be loaded."),
                error.to_string(),
            )
        }
    }
}

impl From<pl_mc::Error> for CmdError {
    fn from(error: pl_mc::Error) -> Self {
        use pl_mc::Error as E;
        let details = error.to_string();
        let (code, message) = match &error {
            _ if error.is_cancelled() => ("IPTAL", pick("İşlem iptal edildi.", "Cancelled.")),
            E::NoRoom(short) => return Self::no_room(short.needed, short.free, details),
            _ if error.is_disk_full() => return Self::disk_full(details),
            // A server answered a moment ago (NET-HEAL): the connection broke or a server did not
            // answer, the internet is there. What came stays, so a new try goes on from it.
            _ if error.is_offline() && error.reached_network() => {
                (Self::CONNECTION_DROPPED, connection_dropped_message())
            }
            _ if error.is_offline() => (
                "AG-YOK",
                pick(
                    "İnternete bağlanılamadı ve gereken oyun dosyaları bilgisayarınızda yok. Bağlantınızı kontrol edip tekrar deneyin.",
                    "Couldn't connect to the internet, and the game files it needs aren't on your computer. Check your connection and try again.",
                ),
            ),
            E::VersionNotFound(id) => return Self::version_missing(id, details),
            // A path outside the data folder (the launcher checks that one before a launch).
            E::UnreadablePath(_) => (
                "YOL-HARF",
                pick(
                    "Java bu bilgisayarda bir klasör yolundaki bazı harfleri (ş, ğ gibi) okuyamıyor. O klasörü yalnız İngilizce harfli bir yere taşıyın.",
                    "Java can't read some letters (such as ş or ğ) in a folder's path on this computer. Move that folder to a place with only English letters.",
                ),
            ),
            E::Java(_) => (
                "JAVA",
                pick(
                    "Bu sürüm için uygun Java hazırlanamadı. Kurulum ayarlarından Java'yı Otomatik'e alın.",
                    "Couldn't get the right Java ready for this version. Set Java to Automatic in the instance settings.",
                ),
            ),
            E::Net(_) => (
                "AG",
                pick(
                    "İndirme sırasında bağlantı sorunu oldu. Tekrar deneyin.",
                    "The connection dropped during the download. Try again.",
                ),
            ),
            E::Io { .. } => (
                "DISK",
                pick(
                    "Dosyalara yazılamadı. Diskte yer olduğundan ve antivirüsün engellemediğinden emin olun.",
                    "Couldn't write the files. Make sure there's space on the disk and your antivirus isn't blocking it.",
                ),
            ),
            E::Process(_) => (
                "SUREC",
                pick(
                    "Oyun başlatılamadı. Tekrar deneyin.",
                    "The game couldn't start. Try again.",
                ),
            ),
            E::NotFound(_) => (
                "BULUNAMADI",
                pick(
                    "Gereken bir dosya bulunamadı. Tekrar deneyin.",
                    "A file it needs is missing. Try again.",
                ),
            ),
            _ => (
                "OYUN",
                pick(
                    "Oyun hazırlanırken bir sorun oluştu. Tekrar deneyin.",
                    "Something went wrong while getting the game ready. Try again.",
                ),
            ),
        };
        let mut out = Self::new(code, message, details);
        // The finer closed-word cause (DL-CAUSE); for the two connection codes too (NET-HEAL), so
        // usage data tells a computer without internet from a line that broke, and where.
        if matches!(
            code,
            "AG" | "BULUNAMADI" | "AG-YOK" | Self::CONNECTION_DROPPED
        ) {
            out.usage = error
                .usage_detail()
                .map(|detail| format!("{code}.{detail}"));
        }
        out
    }
}

/// "28 Ekim" / "28 October" (with the year when it is not this one), on this computer's clock.
pub(crate) fn day_month(unix: i64, lang: Lang) -> String {
    const TR: [&str; 12] = [
        "Ocak", "Şubat", "Mart", "Nisan", "Mayıs", "Haziran", "Temmuz", "Ağustos", "Eylül", "Ekim",
        "Kasım", "Aralık",
    ];
    const EN: [&str; 12] = [
        "January",
        "February",
        "March",
        "April",
        "May",
        "June",
        "July",
        "August",
        "September",
        "October",
        "November",
        "December",
    ];
    let zone = jiff::tz::TimeZone::system();
    let Ok(at) = jiff::Timestamp::from_second(unix) else {
        return String::new();
    };
    let date = at.to_zoned(zone.clone()).date();
    let month = usize::try_from(date.month() - 1).unwrap_or(0).min(11);
    let this_year = jiff::Timestamp::now().to_zoned(zone).year();
    let name = lang.pick(TR[month], EN[month]);
    if date.year() == this_year {
        format!("{} {name}", date.day())
    } else {
        format!("{} {name} {}", date.day(), date.year())
    }
}

/// When a new account's limit lifts: "3 gün sonra açılır." / "It opens in 3 days.".
fn opens_in(until: Option<i64>, lang: Lang) -> String {
    let Some(until) = until else {
        return String::new();
    };
    let left = until - jiff::Timestamp::now().as_second();
    if left <= 3_600 {
        return lang.pick("Birazdan açılır.", "It opens soon.").to_owned();
    }
    if left < 86_400 {
        let hours = (left + 3_599) / 3_600;
        return lang.pick(
            format!("{hours} saat sonra açılır."),
            if hours == 1 {
                "It opens in an hour.".to_owned()
            } else {
                format!("It opens in {hours} hours.")
            },
        );
    }
    let days = (left + 86_399) / 86_400;
    lang.pick(
        format!("{days} gün sonra açılır."),
        if days == 1 {
            "It opens tomorrow.".to_owned()
        } else {
            format!("It opens in {days} days.")
        },
    )
}

/// Friends service failures that carry their own details (a date, a limit): the sentence is made
/// here; None for the plain ones.
fn social_special(error: &pl_social::SocialError) -> Option<(&'static str, String)> {
    use pl_social::{ChatRejection, LimitedKey, SocialError as E};
    let lang = Lang::current();
    Some(match error {
        E::Restricted { until: Some(until) } => (
            "SOSYAL-KISITLI",
            lang.pick(
                format!(
                    "Hesabınız {} tarihine kadar kısıtlandı.",
                    day_month(*until, lang)
                ),
                format!(
                    "Your account is restricted until {}.",
                    day_month(*until, lang)
                ),
            ),
        ),
        E::Restricted { until: None } => (
            "SOSYAL-KISITLI",
            lang.pick(
                "Hesabınız kalıcı olarak kısıtlandı.",
                "Your account is restricted for good.",
            )
            .to_owned(),
        ),
        E::SignupsClosed { .. } => (
            "SOSYAL-YENI-HESAP",
            lang.pick(
                "Şu an yeni hesap açılamıyor. Yarın tekrar deneyin.",
                "No new accounts can be made right now. Try again tomorrow.",
            )
            .to_owned(),
        ),
        E::TextLocked { until } => (
            "SOSYAL-EKIP-KILIT",
            match until {
                Some(until) => lang.pick(
                    format!(
                        "Ekibin adı ve sloganı {} tarihine kadar değiştirilemez.",
                        day_month(*until, lang)
                    ),
                    format!(
                        "The crew's name and motto can't change until {}.",
                        day_month(*until, lang)
                    ),
                ),
                None => lang
                    .pick(
                        "Ekibin adı ve sloganı şu an değiştirilemez.",
                        "The crew's name and motto can't change right now.",
                    )
                    .to_owned(),
            },
        ),
        E::Limited {
            item,
            until,
            reason,
            ..
        } => {
            let (tr, en, daily) = match item {
                LimitedKey::CrewFound => (
                    "Discord hesabınız yeni olduğu için ekip kuramazsınız.",
                    "Your Discord account is new, so you can't found a crew yet.",
                    false,
                ),
                LimitedKey::CrewInvites => (
                    "Discord hesabınız yeni olduğu için bugün daha fazla ekip daveti gönderemezsiniz.",
                    "Your Discord account is new, so you can't send more crew invites today.",
                    true,
                ),
                LimitedKey::CodeLookups => (
                    "Discord hesabınız yeni olduğu için bugün daha fazla kod deneyemezsiniz.",
                    "Your Discord account is new, so you can't try more codes today.",
                    true,
                ),
                LimitedKey::SettingsBackup => (
                    "Discord hesabınız yeni olduğu için ayar yedeği şimdilik kapalı.",
                    "Your Discord account is new, so the settings backup is off for now.",
                    false,
                ),
                LimitedKey::ChatMessages => (
                    "Discord hesabınız yeni olduğu için bugünlük mesaj sınırına ulaştınız.",
                    "Your Discord account is new, so you've reached today's message limit.",
                    true,
                ),
                LimitedKey::CrewLink => (
                    "Discord hesabınız yeni olduğu için davet bağlantısı oluşturamazsınız.",
                    "Your Discord account is new, so you can't make an invite link yet.",
                    false,
                ),
                LimitedKey::CrewPlans => (
                    "Discord hesabınız yeni olduğu için plan yapamazsınız.",
                    "Your Discord account is new, so you can't make plans yet.",
                    false,
                ),
                LimitedKey::ChatLinks => (
                    "Discord hesabınız yeni olduğu için sohbette bağlantı gönderemezsiniz.",
                    "Your Discord account is new, so you can't send links in chat yet.",
                    false,
                ),
                LimitedKey::ChatStickers => (
                    "Discord hesabınız yeni olduğu için bugün daha fazla çıkartma gönderemezsiniz.",
                    "Your Discord account is new, so you can't send more stickers today.",
                    true,
                ),
                LimitedKey::ChatReactions => (
                    "Discord hesabınız yeni olduğu için bugün daha fazla tepki veremezsiniz.",
                    "Your Discord account is new, so you can't react more today.",
                    true,
                ),
                LimitedKey::SkinChange => (
                    "Discord hesabınız yeni olduğu için Projects skininizi değiştiremezsiniz.",
                    "Your Discord account is new, so you can't change your Projects skin yet.",
                    false,
                ),
                // SOC-NOTE.
                LimitedKey::StatusNote => (
                    "Discord hesabınız yeni olduğu için şimdilik not ekleyemezsiniz.",
                    "Your Discord account is new, so you can't add a note yet.",
                    false,
                ),
                LimitedKey::Other => (
                    "Discord hesabınız yeni olduğu için bu şimdilik yapılamıyor.",
                    "Your Discord account is new, so this can't be done yet.",
                    false,
                ),
            };
            // SOC-ID: an account that is new itself (opened with Microsoft) hears about its own age.
            let sentence = if *reason == pl_social::LimitedReason::Account {
                lang.pick(
                    tr.replacen("Discord hesabınız", "Hesabınız", 1),
                    en.replacen("Your Discord account", "Your account", 1),
                )
            } else {
                lang.pick(tr, en).to_owned()
            };
            // A daily cap opens tomorrow; the rest when the account is old enough.
            let when = if daily {
                String::new()
            } else {
                opens_in(*until, lang)
            };
            (
                "SOSYAL-SINIRLI",
                if when.is_empty() {
                    sentence
                } else {
                    format!("{sentence} {when}")
                },
            )
        }
        E::ChatRejected { reason, rule } => (
            "SOSYAL-SOHBET-METIN",
            match reason {
                // CHAT2: the link rule says why, in the service's own words for it.
                ChatRejection::Link => {
                    use pl_social::LinkRule as R;
                    match rule {
                        None => lang.pick("Bağlantı gönderilemez.", "Links can't be sent."),
                        Some(R::Off) => {
                            lang.pick("Bağlantılar şu an kapalı.", "Links are off right now.")
                        }
                        Some(R::Form) => {
                            lang.pick("Bağlantı gönderilemez.", "Links can't be sent.")
                        }
                        Some(R::Count) => lang.pick(
                            "Bir mesajda en çok 3 bağlantı olabilir.",
                            "A message can have up to 3 links.",
                        ),
                        Some(R::Http) => lang.pick(
                            "Yalnız https bağlantıları gönderilebilir.",
                            "Only https links can be sent.",
                        ),
                        Some(R::Long) => {
                            lang.pick("Bu bağlantı çok uzun.", "This link is too long.")
                        }
                        Some(R::Shortener) => lang.pick(
                            "Kısaltılmış bağlantılar gönderilemez.",
                            "Shortened links can't be sent.",
                        ),
                        Some(R::Lookalike) => lang.pick(
                            "Bu bağlantı sahte bir siteye benziyor.",
                            "This link looks like a fake site.",
                        ),
                        Some(R::File) => lang.pick(
                            "Dosya bağlantıları gönderilemez.",
                            "File links can't be sent.",
                        ),
                        Some(R::Invite) => lang.pick(
                            "Discord davetleri şu an gönderilemez.",
                            "Discord invites can't be sent right now.",
                        ),
                        Some(
                            R::Credentials
                            | R::Ip
                            | R::Port
                            | R::Grabber
                            | R::Adult
                            | R::Scam
                            | R::Blocked
                            | R::Other,
                        ) => lang.pick("Bu bağlantı gönderilemez.", "This link can't be sent."),
                    }
                }
                ChatRejection::Phone => lang.pick(
                    "Telefon numarası gönderilemez.",
                    "Phone numbers can't be sent.",
                ),
                ChatRejection::Words => {
                    lang.pick("Bu mesaj gönderilemez.", "This message can't be sent.")
                }
            }
            .to_owned(),
        ),
        E::ChatMuted { .. } => (
            "SOSYAL-SOHBET-SUSTURMA",
            lang.pick(
                "Şu an mesaj gönderemezsiniz.",
                "You can't send messages right now.",
            )
            .to_owned(),
        ),
        // BAN-TYPES: a voice chat ban (voice chat's own words say its end).
        E::VoiceMuted { .. } => (
            "SOSYAL-SES-KISITLAMA",
            lang.pick(
                "Sesli sohbet kullanmanız kısıtlandı.",
                "Your voice chat is restricted.",
            )
            .to_owned(),
        ),
        // A status note (SOC-NOTE): chat's reasons, or its form.
        E::NoteRejected { reason } => (
            "SOSYAL-DURUM-NOT",
            match reason {
                Some(ChatRejection::Link) => {
                    lang.pick("Notta bağlantı olamaz.", "A note can't have a link.")
                }
                Some(ChatRejection::Phone) => lang.pick(
                    "Notta telefon numarası olamaz.",
                    "A note can't have a phone number.",
                ),
                Some(ChatRejection::Words) => {
                    lang.pick("Bu not yazılamaz.", "This note can't be used.")
                }
                None => lang.pick(
                    "Not tek satır ve en çok 40 karakter olabilir.",
                    "A note is one line of up to 40 characters.",
                ),
            }
            .to_owned(),
        ),
        // SOC-NOTE: the day's notes (10) and pin changes (30).
        E::RateLimited {
            item: Some(pl_social::ChatQuota::StatusNote),
            ..
        } => (
            "SOSYAL-DURUM-NOT-SINIR",
            lang.pick(
                "Bugün daha fazla not ekleyemezsiniz. Yarın yine deneyin.",
                "You can't add more notes today. Try again tomorrow.",
            )
            .to_owned(),
        ),
        E::RateLimited {
            item: Some(pl_social::ChatQuota::Pins),
            ..
        } => (
            "SOSYAL-SABIT-SINIR",
            lang.pick(
                "Bugün daha fazla mesaj sabitleyemezsiniz. Yarın yine deneyin.",
                "You can't pin more messages today. Try again tomorrow.",
            )
            .to_owned(),
        ),
        // A crew plan's note (FIX2): chat's reasons, or its form.
        E::PlanNoteRejected { reason } => (
            "SOSYAL-PLAN-NOT",
            match reason {
                Some(ChatRejection::Link) => {
                    lang.pick("Notta bağlantı olamaz.", "A note can't have a link.")
                }
                Some(ChatRejection::Phone) => lang.pick(
                    "Notta telefon numarası olamaz.",
                    "A note can't have a phone number.",
                ),
                Some(ChatRejection::Words) => {
                    lang.pick("Bu not yazılamaz.", "This note can't be used.")
                }
                None => lang.pick(
                    "Not tek satır ve en çok 80 karakter olabilir.",
                    "A note is one line of up to 80 characters.",
                ),
            }
            .to_owned(),
        ),
        _ => return None,
    })
}

impl From<pl_social::SocialError> for CmdError {
    /// Friends service failures: a short sentence; the code stays in the details.
    fn from(error: pl_social::SocialError) -> Self {
        use pl_social::{ErrorCode as C, SocialError as E};
        let details = error.to_string();
        if let Some((code, message)) = social_special(&error) {
            return Self::new(code, message, details);
        }
        let unavailable = pick(
            "Arkadaş listenize şu an ulaşılamıyor. Biraz sonra tekrar deneyin.",
            "Can't reach your friends list right now. Try again in a bit.",
        );
        let (code, message) = match &error {
            E::Unauthorized => (
                "SOSYAL-OTURUM",
                pick(
                    "Oturumunuz sona erdi. Yeniden giriş yapın.",
                    "Your session ended. Sign in again.",
                ),
            ),
            E::RateLimited { .. } => (
                "SOSYAL-SINIR",
                pick(
                    "Bunu çok sık denediniz. Biraz sonra tekrar deneyin.",
                    "You tried that too often. Try again in a bit.",
                ),
            ),
            E::Unavailable { .. } | E::Network(_) => ("SOSYAL-YOK", unavailable),
            E::SettingsConflict { .. } => (
                "SOSYAL-YEDEK",
                pick(
                    "Ayarlarınız başka bir bilgisayarda değişti. Tekrar deneyin.",
                    "Your settings changed on another computer. Try again.",
                ),
            ),
            E::InvalidInput("not a friend code") => (
                "SOSYAL-KOD",
                pick("Bu bir arkadaşlık kodu değil.", "That's not a friend code."),
            ),
            E::InvalidInput("not a team code") => (
                "SOSYAL-TAKIM-KOD",
                pick("Bu bir ekip kodu değil.", "That's not a crew code."),
            ),
            E::InvalidInput("not in a team") => (
                "SOSYAL-TAKIM-YOK",
                pick(
                    "Artık bir ekipte değilsiniz.",
                    "You're not in a crew anymore.",
                ),
            ),
            E::InvalidInput("not a crew link") => (
                "SOSYAL-EKIP-BAGLANTI-GECERSIZ",
                pick(
                    "Bu bir ekip davet bağlantısı değil.",
                    "That's not a crew invite link.",
                ),
            ),
            E::InvalidInput("crew links" | "join requests" | "crew plans") => (
                "SOSYAL-EKIP-YENI",
                pick(
                    "Bu şu an kullanılamıyor. Biraz sonra tekrar deneyin.",
                    "This isn't available right now. Try again in a bit.",
                ),
            ),
            E::InvalidInput("plan time") => (
                "SOSYAL-PLAN-SAAT",
                pick("Bu saat seçilemez.", "That time can't be picked."),
            ),
            E::InvalidInput("friend categories") => (
                "SOSYAL-KATEGORI",
                pick(
                    "Kategoriler kaydedilemedi.",
                    "Couldn't save your categories.",
                ),
            ),
            E::InvalidInput("chat off") => (
                "SOSYAL-SOHBET-KAPALI",
                pick("Sohbet şu an kapalı.", "Chat is off right now."),
            ),
            E::InvalidInput("chat not allowed") => (
                "SOSYAL-SOHBET-YOK",
                pick(
                    "Buraya artık mesaj gönderemezsiniz.",
                    "You can't send messages here anymore.",
                ),
            ),
            E::InvalidInput("chat text") => (
                "SOSYAL-SOHBET-METIN",
                pick(
                    "Mesaj en çok 300 karakter olabilir.",
                    "A message has up to 300 characters.",
                ),
            ),
            E::InvalidInput("chat message") => (
                "SOSYAL-SOHBET-MESAJ",
                pick("Bu mesaj artık yok.", "This message is gone."),
            ),
            E::InvalidInput("plan gone") => (
                "SOSYAL-PLAN-YOK",
                pick("Bu plan artık yok.", "This plan is gone."),
            ),
            E::InvalidInput("plan notes" | "crewmate requests") => (
                "SOSYAL-EKIP-YENI",
                pick(
                    "Bu şu an kullanılamıyor. Biraz sonra tekrar deneyin.",
                    "This isn't available right now. Try again in a bit.",
                ),
            ),
            E::InvalidInput("not a crewmate") => (
                "SOSYAL-EKIP-ARKADAS",
                pick(
                    "Bu oyuncuya şu an istek gönderilemiyor.",
                    "You can't send this player a request right now.",
                ),
            ),
            E::InvalidInput(_) | E::Protocol(_) => (
                "SOSYAL",
                pick(
                    "Bir sorun oluştu. Biraz sonra tekrar deneyin.",
                    "Something went wrong. Try again in a bit.",
                ),
            ),
            // The identity screens word it themselves (IdentityFailure::Taken, the merge card).
            E::IdentityTaken { .. } => (
                "SOSYAL-HESAP-BAGLI",
                pick(
                    "Bu hesap başka bir Projects hesabına bağlı.",
                    "This account is linked to another Projects account.",
                ),
            ),
            // Said by `social_special` above, with their details.
            E::Restricted { .. }
            | E::Limited { .. }
            | E::SignupsClosed { .. }
            | E::TextLocked { .. }
            | E::ChatRejected { .. }
            | E::ChatMuted { .. }
            | E::VoiceMuted { .. }
            | E::PlanNoteRejected { .. }
            | E::NoteRejected { .. } => (
                "SOSYAL",
                pick(
                    "Bir sorun oluştu. Biraz sonra tekrar deneyin.",
                    "Something went wrong. Try again in a bit.",
                ),
            ),
            E::Refused { code, .. } => match code {
                C::InvalidCode | C::BadRequest => (
                    "SOSYAL-KOD",
                    pick("Bu bir arkadaşlık kodu değil.", "That's not a friend code."),
                ),
                C::CodeNotFound | C::UserNotFound => (
                    "SOSYAL-KOD-YOK",
                    pick("Bu koda ait kimse bulunamadı.", "Nobody has this code."),
                ),
                C::SelfTarget => (
                    "SOSYAL-KENDIN",
                    pick("Bu sizin kodunuz.", "That's your own code."),
                ),
                C::AlreadyFriends => (
                    "SOSYAL-ZATEN",
                    pick("Zaten arkadaşsınız.", "You're already friends."),
                ),
                C::AlreadyRequested => (
                    "SOSYAL-ISTEK-VAR",
                    pick(
                        "İsteğiniz zaten gönderildi.",
                        "Your request is already sent.",
                    ),
                ),
                C::Blocked => (
                    "SOSYAL-ENGEL",
                    pick(
                        "Bu kişiyi engellemişsiniz. Önce engeli kaldırın.",
                        "You've blocked this person. Unblock them first.",
                    ),
                ),
                C::LimitFriends => (
                    "SOSYAL-LISTE-DOLU",
                    pick("Arkadaş listeniz dolu.", "Your friends list is full."),
                ),
                C::LimitFriendsTarget => (
                    "SOSYAL-LISTE-DOLU",
                    pick(
                        "Bu kişinin arkadaş listesi dolu.",
                        "This person's friends list is full.",
                    ),
                ),
                C::LimitOutgoingRequests => (
                    "SOSYAL-ISTEK-SINIR",
                    pick(
                        "Bekleyen çok isteğiniz var. Bazıları yanıtlanınca tekrar deneyin.",
                        "You have too many pending requests. Try again once some are answered.",
                    ),
                ),
                C::LimitIncomingRequests => (
                    "SOSYAL-ISTEK-SINIR",
                    pick(
                        "Bu kişinin bekleyen çok isteği var. Biraz sonra tekrar deneyin.",
                        "This person has too many pending requests. Try again in a bit.",
                    ),
                ),
                C::RequestNotFound => (
                    "SOSYAL-ISTEK-YOK",
                    pick(
                        "Bu istek artık geçerli değil.",
                        "This request isn't valid anymore.",
                    ),
                ),
                C::FriendNotFound => (
                    "SOSYAL-ARKADAS-YOK",
                    pick(
                        "Bu kişi artık arkadaş listenizde değil.",
                        "This person isn't on your friends list anymore.",
                    ),
                ),
                C::SessionNotFound => (
                    "SOSYAL-OTURUM-YOK",
                    pick(
                        "Bu oturum zaten kapanmış.",
                        "This session is already closed.",
                    ),
                ),
                C::InvalidGroups => (
                    "SOSYAL-KATEGORI",
                    pick(
                        "Kategoriler kaydedilemedi.",
                        "Couldn't save your categories.",
                    ),
                ),
                C::InvalidTeamName => (
                    "SOSYAL-TAKIM-AD",
                    pick(
                        "Ekip adı 3 ile 24 karakter arasında olmalı: harf, rakam ve boşluk.",
                        "A crew name has 3 to 24 letters, digits or spaces.",
                    ),
                ),
                C::InvalidTeamMotto => (
                    "SOSYAL-TAKIM-SLOGAN",
                    pick(
                        "Slogan en fazla 40 karakter olabilir: harf, rakam, boşluk ve ' & ! _ - , ?",
                        "A motto has up to 40 letters, digits, spaces and ' & ! _ - , ?",
                    ),
                ),
                C::TeamMottoRejected => (
                    "SOSYAL-TAKIM-SLOGAN",
                    pick(
                        "Bu slogan kullanılamaz. Başka bir tane yazın.",
                        "That motto can't be used. Try another one.",
                    ),
                ),
                C::TeamNotPermitted => (
                    "SOSYAL-TAKIM-IZIN",
                    pick(
                        "Bunu yapma izniniz yok.",
                        "You don't have permission to do that.",
                    ),
                ),
                C::LimitTeamModerators => (
                    "SOSYAL-TAKIM-MODERATOR",
                    pick(
                        "Ekipte en çok 4 moderatör olabilir.",
                        "A crew can have up to 4 moderators.",
                    ),
                ),
                C::CallActive => (
                    "SOSYAL-CAGRI-VAR",
                    pick(
                        "Ekibinizde açık bir çağrı var.",
                        "Your crew already has a call on.",
                    ),
                ),
                C::CallNotFound => (
                    "SOSYAL-CAGRI-YOK",
                    pick("Bu çağrı bitti.", "This call has ended."),
                ),
                C::CallNeedsServer => (
                    "SOSYAL-CAGRI-SUNUCU",
                    pick(
                        "Ekibinizi çağırmak için çok oyunculu bir sunucuda olmalısınız.",
                        "Join a multiplayer server to call your crew.",
                    ),
                ),
                C::CallServerHidden => (
                    "SOSYAL-CAGRI-ADRES",
                    pick(
                        "Ekibinizi buraya çağırmak için sunucunun adresini göstermelisiniz.",
                        "To call your crew here, show this server's address.",
                    ),
                ),
                C::LimitCrews => (
                    "SOSYAL-EKIP-SINIR",
                    pick(
                        "Daha fazla ekipte olamazsınız.",
                        "You can't be in any more crews.",
                    ),
                ),
                C::CrewsChanged => (
                    "SOSYAL-EKIP-SIRA",
                    pick(
                        "Ekipleriniz bu arada değişti. Sırayı tekrar deneyin.",
                        "Your crews changed meanwhile. Try the order again.",
                    ),
                ),
                C::TargetNotFound => (
                    "SOSYAL-RAPOR-YOK",
                    pick(
                        "Bu artık raporlanamıyor.",
                        "This can't be reported anymore.",
                    ),
                ),
                C::LimitBlocks => (
                    "SOSYAL-ENGEL-SINIR",
                    pick(
                        "En çok 1.000 kişiyi engelleyebilirsiniz.",
                        "You can block up to 1,000 people.",
                    ),
                ),
                C::ChatOff => (
                    "SOSYAL-SOHBET-KAPALI",
                    pick("Sohbet şu an kapalı.", "Chat is off right now."),
                ),
                // SOC-NOTE.
                C::NoteOff => (
                    "SOSYAL-DURUM-NOT-KAPALI",
                    pick("Notlar şu an kapalı.", "Notes are off right now."),
                ),
                C::PinsOff => (
                    "SOSYAL-SABIT-KAPALI",
                    pick("Mesaj sabitleme şu an kapalı.", "Pinning is off right now."),
                ),
                C::PinsFull => (
                    "SOSYAL-SABIT-DOLU",
                    pick(
                        "En çok 3 mesaj sabitlenebilir.",
                        "Up to 3 messages can be pinned.",
                    ),
                ),
                C::MessageNotFound => (
                    "SOSYAL-SOHBET-MESAJ",
                    pick("Bu mesaj artık yok.", "This message is gone."),
                ),
                C::ChatNotPermitted => (
                    "SOSYAL-SOHBET-IZIN",
                    pick(
                        "Bu mesajda bunu yapamazsınız.",
                        "You can't do that with this message.",
                    ),
                ),
                C::ChatTooOld => (
                    "SOSYAL-SOHBET-SURE",
                    pick(
                        "Bu mesajın süresi doldu.",
                        "It's too late for this message.",
                    ),
                ),
                C::InvalidTeamTag => (
                    "SOSYAL-TAKIM-ETIKET",
                    pick(
                        "Etiket 2 ile 4 harf ya da rakam olmalı.",
                        "A tag has 2 to 4 letters or digits.",
                    ),
                ),
                C::TeamNameRejected => (
                    "SOSYAL-TAKIM-AD",
                    pick(
                        "Bu ad kullanılamaz. Başka bir tane seçin.",
                        "That name can't be used. Pick another one.",
                    ),
                ),
                C::TeamNotFound => (
                    "SOSYAL-TAKIM-YOK",
                    pick("Bu koda ait bir ekip yok.", "No crew has this code."),
                ),
                C::TeamInviteNotFound => (
                    "SOSYAL-TAKIM-DAVET-YOK",
                    pick(
                        "Bu davet artık geçerli değil.",
                        "This invite isn't valid anymore.",
                    ),
                ),
                C::MemberNotFound => (
                    "SOSYAL-TAKIM-UYE-YOK",
                    pick(
                        "Bu oyuncu artık ekipte değil.",
                        "This player isn't in the crew anymore.",
                    ),
                ),
                C::AlreadyInTeam => (
                    "SOSYAL-TAKIM-VAR",
                    pick(
                        "Zaten bir ekiptesiniz. Önce ondan ayrılın.",
                        "You're already in a crew. Leave it first.",
                    ),
                ),
                C::AlreadyMember => (
                    "SOSYAL-TAKIM-UYE",
                    pick(
                        "Bu oyuncu zaten ekipte.",
                        "This player is already in the crew.",
                    ),
                ),
                C::TeamFounderOnly => (
                    "SOSYAL-TAKIM-KURUCU",
                    pick(
                        "Bunu yalnız ekibin lideri yapabilir.",
                        "Only the crew's leader can do that.",
                    ),
                ),
                C::FounderMustTransfer => (
                    "SOSYAL-TAKIM-DEVRET",
                    pick(
                        "Ayrılmadan önce liderliği başka bir üyeye devredin.",
                        "Hand the leader role to another member before you leave.",
                    ),
                ),
                C::BlockedMember => (
                    "SOSYAL-TAKIM-ENGEL",
                    pick(
                        "Bu ekipte engellediğiniz biri var.",
                        "You've blocked someone in this crew.",
                    ),
                ),
                C::LimitTeamMembers => {
                    ("SOSYAL-TAKIM-DOLU", pick("Ekip dolu.", "The crew is full."))
                }
                C::LimitTeamInvites => (
                    "SOSYAL-TAKIM-DAVET-SINIR",
                    pick(
                        "Ekibin bekleyen çok daveti var. Biraz sonra tekrar deneyin.",
                        "The crew has too many invites waiting. Try again later.",
                    ),
                ),
                C::TeamApprovalRequired => (
                    "SOSYAL-EKIP-ONAY",
                    pick(
                        "Bu ekibe liderler onaylayınca katılınır.",
                        "This crew's leaders approve newcomers.",
                    ),
                ),
                C::TeamRequestNotFound => (
                    "SOSYAL-EKIP-ISTEK-YOK",
                    pick(
                        "Bu istek artık geçerli değil.",
                        "This request isn't valid anymore.",
                    ),
                ),
                C::LimitTeamRequests => (
                    "SOSYAL-EKIP-ISTEK-DOLU",
                    pick(
                        "Bu ekibin bekleyen çok isteği var. Biraz sonra tekrar deneyin.",
                        "This crew has too many requests waiting. Try again later.",
                    ),
                ),
                C::LimitOutgoingTeamRequests => (
                    "SOSYAL-EKIP-ISTEK-SINIR",
                    pick(
                        "Bekleyen 3 isteğiniz var. Önce birini geri çekin.",
                        "You have 3 requests waiting. Withdraw one first.",
                    ),
                ),
                C::PlanTime => (
                    "SOSYAL-PLAN-SAAT",
                    pick(
                        "Bu saat seçilemez. Önümüzdeki 7 günden bir saat seçin.",
                        "That time can't be picked. Pick one in the next 7 days.",
                    ),
                ),
                C::LimitTeamPlans => (
                    "SOSYAL-PLAN-DOLU",
                    pick(
                        "Ekipte en çok 3 plan olabilir.",
                        "A crew can have up to 3 plans.",
                    ),
                ),
                C::PlanExists => (
                    "SOSYAL-PLAN-VAR",
                    pick(
                        "Bu saatte zaten bir plan var.",
                        "There's a plan at that time already.",
                    ),
                ),
                C::PlanNotFound => (
                    "SOSYAL-PLAN-YOK",
                    pick("Bu plan artık yok.", "This plan is gone."),
                ),
                C::Unauthorized => (
                    "SOSYAL-OTURUM",
                    pick(
                        "Oturumunuz sona erdi. Yeniden giriş yapın.",
                        "Your session ended. Sign in again.",
                    ),
                ),
                C::RateLimited => (
                    "SOSYAL-SINIR",
                    pick(
                        "Bunu çok sık denediniz. Biraz sonra tekrar deneyin.",
                        "You tried that too often. Try again in a bit.",
                    ),
                ),
                C::Unavailable => (
                    "SOSYAL-YOK",
                    pick(
                        "Bu şu an yapılamıyor. Biraz sonra tekrar deneyin.",
                        "That can't be done right now. Try again in a bit.",
                    ),
                ),
                // SOC-ID: SKIN1 and 7/24 Bulut, for an account not opened with Discord.
                C::DiscordRequired => (
                    "SOSYAL-DISCORD",
                    pick(
                        "Bu özellik şimdilik yalnız Discord ile açılmış hesaplarda var.",
                        "For now this is only for accounts opened with Discord.",
                    ),
                ),
                C::ProviderOff => (
                    "SOSYAL-GIRIS-KAPALI",
                    pick(
                        "Şu an bu yolla giriş yapılamıyor. Başka bir yolla deneyin.",
                        "You can't sign in this way right now. Try another way.",
                    ),
                ),
                _ => (
                    "SOSYAL",
                    pick(
                        "Bir sorun oluştu. Biraz sonra tekrar deneyin.",
                        "Something went wrong. Try again in a bit.",
                    ),
                ),
            },
        };
        Self::new(code, message, details)
    }
}

pub type CmdResult<T> = Result<T, CmdError>;
