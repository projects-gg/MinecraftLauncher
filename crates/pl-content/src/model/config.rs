use jiff::Timestamp;
use serde::{Deserialize, Serialize};

use super::{
    Cta, FeedOverride, MediaRef, NewsFeedConfig, SeasonCalendar, SubServer, check_schema,
    default_true, is_valid_minecraft_version,
};
use crate::error::Result;

/// Highest `LauncherConfig.schema` this build understands.
pub const LAUNCHER_CONFIG_SCHEMA: u32 = 1;

/// The Minecraft version this launcher recommends while the signed config names none (or an
/// invalid one): see [`LauncherConfig::recommended_minecraft`]. Studio shows it as the default of
/// its setting. Change it only together with the release notes of a launcher version.
pub const DEFAULT_RECOMMENDED_MINECRAFT_VERSION: &str = "26.1.2";

/// `config/launcher.<sha256>.json`: home screen, banners, servers, links, Discord templates,
/// feature flags and the minimum launcher version. Every field is optional.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase", default)]
pub struct LauncherConfig {
    pub schema: u32,
    /// Launchers older than this must update before playing (lock screen + auto install).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub min_launcher_version: Option<semver::Version>,
    pub maintenance: Maintenance,
    pub banners: Vec<Banner>,
    pub hero: Hero,
    pub theme: Theme,
    pub events: Vec<EventCountdown>,
    pub servers: Vec<ServerEntry>,
    pub links: Links,
    pub discord: DiscordConfig,
    pub features: Features,
    /// Pack id suggested for new installs.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub recommended_pack: Option<String>,
    /// The Minecraft version launchers recommend ("Önerilen" in their version lists, preselected
    /// for new custom instances); read it through [`Self::recommended_minecraft`]. Written only
    /// when set, so configs without it keep their exact shape.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub recommended_minecraft_version: Option<String>,
    /// The Discord bot's news feed. Missing or disabled: launchers never fetch it. Published only
    /// while enabled, so configs without it keep their exact shape.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub news_feed: Option<NewsFeedConfig>,
}

impl Default for LauncherConfig {
    fn default() -> Self {
        Self {
            schema: LAUNCHER_CONFIG_SCHEMA,
            min_launcher_version: None,
            maintenance: Maintenance::default(),
            banners: Vec::new(),
            hero: Hero::default(),
            theme: Theme::default(),
            events: Vec::new(),
            servers: Vec::new(),
            links: Links::default(),
            discord: DiscordConfig::default(),
            features: Features::default(),
            recommended_pack: None,
            recommended_minecraft_version: None,
            news_feed: None,
        }
    }
}

impl LauncherConfig {
    pub fn check_schema(&self) -> Result<()> {
        check_schema("launcher config", self.schema, LAUNCHER_CONFIG_SCHEMA)
    }

    /// The news feed settings when the feed is enabled.
    pub fn active_news_feed(&self) -> Option<&NewsFeedConfig> {
        self.news_feed.as_ref().filter(|feed| feed.enabled)
    }

    /// The Minecraft version the launcher recommends: `recommendedMinecraftVersion` when it is a
    /// valid version id ([`is_valid_minecraft_version`]), else
    /// [`DEFAULT_RECOMMENDED_MINECRAFT_VERSION`]. Whether Mojang lists it is up to the caller (a
    /// version list marks it only where it appears).
    pub fn recommended_minecraft(&self) -> &str {
        self.recommended_minecraft_version
            .as_deref()
            .filter(|version| is_valid_minecraft_version(version))
            .unwrap_or(DEFAULT_RECOMMENDED_MINECRAFT_VERSION)
    }

    /// Drops what writers leave out of a published config: a `newsFeed` that is not enabled
    /// (Studio keeps it in its workspace so turning the feed back on loses nothing), an empty
    /// `recommendedMinecraftVersion` (launchers then use their built-in default) and community
    /// platforms emptied in Studio while another one has an address
    /// ([`Links::drop_empty_platforms`]). With a season calendar, `theme.season` becomes what
    /// older readers should keep showing ([`SeasonCalendar::lasting_pick`]).
    pub fn normalize_for_publish(&mut self) {
        self.links.drop_empty_platforms();
        if let Some(calendar) = &self.theme.calendar {
            self.theme.season = calendar.lasting_pick();
        }
        if self.news_feed.as_ref().is_some_and(|feed| !feed.enabled) {
            self.news_feed = None;
        }
        if self
            .recommended_minecraft_version
            .as_deref()
            .is_some_and(|version| version.trim().is_empty())
        {
            self.recommended_minecraft_version = None;
        }
    }

    /// True when `current` is below `minLauncherVersion`.
    pub fn requires_launcher_update(&self, current: &semver::Version) -> bool {
        self.min_launcher_version
            .as_ref()
            .is_some_and(|min| current < min)
    }

    /// Banners whose time window contains `now`, in authored order.
    pub fn active_banners(&self, now: Timestamp) -> Vec<&Banner> {
        self.banners.iter().filter(|b| b.is_active(now)).collect()
    }

    /// Events that are not hidden and have not ended yet, soonest first.
    pub fn visible_events(&self, now: Timestamp) -> Vec<&EventCountdown> {
        let mut events: Vec<_> = self
            .events
            .iter()
            .filter(|e| !e.hidden && e.phase(now) != EventPhase::Ended)
            .collect();
        events.sort_by(|a, b| a.starts_at.cmp(&b.starts_at).then_with(|| a.id.cmp(&b.id)));
        events
    }

    /// Every media file this config references (including posters), for prefetch and cache
    /// garbage collection.
    pub fn media_refs(&self) -> Vec<&MediaRef> {
        let hero = self.hero.media.iter();
        let events = self.events.iter().filter_map(|e| e.image.as_ref());
        let servers = self.servers.iter().filter_map(|s| s.icon.as_ref());
        hero.chain(events)
            .chain(servers)
            .flat_map(MediaRef::with_posters)
            .collect()
    }
}

/// Maintenance mode: the launcher shows `title`/`message` and blocks playing until `until`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase", default)]
pub struct Maintenance {
    pub enabled: bool,
    pub title: String,
    pub message: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub until: Option<Timestamp>,
}

impl Maintenance {
    pub fn is_active(&self, now: Timestamp) -> bool {
        self.enabled && self.until.is_none_or(|until| now < until)
    }
}

#[derive(
    Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize, specta::Type,
)]
#[serde(rename_all = "camelCase")]
pub enum BannerLevel {
    #[default]
    Info,
    Warning,
    Event,
    Critical,
    /// A level added by a newer Studio; render like `info`.
    #[serde(other)]
    Unknown,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct Banner {
    /// Stable id, used to remember dismissals.
    pub id: String,
    #[serde(default)]
    pub level: BannerLevel,
    pub text: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub url: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub starts_at: Option<Timestamp>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ends_at: Option<Timestamp>,
    #[serde(default = "default_true")]
    pub dismissible: bool,
}

impl Banner {
    pub fn is_active(&self, now: Timestamp) -> bool {
        self.starts_at.is_none_or(|start| start <= now) && self.ends_at.is_none_or(|end| now < end)
    }
}

#[derive(
    Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize, specta::Type,
)]
#[serde(rename_all = "camelCase")]
pub enum Particles {
    #[default]
    Embers,
    Sparks,
    Snow,
    None,
    /// An effect added by a newer Studio; use the default.
    #[serde(other)]
    Unknown,
}

/// Full-screen home art.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase", default)]
pub struct Hero {
    /// Image or video; the launcher's bundled art is used when absent.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub media: Option<MediaRef>,
    pub title: String,
    pub subtitle: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cta: Option<Cta>,
    pub particles: Particles,
    /// Accent colour as `#RRGGBB`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub accent: Option<String>,
}

#[derive(
    Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize, specta::Type,
)]
#[serde(rename_all = "camelCase")]
pub enum Season {
    #[default]
    None,
    Halloween,
    Winter,
    /// Sevgililer Günü.
    Valentine,
    /// The month of Ramazan (its bayram is a `Holiday`).
    Ramadan,
    /// 1 Nisan.
    AprilFools,
    /// Paskalya.
    Easter,
    /// Ramazan Bayramı and Kurban Bayramı.
    Holiday,
    Event,
    /// A season added by a newer Studio; use the default look.
    #[serde(other)]
    Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase", default)]
pub struct Theme {
    /// The look while there is no `calendar`: a fixed pick. Launchers before SEASON-AUTO read
    /// only this; Studio writes the calendar's manual pick here, else `none` (a date-based look
    /// written here would stay on those launchers until the next publish).
    pub season: Season,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub accent: Option<String>,
    /// SEASON-AUTO: the looks follow the player's date ([`Theme::season_at`]). Written only when
    /// Studio switches the calendar on, so configs without it keep their exact shape.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub calendar: Option<SeasonCalendar>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub enum EventPhase {
    Upcoming,
    Live,
    Ended,
}

/// An event with a countdown to `startsAt` that is live until `endsAt`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct EventCountdown {
    pub id: String,
    pub title: String,
    pub starts_at: Timestamp,
    pub ends_at: Timestamp,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub image: Option<MediaRef>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub url: Option<String>,
    /// The news item the event card opens (while that item is on the home screen).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub news_id: Option<String>,
    /// Among events live at the same time, the card shows the highest priority first (then the
    /// one that started last). Default 0.
    #[serde(default, skip_serializing_if = "super::is_default")]
    pub priority: i32,
    /// The event takes place on the server: while it is live, the event card offers "Katıl",
    /// which starts the official Projects instance straight into the server. Default `false`,
    /// left out while `false` (launchers that do not know it ignore it).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub join: bool,
    /// Never shown. Studio publishes a hidden event to take the feed event with its id off the
    /// event card (Studio wins on a shared id).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub hidden: bool,
    /// Studio's record of the feed event this one replaces or hides; launchers ignore it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub feed_override: Option<FeedOverride>,
}

impl EventCountdown {
    pub fn phase(&self, now: Timestamp) -> EventPhase {
        if now < self.starts_at {
            EventPhase::Upcoming
        } else if now < self.ends_at {
            EventPhase::Live
        } else {
            EventPhase::Ended
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct ServerEntry {
    pub id: String,
    pub name: String,
    pub address: String,
    /// Defaults to 25565 (or the SRV record) when absent.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub port: Option<u16>,
    #[serde(default)]
    pub featured: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub icon: Option<MediaRef>,
    /// The games behind a Projects lobby and the command that switches there (AUTOJOIN,
    /// [`SubServer`]): offered only while `features.subServers` is on and only for a Projects
    /// address ([`ServerEntry::usable_sub_servers`]). Left out while empty.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub sub_servers: Vec<SubServer>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase", default)]
pub struct Links {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub website: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub discord: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub store: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub support: Option<String>,
    /// Additional links. Entries whose `id` or `icon` names a community platform (wiki, forum,
    /// Instagram, …) are the launcher's community row ([`Links::community`]); the others are
    /// listed by label ([`Links::other_custom`]).
    pub custom: Vec<CustomLink>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct CustomLink {
    pub id: String,
    pub label: String,
    pub url: String,
    /// A community platform's key (`instagram`, …; [`crate::CommunityPlatform::key`]).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub icon: Option<String>,
}

/// Discord Rich Presence settings managed from Studio.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase", default)]
pub struct DiscordConfig {
    pub enabled: bool,
    /// Discord application id; empty means "use the launcher's built-in id".
    pub client_id: String,
    pub templates: PresenceTemplates,
}

impl Default for DiscordConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            client_id: String::new(),
            templates: PresenceTemplates::default(),
        }
    }
}

/// One template per launcher state. Missing templates fall back to the built-in text.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase", default)]
pub struct PresenceTemplates {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub idle: Option<PresenceTemplate>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub browsing: Option<PresenceTemplate>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub downloading: Option<PresenceTemplate>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub in_game: Option<PresenceTemplate>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub afk: Option<PresenceTemplate>,
}

/// Text with `{placeholder}`s (`{instance}`, `{version}`, `{loader}`, `{server}`,
/// `{players}`, `{maxPlayers}`, `{percent}`, `{afkCount}`, `{player}`), filled by the launcher.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase", default)]
pub struct PresenceTemplate {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub details: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub state: Option<String>,
    /// Asset key or `https://` URL.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub large_image: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub large_text: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub small_image: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub small_text: Option<String>,
    /// At most two are shown by Discord.
    pub buttons: Vec<PresenceButton>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct PresenceButton {
    pub label: String,
    pub url: String,
}

impl PresenceTemplate {
    /// Fills every placeholder through `lookup`; fields that end up empty are dropped.
    pub fn render(&self, lookup: &dyn Fn(&str) -> Option<String>) -> PresenceTemplate {
        let fill = |text: &Option<String>| {
            text.as_deref()
                .map(|t| fill_placeholders(t, lookup))
                .filter(|t| !t.is_empty())
        };
        PresenceTemplate {
            details: fill(&self.details),
            state: fill(&self.state),
            large_image: fill(&self.large_image),
            large_text: fill(&self.large_text),
            small_image: fill(&self.small_image),
            small_text: fill(&self.small_text),
            buttons: self
                .buttons
                .iter()
                .map(|b| PresenceButton {
                    label: fill_placeholders(&b.label, lookup),
                    url: fill_placeholders(&b.url, lookup),
                })
                .filter(|b| !b.label.is_empty() && !b.url.is_empty())
                .take(2)
                .collect(),
        }
    }
}

/// Replaces `{name}` placeholders (`name` = ASCII letters, digits, `_`) with `lookup(name)`;
/// unknown names become empty. Other braces are kept. The result is trimmed.
pub fn fill_placeholders(text: &str, lookup: &dyn Fn(&str) -> Option<String>) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(open) = rest.find('{') {
        out.push_str(&rest[..open]);
        let after = &rest[open + 1..];
        match after.find('}') {
            Some(close)
                if close > 0
                    && after[..close]
                        .bytes()
                        .all(|b| b.is_ascii_alphanumeric() || b == b'_') =>
            {
                out.push_str(&lookup(&after[..close]).unwrap_or_default());
                rest = &after[close + 1..];
            }
            _ => {
                out.push('{');
                rest = after;
            }
        }
    }
    out.push_str(rest);
    out.trim().to_owned()
}

/// Feature flags; everything is on unless Studio turns it off, except `friends`, `teams`, `chat`,
/// `skins`, `worlds`, `fastPacks`, `subServers`, `overlayJars`, `phoneAfk`, `voice`, `socNext`,
/// `telemetry`, `packEdit`, `aotCache`, `aotLite`, `openFirst`, `serverAccounts`, `iasSync`,
/// `modRollback`, `customVersions`, `crashSearch`, `crashCover` and `capeAgent`, which stay off until
/// Studio turns them on.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase", default)]
pub struct Features {
    pub afk: bool,
    pub premium_login: bool,
    pub offline_accounts: bool,
    pub modrinth_browser: bool,
    /// The optional friends feature (Discord sign-in, friend list, presence). Off by default:
    /// launchers show nothing of it until the service is live. Written only when on, so
    /// configs without it keep their exact shape.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub friends: bool,
    /// Teams inside the friends feature (needs `friends` too). Off by default until the friends
    /// service with teams is live; written only when on.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub teams: bool,
    /// Crew chat and direct messages inside the friends feature (needs `friends` too; CHAT1).
    /// Off by default until the friends service with chat (and its reports and spam protection)
    /// is live; written only when on.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub chat: bool,
    /// Projects skins for username accounts and linking a game account from the launcher, inside
    /// the friends feature (needs `friends` too; SKIN1). Off by default until the friends service
    /// with SKIN1 and ProBot's side are live; written only when on.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub skins: bool,
    /// "Dünyanı arkadaşlarına aç" (HOST1): a player opens their singleplayer world to friends
    /// (needs `friends` too, and the friends service's `worlds`). Off by default until the
    /// service's world sessions and the overlay mod that hosts are live; written only when on.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub worlds: bool,
    /// "Hızlı kaynak paketi yükleme" (FASTPACK): launchers show the setting (on by default) and
    /// install the official pack's fast-pack items while it is on (`crate::items::FAST_PACK_ITEM`).
    /// Off by default until the measurement passes and the owner turns it on; written only when on.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub fast_packs: bool,
    /// "play.projects.gg → SkyBlock" (AUTOJOIN): the player picks one of a Projects server's
    /// [`ServerEntry::sub_servers`] beside "Doğrudan sunucuya bağlan" and the in-game overlay
    /// switches there once after the lobby's login. Off by default until the lobby's script is
    /// live; written only when on.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub sub_servers: bool,
    /// The in-game overlay's jars from the signed content (OVL-AUTO, `RootIndex.overlay`) for the
    /// Minecraft versions the launcher's own jars leave out. Off by default: launchers do not read
    /// `overlay` until it is on; written only when on.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub overlay_jars: bool,
    /// "Telefonda AFK" (PHONE-AFK): the Android app's local AFK (a bot on the phone). Off by
    /// default: the app shows nothing of it until it is on; do not turn it on before the
    /// agreement's bot exception is live. Written only when on, so configs keep their exact shape.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub phone_afk: bool,
    /// "Sesli sohbet" (VOICE): friends call each other and crews talk in their rooms (needs
    /// `friends` too, and the friends service's `voice1` with Studio's `voiceOn`). Off by default
    /// until the service's voice rooms and the privacy page's lines are live; written only when
    /// on.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub voice: bool,
    /// SOC-NEXT's launcher screens inside the friends feature (needs `friends` too): the
    /// conversation menu, friends' nicknames, ignoring, timed statuses, search in a conversation,
    /// mentions and emoji suggestions, streamer mode. Off by default; written only when on.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub soc_next: bool,
    /// "Kullanım verisi" (TELEMETRY): launchers count anonymous usage and crash data and send it
    /// once a day to the Studio gate (`pl-telemetry`); players turn it off in Settings → Veri.
    /// Outside the friends feature. Off by default: nothing is counted or sent until it is on, and
    /// off again forgets what waits; written only when on.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub telemetry: bool,
    /// "Sürümü Değiştir" (PACK-EDIT): players pick another Modrinth version of an official pack
    /// mod in the mod center, and the launcher upgrades a pack library by itself when a mod of
    /// theirs needs a newer one. Off by default; written only when on. Without it a jar of the
    /// player's still stands in for the pack's copy of the same mod and duplicates are still
    /// turned off before a launch (not features).
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub pack_edit: bool,
    /// "Hızlı oyun açılışı" (AOT-CACHE): Fabric starts on Java 25+ get Java's AOT cache
    /// (`pl_mc::launch::aot`): the player's next start records, the launcher makes the cache while
    /// no game runs, later starts open ~15% faster. Off by default; written only when on. Off,
    /// nothing new is recorded or used; caches already made stay until the cleanup.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub aot_cache: bool,
    /// "Hızlı oyun açılışı" with a lite cache (AOT-LITE): like `aot_cache`, but the cache holds the
    /// classes only (made with `-XX:-AOTClassLinking`, it leaves out linking, method profiles and
    /// cached machine code; `pl_mc::launch::aot::AotMode::Lite`). Wins over `aot_cache` when both
    /// are on; launchers before it ignore it and follow `aot_cache` alone. Off by default; written
    /// only when on.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub aot_lite: bool,
    /// The game goes first while it opens (LAUNCH-2220, Windows): it starts above normal priority
    /// and is handed back to normal once it has opened (`pl_mc::launch::opening`). Off by default;
    /// written only when on.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub open_first: bool,
    /// The launcher does the first steps of a launch just before OYNA is pressed (LAUNCH-2220):
    /// it asks for the version and pack lists, reads the mods folder and looks at the game's files
    /// (the launcher's `ahead`). On by default; written only when off, to stop it everywhere.
    #[serde(skip_serializing_if = "is_on")]
    pub launch_ahead: bool,
    /// "Sunucu Hesapları" (SRV-ACC): the account center offers the player's accounts on the
    /// Projects server's site as username accounts, in one press (inside the friends feature: the
    /// friends service asks the site for the signed-in player). Off by default until the site's
    /// side is live; written only when on.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub server_accounts: bool,
    /// "Oyun İçi Hesap Eşitleme" (SRV-ACC): before a game starts, the launcher's username
    /// accounts join the In-Game Account Switcher's list of an install that has the mod
    /// (`pl_mc::instance::ias`; players turn it off in Settings → Genel). Off by default;
    /// written only when on.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub ias_sync: bool,
    /// "Önceki Sürüme Dön" (REPAIR-RB): desktop launchers remember the mods of each Minecraft
    /// version's last game that ended without a crash, and when a mod that changed since then
    /// crashes the game, the crash dialog offers to put back the version that worked (held until
    /// the player updates it). Off by default; written only when on. Off, nothing is recorded or
    /// offered; versions already held stay held and can be undone.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub mod_rollback: bool,
    /// "Özel Sürümler" (CUSTOM-VER): desktop launchers list the versions other installers put in
    /// the data folder (OptiFine, Forge, Fabric, a modpack's own version) under "Özel" when a new
    /// instance is made, and launch them through their `inheritsFrom` chain. Off by default;
    /// written only when on. Off, nothing is listed and no such instance is made; instances made
    /// while it was on still launch.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub custom_versions: bool,
    /// "Sorunlu Modu Bul" (CRASH-HEAL): when the same mod crash comes back and no fix answers
    /// it, the desktop launcher's crash dialog offers to find the mod by starting the game with
    /// some of the player's own mods set aside (halving them each start; every mod comes back at
    /// the end). Off by default; written only when on. Off, nothing is offered; a search already
    /// going on still ends and gives its mods back.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub crash_search: bool,
    /// CRASH-2220: when a game fails to start and the answer is sure and can be undone (a missing
    /// library mod, a damaged file, a crash of luck), the desktop launcher does it by itself and
    /// starts the game again, once until a game works, saying so in one line instead of the crash
    /// dialog. Off by default; written only when on. Off, every crash opens the dialog.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub crash_cover: bool,
    /// Crew capes in the games the overlay mod is not in (CREW-CAPE, `mods/cape-agent`): vanilla,
    /// Forge, NeoForge, Quilt and Fabric of every Minecraft version from 1.7.6. The launcher starts
    /// them with a small Java agent. Off by default; written only when on. Off, only games with the
    /// overlay show the capes.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub cape_agent: bool,
}

/// Skips a flag that is on by default while it is on.
fn is_on(flag: &bool) -> bool {
    *flag
}

impl Default for Features {
    fn default() -> Self {
        Self {
            afk: true,
            premium_login: true,
            offline_accounts: true,
            modrinth_browser: true,
            friends: false,
            teams: false,
            chat: false,
            skins: false,
            worlds: false,
            fast_packs: false,
            sub_servers: false,
            overlay_jars: false,
            phone_afk: false,
            voice: false,
            soc_next: false,
            telemetry: false,
            pack_edit: false,
            aot_cache: false,
            aot_lite: false,
            open_first: false,
            launch_ahead: true,
            server_accounts: false,
            ias_sync: false,
            mod_rollback: false,
            custom_versions: false,
            crash_search: false,
            crash_cover: false,
            cape_agent: false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ts(text: &str) -> Timestamp {
        text.parse().unwrap()
    }

    fn event(id: &str, start: &str, end: &str) -> EventCountdown {
        EventCountdown {
            id: id.into(),
            title: id.into(),
            starts_at: ts(start),
            ends_at: ts(end),
            image: None,
            url: None,
            news_id: None,
            priority: 0,
            join: false,
            hidden: false,
            feed_override: None,
        }
    }

    #[test]
    fn event_additions_keep_the_old_shape() {
        let plain: EventCountdown = serde_json::from_str(
            r#"{"id":"cup","title":"Kupa","startsAt":"2026-10-20T18:00:00Z","endsAt":"2026-10-20T21:00:00Z"}"#,
        )
        .unwrap();
        assert!(!plain.hidden && plain.news_id.is_none() && plain.feed_override.is_none());
        assert_eq!(plain.priority, 0);
        assert!(!plain.join);
        let written = serde_json::to_value(&plain).unwrap();
        for key in ["hidden", "newsId", "feedOverride", "priority", "join"] {
            assert!(written.get(key).is_none(), "{key} is left out when unused");
        }
        let raised = EventCountdown {
            priority: -2,
            ..plain.clone()
        };
        assert_eq!(serde_json::to_value(&raised).unwrap()["priority"], -2);
        let on_server = EventCountdown {
            join: true,
            ..plain
        };
        assert_eq!(serde_json::to_value(&on_server).unwrap()["join"], true);
    }

    #[test]
    fn join_is_read_and_older_readers_skip_it() {
        let text = r#"{"id":"cup","title":"Kupa","startsAt":"2026-10-20T18:00:00Z","endsAt":"2026-10-20T21:00:00Z","join":true}"#;
        let event: EventCountdown = serde_json::from_str(text).unwrap();
        assert!(event.join);
        // A launcher from before the field reads the same event (unknown fields are skipped).
        #[derive(Deserialize)]
        #[serde(rename_all = "camelCase")]
        struct Before {
            id: String,
            starts_at: Timestamp,
        }
        let before: Before = serde_json::from_str(text).unwrap();
        assert_eq!(before.id, "cup");
        assert_eq!(before.starts_at, event.starts_at);
        let config: LauncherConfig =
            serde_json::from_str(&format!(r#"{{"events":[{text}]}}"#)).unwrap();
        assert!(config.events[0].join);
    }

    #[test]
    fn empty_document_uses_defaults() {
        let config: LauncherConfig = serde_json::from_str("{}").unwrap();
        assert_eq!(config, LauncherConfig::default());
        assert_eq!(config.schema, 1);
        assert!(config.features.afk && config.features.premium_login);
        assert!(config.discord.enabled);
        assert_eq!(config.hero.particles, Particles::Embers);
        config.check_schema().unwrap();
    }

    #[test]
    fn unknown_fields_and_values_are_tolerated() {
        let config: LauncherConfig = serde_json::from_str(
            r#"{
                "futureField": {"nested": true},
                "banners": [{"id": "b", "text": "Hi", "level": "rainbow", "extra": 1}],
                "hero": {"particles": "confetti"},
                "theme": {"season": "spring"},
                "features": {"afk": false, "newThing": true}
            }"#,
        )
        .unwrap();
        assert_eq!(config.banners[0].level, BannerLevel::Unknown);
        assert!(config.banners[0].dismissible);
        assert_eq!(config.hero.particles, Particles::Unknown);
        assert_eq!(config.theme.season, Season::Unknown);
        assert!(!config.features.afk);
        assert!(config.features.modrinth_browser);
    }

    #[test]
    fn the_season_calendar_is_left_out_until_studio_sets_it() {
        let fixed: LauncherConfig =
            serde_json::from_str(r#"{"theme":{"season":"winter"}}"#).unwrap();
        assert!(fixed.theme.calendar.is_none());
        assert_eq!(
            serde_json::to_value(&fixed).unwrap()["theme"],
            serde_json::json!({ "season": "winter" })
        );
        let automatic: LauncherConfig =
            serde_json::from_str(r#"{"theme":{"season":"none","calendar":{}}}"#).unwrap();
        assert_eq!(automatic.theme.calendar, Some(SeasonCalendar::default()));
        assert_eq!(
            serde_json::to_value(&automatic).unwrap()["theme"],
            serde_json::json!({ "season": "none", "calendar": {} })
        );
        // A launcher from before SEASON-AUTO reads the same theme (unknown fields are skipped).
        #[derive(Deserialize)]
        struct Before {
            season: Season,
        }
        let before: Before = serde_json::from_str(
            r#"{"season":"halloween","calendar":{"halloween":{"from":"10-10","to":"11-09"}}}"#,
        )
        .unwrap();
        assert_eq!(before.season, Season::Halloween);
    }

    #[test]
    fn publishing_writes_the_lasting_pick_for_older_readers() {
        let mut config = LauncherConfig {
            theme: Theme {
                season: Season::Winter,
                ..Theme::default()
            },
            ..LauncherConfig::default()
        };
        config.normalize_for_publish();
        assert_eq!(
            config.theme.season,
            Season::Winter,
            "no calendar: a fixed pick"
        );
        config.theme.calendar = Some(SeasonCalendar::default());
        config.normalize_for_publish();
        assert_eq!(config.theme.season, Season::None, "the dates decide");
        let calendar = config.theme.calendar.as_mut().unwrap();
        calendar.pick = Some(Season::Halloween);
        config.normalize_for_publish();
        assert_eq!(
            config.theme.season,
            Season::Halloween,
            "picked until changed"
        );
        let calendar = config.theme.calendar.as_mut().unwrap();
        calendar.pick_until = Some("2026-11-09T21:00:00Z".parse().unwrap());
        config.normalize_for_publish();
        assert_eq!(config.theme.season, Season::None, "picked for a while");
    }

    #[test]
    fn friends_flag_is_off_unless_turned_on() {
        let config: LauncherConfig = serde_json::from_str("{}").unwrap();
        assert!(!config.features.friends);
        // Off is not written, so older configs keep their exact shape.
        let written = serde_json::to_value(&config).unwrap();
        assert!(written["features"].get("friends").is_none());
        let on: LauncherConfig =
            serde_json::from_str(r#"{"features": {"friends": true}}"#).unwrap();
        assert!(on.features.friends);
        assert!(on.features.afk, "other flags keep their defaults");
        assert_eq!(
            serde_json::to_value(&on).unwrap()["features"]["friends"],
            serde_json::Value::Bool(true)
        );
        // Teams the same way.
        assert!(!on.features.teams);
        assert!(written["features"].get("teams").is_none());
        let teams: LauncherConfig =
            serde_json::from_str(r#"{"features": {"friends": true, "teams": true}}"#).unwrap();
        assert!(teams.features.teams);
        assert_eq!(
            serde_json::to_value(&teams).unwrap()["features"]["teams"],
            serde_json::Value::Bool(true)
        );
        // Chat the same way.
        assert!(!teams.features.chat);
        assert!(written["features"].get("chat").is_none());
        let chat: LauncherConfig =
            serde_json::from_str(r#"{"features": {"friends": true, "chat": true}}"#).unwrap();
        assert!(chat.features.chat && !chat.features.teams);
        assert_eq!(
            serde_json::to_value(&chat).unwrap()["features"]["chat"],
            serde_json::Value::Bool(true)
        );
        // Projects skins the same way (SKIN1).
        assert!(!chat.features.skins);
        assert!(written["features"].get("skins").is_none());
        let skins: LauncherConfig =
            serde_json::from_str(r#"{"features": {"friends": true, "skins": true}}"#).unwrap();
        assert!(skins.features.skins && !skins.features.chat);
        assert_eq!(
            serde_json::to_value(&skins).unwrap()["features"]["skins"],
            serde_json::Value::Bool(true)
        );
        // "Hızlı kaynak paketi yükleme" the same way (FASTPACK), outside the friends feature.
        assert!(!skins.features.fast_packs);
        assert!(written["features"].get("fastPacks").is_none());
        let fast: LauncherConfig =
            serde_json::from_str(r#"{"features": {"fastPacks": true}}"#).unwrap();
        assert!(fast.features.fast_packs && !fast.features.friends && fast.features.afk);
        assert_eq!(
            serde_json::to_value(&fast).unwrap()["features"]["fastPacks"],
            serde_json::Value::Bool(true)
        );
    }

    #[test]
    fn phone_afk_is_off_by_default_and_written_only_when_on() {
        let config: LauncherConfig = serde_json::from_str("{}").unwrap();
        assert!(!config.features.phone_afk);
        let written = serde_json::to_value(&config).unwrap();
        assert!(written["features"].get("phoneAfk").is_none());

        let on: LauncherConfig =
            serde_json::from_str(r#"{"features": {"phoneAfk": true}}"#).unwrap();
        assert!(on.features.phone_afk && on.features.afk && !on.features.friends);
        assert_eq!(
            serde_json::to_value(&on).unwrap()["features"]["phoneAfk"],
            serde_json::Value::Bool(true)
        );

        let off: LauncherConfig =
            serde_json::from_str(r#"{"features": {"phoneAfk": false}}"#).unwrap();
        assert!(
            serde_json::to_value(&off).unwrap()["features"]
                .get("phoneAfk")
                .is_none()
        );
        // An older config (flags it does not list) still parses.
        let older: LauncherConfig =
            serde_json::from_str(r#"{"features": {"afk": true, "overlayJars": true}}"#).unwrap();
        assert!(!older.features.phone_afk && older.features.overlay_jars);
    }

    #[test]
    fn soc_next_is_off_by_default_and_written_only_when_on() {
        let config: LauncherConfig = serde_json::from_str("{}").unwrap();
        assert!(!config.features.soc_next);
        let written = serde_json::to_value(&config).unwrap();
        assert!(written["features"].get("socNext").is_none());

        let on: LauncherConfig =
            serde_json::from_str(r#"{"features": {"friends": true, "socNext": true}}"#).unwrap();
        assert!(on.features.soc_next && on.features.friends && !on.features.voice);
        assert_eq!(
            serde_json::to_value(&on).unwrap()["features"]["socNext"],
            serde_json::Value::Bool(true)
        );
        // A config from before the flag still parses, with it off.
        let older: LauncherConfig =
            serde_json::from_str(r#"{"features": {"friends": true, "voice": true}}"#).unwrap();
        assert!(!older.features.soc_next && older.features.voice);
    }

    #[test]
    fn telemetry_is_off_by_default_and_written_only_when_on() {
        let config: LauncherConfig = serde_json::from_str("{}").unwrap();
        assert!(!config.features.telemetry);
        let written = serde_json::to_value(&config).unwrap();
        assert!(written["features"].get("telemetry").is_none());

        // Outside the friends feature: on by itself.
        let on: LauncherConfig =
            serde_json::from_str(r#"{"features": {"telemetry": true}}"#).unwrap();
        assert!(on.features.telemetry && !on.features.friends);
        assert_eq!(
            serde_json::to_value(&on).unwrap()["features"]["telemetry"],
            serde_json::Value::Bool(true)
        );
        let older: LauncherConfig =
            serde_json::from_str(r#"{"features": {"afk": true, "socNext": true}}"#).unwrap();
        assert!(!older.features.telemetry);
    }

    #[test]
    fn aot_lite_is_off_until_turned_on() {
        let config: LauncherConfig = serde_json::from_str("{}").unwrap();
        assert!(!config.features.aot_lite);
        let written = serde_json::to_value(&config).unwrap();
        assert!(written["features"].get("aotLite").is_none());
        let on: LauncherConfig =
            serde_json::from_str(r#"{"features": {"aotLite": true}}"#).unwrap();
        assert!(on.features.aot_lite && !on.features.aot_cache);
        assert_eq!(
            serde_json::to_value(&on).unwrap()["features"]["aotLite"],
            true
        );
    }

    #[test]
    fn cape_agent_is_off_until_turned_on() {
        let config: LauncherConfig = serde_json::from_str("{}").unwrap();
        assert!(!config.features.cape_agent);
        let written = serde_json::to_value(&config).unwrap();
        assert!(written["features"].get("capeAgent").is_none());
        let on: LauncherConfig =
            serde_json::from_str(r#"{"features": {"capeAgent": true}}"#).unwrap();
        assert!(on.features.cape_agent);
        assert_eq!(
            serde_json::to_value(&on).unwrap()["features"]["capeAgent"],
            true
        );
    }

    #[test]
    fn open_first_is_off_until_turned_on() {
        let config: LauncherConfig = serde_json::from_str("{}").unwrap();
        assert!(!config.features.open_first);
        let written = serde_json::to_value(&config).unwrap();
        assert!(written["features"].get("openFirst").is_none());
        let on: LauncherConfig =
            serde_json::from_str(r#"{"features": {"openFirst": true}}"#).unwrap();
        assert!(on.features.open_first);
    }

    #[test]
    fn launch_ahead_is_on_until_turned_off() {
        let config: LauncherConfig = serde_json::from_str("{}").unwrap();
        assert!(config.features.launch_ahead);
        let written = serde_json::to_value(&config).unwrap();
        assert!(written["features"].get("launchAhead").is_none());
        // A config that names other flags only leaves it on.
        let other: LauncherConfig =
            serde_json::from_str(r#"{"features": {"openFirst": true}}"#).unwrap();
        assert!(other.features.launch_ahead);
        let off: LauncherConfig =
            serde_json::from_str(r#"{"features": {"launchAhead": false}}"#).unwrap();
        assert!(!off.features.launch_ahead);
        let written = serde_json::to_value(&off).unwrap();
        assert_eq!(written["features"]["launchAhead"], false);
    }

    #[test]
    fn server_accounts_and_ias_sync_are_off_until_turned_on() {
        let config: LauncherConfig = serde_json::from_str("{}").unwrap();
        assert!(!config.features.server_accounts && !config.features.ias_sync);
        let written = serde_json::to_value(&config).unwrap();
        assert!(written["features"].get("serverAccounts").is_none());
        assert!(written["features"].get("iasSync").is_none());

        let on: LauncherConfig =
            serde_json::from_str(r#"{"features": {"serverAccounts": true, "iasSync": true}}"#)
                .unwrap();
        assert!(on.features.server_accounts && on.features.ias_sync);
        let written = serde_json::to_value(&on).unwrap();
        assert_eq!(written["features"]["serverAccounts"], true);
        assert_eq!(written["features"]["iasSync"], true);
    }

    #[test]
    fn news_feed_is_published_only_while_enabled() {
        let config: LauncherConfig = serde_json::from_str("{}").unwrap();
        assert!(config.news_feed.is_none() && config.active_news_feed().is_none());
        let written = serde_json::to_value(&config).unwrap();
        assert!(
            written.get("newsFeed").is_none(),
            "older configs keep their shape"
        );

        let mut on: LauncherConfig = serde_json::from_str(
            r#"{"newsFeed": {"enabled": true, "mirrors": ["https://projects.gg/launcher-feed/v1/"]}}"#,
        )
        .unwrap();
        let feed = on.active_news_feed().unwrap();
        assert_eq!(feed.max_age_days, 60, "default");
        assert!(feed.keys.is_empty());
        on.normalize_for_publish();
        assert!(on.news_feed.is_some(), "an enabled feed is published");

        let mut off = on.clone();
        off.news_feed.as_mut().unwrap().enabled = false;
        assert!(off.active_news_feed().is_none());
        off.normalize_for_publish();
        assert_eq!(off, LauncherConfig::default());
    }

    #[test]
    fn recommended_minecraft_version_falls_back_to_the_built_in_default() {
        let config: LauncherConfig = serde_json::from_str("{}").unwrap();
        assert_eq!(
            config.recommended_minecraft(),
            DEFAULT_RECOMMENDED_MINECRAFT_VERSION
        );
        assert_eq!(DEFAULT_RECOMMENDED_MINECRAFT_VERSION, "26.1.2");
        // Not written while unset, so existing configs keep their exact shape.
        let written = serde_json::to_value(&config).unwrap();
        assert!(written.get("recommendedMinecraftVersion").is_none());

        let set: LauncherConfig =
            serde_json::from_str(r#"{"recommendedMinecraftVersion": "1.21.11"}"#).unwrap();
        assert_eq!(set.recommended_minecraft(), "1.21.11");
        assert_eq!(
            serde_json::to_value(&set).unwrap()["recommendedMinecraftVersion"],
            "1.21.11"
        );

        let with = |version: &str| LauncherConfig {
            recommended_minecraft_version: Some(version.to_owned()),
            ..LauncherConfig::default()
        };
        // Snapshots and pre-releases are version ids too.
        for good in ["26w41a", "1.21.4-pre1", "26.2-snapshot-3", &"9".repeat(32)] {
            assert_eq!(with(good).recommended_minecraft(), good);
        }
        // A broken value never reaches a version list: the built-in default stands in.
        for bad in ["", " ", "1.21 4", "1.21.4\n", "1.21\u{7}", &"9".repeat(33)] {
            assert_eq!(
                with(bad).recommended_minecraft(),
                DEFAULT_RECOMMENDED_MINECRAFT_VERSION,
                "{bad:?}"
            );
        }

        // Writers leave an empty value out.
        let mut empty = with("  ");
        empty.normalize_for_publish();
        assert_eq!(empty, LauncherConfig::default());
        let mut kept = with("26.1.2");
        kept.normalize_for_publish();
        assert_eq!(
            kept.recommended_minecraft_version.as_deref(),
            Some("26.1.2")
        );
    }

    #[test]
    fn minimum_version() {
        let mut config = LauncherConfig {
            min_launcher_version: Some(semver::Version::new(2, 1, 0)),
            ..LauncherConfig::default()
        };
        assert!(config.requires_launcher_update(&semver::Version::new(2, 0, 9)));
        assert!(config.requires_launcher_update(&"2.1.0-beta.1".parse().unwrap()));
        assert!(!config.requires_launcher_update(&semver::Version::new(2, 1, 0)));
        config.min_launcher_version = None;
        assert!(!config.requires_launcher_update(&semver::Version::new(0, 0, 1)));
    }

    #[test]
    fn time_windows() {
        let now = ts("2026-10-15T12:00:00Z");
        let maintenance = Maintenance {
            enabled: true,
            until: Some(ts("2026-10-15T13:00:00Z")),
            ..Maintenance::default()
        };
        assert!(maintenance.is_active(now));
        assert!(!maintenance.is_active(ts("2026-10-15T13:00:00Z")));

        let banner = |id: &str, start: Option<&str>, end: Option<&str>| Banner {
            id: id.into(),
            level: BannerLevel::Info,
            text: id.into(),
            url: None,
            starts_at: start.map(ts),
            ends_at: end.map(ts),
            dismissible: true,
        };
        let config = LauncherConfig {
            banners: vec![
                banner("always", None, None),
                banner("future", Some("2026-10-16T00:00:00Z"), None),
                banner("past", None, Some("2026-10-15T11:59:59Z")),
                banner(
                    "now",
                    Some("2026-10-15T12:00:00Z"),
                    Some("2026-10-15T12:00:01Z"),
                ),
            ],
            events: vec![
                event("later", "2026-11-01T18:00:00Z", "2026-11-01T20:00:00Z"),
                event("live", "2026-10-15T11:00:00Z", "2026-10-15T14:00:00Z"),
                event("over", "2026-10-01T11:00:00Z", "2026-10-01T14:00:00Z"),
                EventCountdown {
                    hidden: true,
                    ..event("hidden", "2026-10-15T11:00:00Z", "2026-10-15T14:00:00Z")
                },
            ],
            ..LauncherConfig::default()
        };
        let active: Vec<_> = config
            .active_banners(now)
            .iter()
            .map(|b| b.id.as_str())
            .collect();
        assert_eq!(active, ["always", "now"]);
        let events: Vec<_> = config
            .visible_events(now)
            .iter()
            .map(|e| e.id.as_str())
            .collect();
        assert_eq!(events, ["live", "later"]);
        assert_eq!(config.events[1].phase(now), EventPhase::Live);
        assert_eq!(config.events[0].phase(now), EventPhase::Upcoming);
    }

    #[test]
    fn templates_render_placeholders() {
        let template = PresenceTemplate {
            details: Some("{instance} · {version}".into()),
            state: Some("{server}".into()),
            large_text: Some("{unknown}".into()),
            buttons: vec![
                PresenceButton {
                    label: "Katıl".into(),
                    url: "https://projects.gg/{instance}".into(),
                },
                PresenceButton {
                    label: "{missing}".into(),
                    url: "https://x".into(),
                },
            ],
            ..PresenceTemplate::default()
        };
        let lookup = |name: &str| match name {
            "instance" => Some("Projects".to_owned()),
            "version" => Some("1.21.1".to_owned()),
            _ => None,
        };
        let rendered = template.render(&lookup);
        assert_eq!(rendered.details.as_deref(), Some("Projects · 1.21.1"));
        assert_eq!(rendered.state, None, "empty after filling");
        assert_eq!(rendered.large_text, None);
        assert_eq!(rendered.buttons.len(), 1);
        assert_eq!(rendered.buttons[0].url, "https://projects.gg/Projects");
        assert_eq!(fill_placeholders("{a b} {} {", &lookup), "{a b} {} {");
    }

    #[test]
    fn crash_cover_is_off_until_turned_on() {
        let config: LauncherConfig = serde_json::from_str("{}").unwrap();
        assert!(!config.features.crash_cover);
        let written = serde_json::to_value(&config).unwrap();
        assert!(written["features"].get("crashCover").is_none());
        let on: LauncherConfig =
            serde_json::from_str(r#"{"features": {"crashCover": true}}"#).unwrap();
        assert!(on.features.crash_cover);
        let written = serde_json::to_value(&on).unwrap();
        assert_eq!(written["features"]["crashCover"], true);
    }
}
