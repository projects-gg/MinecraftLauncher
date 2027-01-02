//! The launcher's one handle on the overlay ([`Overlay`]): the player's choices, and the sessions
//! of the games that run now.
//!
//! The friends feature's sink hands every update to [`Overlay::on_social`]; with no game session
//! it is dropped at once, so the overlay costs nothing between games. A launch calls
//! [`Overlay::start`] for a fresh bridge and passes the [`Endpoint`] to the game; the game's exit
//! ([`Overlay::stop_for`]), the launcher quitting or the switch turning off end it.
//!
//! Several games may run at once (PLAY-AGAIN), each with its own bridge and session: what the
//! friends feature says, the player's choices, the language and the chat emojis reach every one,
//! and a choice made in one game (the language, the emoji picker, a friend's marks) reaches the
//! others at once. World sharing (HOST1) follows one game's session alone: the first game's, until
//! the launcher names another ([`Overlay::set_host`]); the others see no world sharing.

use std::collections::{BTreeMap, HashMap};
use std::io;
use std::path::Path;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Duration;

use pl_content::{ChatEmojis, SubServer};
use pl_lang::Lang;
use pl_social::SocialUpdate;
use pl_voice::rchat::VoiceChatEvent;
use pl_voice::share::ShareNotice;
use pl_voice::view::{VoiceNotice, VoiceSpeaking, VoiceState};
use serde::{Deserialize, Serialize};
use tokio::sync::{mpsc, oneshot};

use crate::capes::{Cape, CapesFn, CapesFuture};
use crate::host::{HostSignal, HostSink, WorldsShown};
use crate::policy::NotifyPrefs;
use crate::protocol::{ByeReason, ToGame};
use crate::rchat::{RoomChatAct, RoomChatFuture, RoomLog};
use crate::server::{Bridge, Endpoint};
use crate::session::{
    CONNECT_WAIT, ConnectOutcome, ConnectedFn, DiscordFn, EmojiFn, KindsFn, LangFn, Msg,
    PeopleChange, PeopleFn, RoomChatActFn, Session, SocialActions, ThumbFn, VoiceActFn, VoiceHooks,
};
use crate::tweaks::ClientTweaks;
use crate::typing::GameTyping;
use crate::voice::{VoiceAct, VoiceFuture};

/// How long [`Overlay::stop`] waits for the goodbye to leave.
const STOP_WAIT: Duration = Duration::from_secs(1);

/// OVL-LANG: the file in the launcher's data folder that keeps the language the player picked in
/// the overlay's settings (`tr`, `en`; `auto` or none: the launcher's own language). One choice for
/// every install and Minecraft version, kept between games and launcher starts.
pub const LANGUAGE_FILE: &str = "overlay-language";

/// The overlay's language pick kept in `dir` ([`LANGUAGE_FILE`]); `None`: the player never picked
/// (or the file cannot be read), so the overlay speaks the launcher's language.
pub fn read_language_pick(dir: &Path) -> Option<Lang> {
    pl_lang::read_pick(&dir.join(LANGUAGE_FILE))
}

/// Keeps the overlay's language pick in `dir` (written only when it changed, through a temporary
/// file, so a crash never leaves half of it).
pub fn write_language_pick(dir: &Path, pick: Option<Lang>) -> io::Result<()> {
    pl_lang::write_pick(&dir.join(LANGUAGE_FILE), pick)
}

/// The player's choices that reach the overlay (Settings → Genel "Oyun içi katman", the friends
/// notification choices, Hareketi azalt). The page pushes them at its start and on every change;
/// the launcher keeps them in its data folder for the starts before the page asks.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase", default)]
pub struct OverlayConfig {
    /// "Oyun içi katman" (on by default): the official pack's overlay item is installed and each
    /// game start gets a bridge.
    pub enabled: bool,
    pub notify: NotifyPrefs,
    /// Performance mode or the system's reduced motion: toasts appear in place.
    pub reduced_motion: bool,
    /// "Sohbette emoji seçici" (CHAT-EMOJI, on by default): the chat screen's emoji button. The
    /// mod's jar goes into an instance while this or [`Self::enabled`] is on; with this one alone
    /// the mod runs the picker only (no panel, key, toasts or pause menu button).
    pub emoji: bool,
    /// SOC-NEXT's choices for the game (OVL-SOC 2, SOC-GAP §3.12), only while the signed config's
    /// `features.socNext` is on (the page's `useSocNext`); none: nothing of SOC-NEXT reaches the
    /// game and everything is as before.
    pub next: Option<SocNextPrefs>,
    /// CREW-PLUS: the player's own crew plan templates (the launcher's plan form keeps them): the
    /// game's plan form shows them after its built-in ones. Optional for the page's types.
    #[specta(optional)]
    pub plan_templates: Vec<crate::protocol::PlanTemplate>,
    /// The mod's client tweaks (DIALOG-FOCUS, each on by default): small fixes to the game's own
    /// screens, which the mod runs whatever the other two switches say ([`crate::tweaks`]). A
    /// game started now gets them on its command line; one running keeps those it started with.
    pub tweaks: ClientTweaks,
    /// "Ekip Pelerinleri Görünsün" (CREW-CAPE, on by default): players wear their crews' capes in
    /// the game, on every server. The app hands it on ([`Overlay::set_capes`]); on its own it puts
    /// no mod into a game.
    pub capes: bool,
}

/// SOC-NEXT's choices the page keeps that the game follows (OVL-SOC 2): friends' nicknames (this
/// computer only), the people the player ignores, "Yayıncı modu" as it stands now, and the end of
/// a timed "Rahatsız etmeyin" or "Görünmez".
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase", default)]
pub struct SocNextPrefs {
    /// Friend id → nickname ("Takma ad"): shown in place of their name, the real name beside it
    /// in their menu.
    pub nicknames: BTreeMap<String, String>,
    /// User ids the player ignores ("Yok say"): no toast from them, their crew chat lines folded,
    /// their voice chat ring quiet.
    pub ignored: Vec<String>,
    /// "Yayıncı modu" is on now: no message words in toasts, no server addresses.
    pub streamer: bool,
    /// When a timed status ends (Unix milliseconds), or none ("Ben açana kadar", or none set).
    pub status_until: Option<i64>,
    /// The status that timer was set for (`dnd`, `invisible`): its end shows only while it is
    /// the status (another one chosen elsewhere has none).
    pub timed_status: Option<String>,
}

impl Default for OverlayConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            notify: NotifyPrefs::default(),
            reduced_motion: false,
            emoji: true,
            next: None,
            plan_templates: Vec::new(),
            tweaks: ClientTweaks::default(),
            capes: true,
        }
    }
}

impl OverlayConfig {
    /// The mod is wanted in a game: for its panel, its emoji picker or a client tweak. With the
    /// first two off the mod runs as for the picker alone, with the picker hidden: its tweaks, the
    /// "Devam et" world and the picked sub-server need nothing more.
    pub fn wants_mod(&self) -> bool {
        self.enabled || self.emoji || self.tweaks.any()
    }

    /// The choices kept in the launcher's data folder (`overlay.json`), none when the file cannot
    /// be read. A client tweak the file does not name came after it was written (every one in a
    /// file from before DIALOG-FOCUS): it comes on with its default, except for a player who had
    /// both other switches off, so the mod they took out of their games stays out and a new part
    /// of it does not come in on its own (the page's preferences move the same way,
    /// `migratePrefs`).
    pub fn from_saved(bytes: &[u8]) -> Option<Self> {
        let value: serde_json::Value = serde_json::from_slice(bytes).ok()?;
        let saved_tweaks = value.get("tweaks").cloned();
        let mut config: Self = serde_json::from_value(value).ok()?;
        if !config.enabled && !config.emoji {
            config.tweaks = ClientTweaks::saved_or_off(saved_tweaks.as_ref());
        }
        Some(config)
    }
}

/// Whether the mod in a running game is connected (`overlay-status`): while one is, its toasts
/// stand in for the launcher's system notifications of the same events.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct OverlayStatus {
    pub connected: bool,
    /// OVL-SOC2: the friends feature's notice kinds (`chatMessage`, `teamInvite`, …) a connected
    /// game shows as its own cards: the page shows no system notification of them. An older mod
    /// shows `chatMessage`, `crewCall`, `invite` and `afkNotice`; a newer one more, less the
    /// kinds the player turned off in it.
    pub kinds: Vec<String>,
}

type StatusFn = Arc<dyn Fn(OverlayStatus) + Send + Sync>;

/// Opens a friend's Discord profile for the friend menu in the game (OVL-UX): their Discord user id
/// and their web profile (`https://`). The launcher's own way: the Discord app when installed.
type DiscordSink = Arc<dyn Fn(String, String) + Send + Sync>;

/// Hears the marks the player changed on a friend from the game's person menu (OVL-UX2):
/// favourites and "Çevrimiçi olunca bildir", which the launcher's page keeps.
type PeopleSink = Arc<dyn Fn(PeopleChange) + Send + Sync>;

/// Hears the language the player picked in the overlay's settings (OVL-LANG): the launcher keeps
/// it ([`write_language_pick`]).
type LangSink = Arc<dyn Fn(Lang) + Send + Sync>;

/// Hears the emoji picker switched in the overlay's settings (CHAT-EMOJI): the launcher's page
/// keeps the switch (Settings → Genel shows the same one).
type EmojiSink = Arc<dyn Fn(bool) + Send + Sync>;

/// The launcher's voice chat as the game's presses reach it (VOICE-O): a press the app carries out
/// right away (the microphone, deafening, leaving, a decline, volumes) is done before the call
/// returns, so two quick ones never change places; the future answers how it went.
type VoiceSink = Arc<dyn Fn(VoiceAct) -> VoiceFuture + Send + Sync>;

/// SHARE-LIVE: the launcher's still pictures of live shares (room, sharer, share), for the game's
/// hover card.
type ThumbSink = Arc<dyn Fn(String, String, u8) -> crate::voice::ThumbFuture + Send + Sync>;

/// SQOL-O: the launcher's voice chat as the game's room chat requests reach it (send, delete,
/// report); the future answers how it went.
type RoomChatSink = Arc<dyn Fn(RoomChatAct) -> RoomChatFuture + Send + Sync>;

/// CREW-CAPE: the launcher's word on which of the named players wear a crew cape.
type CapesSink = Arc<dyn Fn(Vec<String>) -> CapesFuture + Send + Sync>;

struct Running {
    id: u64,
    /// The bridge's port: names the session for [`Overlay::stop_for`].
    port: u16,
    msgs: mpsc::UnboundedSender<Msg>,
    /// Its mod is connected now.
    connected: bool,
    /// Its mod shows voice chat now (VOICE-O: `voice` in its hello).
    voice: bool,
    /// What its mod's hello told world sharing ([`HostSignal::Connected`]): told again when its
    /// game becomes the one world sharing follows ([`Overlay::set_host`]).
    hello: Option<HostSignal>,
    /// OVL-SOC2: the notice kinds its game shows as cards now (empty while its mod is away).
    kinds: Vec<&'static str>,
}

struct Inner {
    config: OverlayConfig,
    /// The sessions of the games that run now, oldest first.
    sessions: Vec<Running>,
    /// The session world sharing follows (HOST1): the first game's, until the launcher names
    /// another. Kept after its session ended, so that its going still reaches world sharing.
    host: Option<u64>,
    /// What world sharing shows in the session it follows (HOST1).
    worlds: WorldsShown,
    /// OVL-LANG: the language the player picked in the overlay's settings (none: the launcher's).
    lang_pick: Option<Lang>,
    /// The launcher's own language (Settings → Dil, else the automatic one).
    launcher_lang: Lang,
    /// CHAT-EMOJI: the server's chat emojis for the picker (Studio's list, else the built-in one).
    emojis: Arc<ChatEmojis>,
    /// Studio's sub-servers of Projects, where a call from a game of ours leads.
    sub_servers: Arc<Vec<SubServer>>,
    /// VOICE-O: voice chat's newest state, and whether a ring rings in the game (the launcher's
    /// window is away); none while voice chat never said anything. Kept for the games that start
    /// later.
    voice: Option<(Arc<VoiceState>, bool)>,
    /// VOICE-O: who speaks now, when that changed after the newest state (kept for the games that
    /// start later: the state's own flags are as of its change).
    voice_speaking: Option<VoiceSpeaking>,
    /// SQOL-O: the voice room chat's newest messages as the launcher told them (kept for the
    /// games that start later; gone with the room).
    room_log: RoomLog,
    /// CREW-CAPE: the launcher's switch.
    capes: bool,
}

impl Inner {
    /// The overlay's language: the player's pick in it, else the launcher's.
    fn language(&self) -> Lang {
        self.lang_pick.unwrap_or(self.launcher_lang)
    }

    fn session(&self, id: u64) -> Option<&Running> {
        self.sessions.iter().find(|running| running.id == id)
    }

    /// Hands `msg()` to every session but `except`.
    fn tell_others(&self, except: Option<u64>, msg: impl Fn() -> Msg) {
        for running in self.sessions.iter().filter(|r| Some(r.id) != except) {
            let _ = running.msgs.send(msg());
        }
    }

    /// What world sharing shows in session `id`: everything in the one it follows, nothing in the
    /// others (they never offer to open a world or join a friend's).
    fn worlds_for(&self, id: u64) -> WorldsShown {
        if self.host == Some(id) {
            self.worlds.clone()
        } else {
            WorldsShown::default()
        }
    }
}

struct Shared {
    inner: Mutex<Inner>,
    next: AtomicU64,
    connected: AtomicBool,
    status: Mutex<Option<StatusFn>>,
    /// World sharing (HOST1) hears the running session's mod here.
    host: Mutex<Option<HostSink>>,
    /// "Discord'dan mesaj at" from the game's friend menu (OVL-UX).
    discord: Mutex<Option<DiscordSink>>,
    /// Favourites and online notices changed from the game (OVL-UX2).
    people: Mutex<Option<PeopleSink>>,
    /// The overlay's language picked in the game (OVL-LANG).
    lang: Mutex<Option<LangSink>>,
    /// The emoji picker switched in the game (CHAT-EMOJI).
    emoji: Mutex<Option<EmojiSink>>,
    /// The launcher's voice chat, for the game's presses (VOICE-O).
    voice: Mutex<Option<VoiceSink>>,
    /// SHARE-LIVE: the launcher's still pictures, for the game's hover card.
    thumb: Mutex<Option<ThumbSink>>,
    /// SQOL-O: the launcher's voice chat, for the game's room chat requests.
    room_chat: Mutex<Option<RoomChatSink>>,
    /// CREW-CAPE: who wears which cape, for the players the game sees.
    capes: Mutex<Option<CapesSink>>,
    /// SQOL-O: which games say a text field of theirs has the keyboard (the launcher's single-key
    /// voice shortcuts rest meanwhile; read on every key the voice shortcuts watch).
    typing: Mutex<GameTyping>,
    /// A game's mod shows voice chat now (VOICE-O).
    voice_shown: AtomicBool,
    /// OVL-SHARE: the player shares and hides notifications while sharing ("Paylaşırken
    /// bildirimleri gizle"); every session reads it.
    share_quiet: Arc<AtomicBool>,
    /// OVL-SOC2: a game's mod shows missed calls as cards now; the kinds the page heard last.
    missed_shown: AtomicBool,
    kinds_told: Mutex<Vec<String>>,
    /// OVL-AVATARS: people's pictures, prepared once for every game.
    pictures: Arc<crate::avatar::Pictures>,
}

/// Cheap to clone; the launcher keeps one.
#[derive(Clone)]
pub struct Overlay {
    shared: Arc<Shared>,
}

impl std::fmt::Debug for Overlay {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Overlay")
            .field("connected", &self.connected())
            .finish_non_exhaustive()
    }
}

impl Overlay {
    pub fn new(config: OverlayConfig) -> Self {
        Self {
            shared: Arc::new(Shared {
                inner: Mutex::new(Inner {
                    config,
                    sessions: Vec::new(),
                    host: None,
                    worlds: WorldsShown::default(),
                    lang_pick: None,
                    launcher_lang: Lang::default(),
                    emojis: Arc::new(ChatEmojis::builtin()),
                    sub_servers: Arc::default(),
                    voice: None,
                    voice_speaking: None,
                    room_log: RoomLog::default(),
                    capes: false,
                }),
                next: AtomicU64::new(1),
                connected: AtomicBool::new(false),
                status: Mutex::new(None),
                host: Mutex::new(None),
                discord: Mutex::new(None),
                people: Mutex::new(None),
                lang: Mutex::new(None),
                emoji: Mutex::new(None),
                voice: Mutex::new(None),
                thumb: Mutex::new(None),
                room_chat: Mutex::new(None),
                capes: Mutex::new(None),
                typing: Mutex::new(GameTyping::default()),
                voice_shown: AtomicBool::new(false),
                share_quiet: Arc::new(AtomicBool::new(false)),
                missed_shown: AtomicBool::new(false),
                kinds_told: Mutex::new(Vec::new()),
                pictures: Arc::default(),
            }),
        }
    }

    fn lock(&self) -> MutexGuard<'_, Inner> {
        self.shared
            .inner
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    pub fn config(&self) -> OverlayConfig {
        self.lock().config.clone()
    }

    /// "Oyun içi katman" is on.
    pub fn enabled(&self) -> bool {
        self.lock().config.enabled
    }

    /// "Sohbette emoji seçici" is on (CHAT-EMOJI).
    pub fn emoji_enabled(&self) -> bool {
        self.lock().config.emoji
    }

    /// The mod is wanted in a game: for its panel, its emoji picker or both
    /// ([`OverlayConfig::wants_mod`]).
    pub fn wants_mod(&self) -> bool {
        self.lock().config.wants_mod()
    }

    /// CHAT-EMOJI: the server's chat emojis from now on (the content refresh brought Studio's
    /// list, or the built-in one while it has none). Running sessions hear a different list.
    pub fn set_emojis(&self, emojis: ChatEmojis) {
        let mut inner = self.lock();
        if *inner.emojis == emojis {
            return;
        }
        inner.emojis = Arc::new(emojis);
        let emojis = Arc::clone(&inner.emojis);
        inner.tell_others(None, || Msg::Emojis(Arc::clone(&emojis)));
    }

    /// Studio's sub-servers of Projects from now on (the content refresh), without those only
    /// testers see: a crew call from one of our games leads to the one it names, its command from
    /// this signed list and never from the call.
    pub fn set_sub_servers(&self, subs: Vec<SubServer>) {
        let mut inner = self.lock();
        if *inner.sub_servers == subs {
            return;
        }
        inner.sub_servers = Arc::new(subs);
        let subs = Arc::clone(&inner.sub_servers);
        inner.tell_others(None, || Msg::SubServers(Arc::clone(&subs)));
    }

    /// The emoji picker switched in the overlay's settings (CHAT-EMOJI): `sink` hands it to the
    /// launcher's page, which keeps it (and pushes its choices back).
    pub fn on_emoji(&self, sink: impl Fn(bool) + Send + Sync + 'static) {
        *self
            .shared
            .emoji
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner()) = Some(Arc::new(sink));
    }

    /// A session's mod switched the emoji picker: the choices here follow at once (the session's
    /// own already did, the other games' sessions hear it), then the page hears it. Only a running
    /// session counts.
    fn emoji_switched(&self, session: u64, on: bool) {
        {
            let mut inner = self.lock();
            if inner.session(session).is_none() || inner.config.emoji == on {
                return;
            }
            inner.config.emoji = on;
            let config = inner.config.clone();
            inner.tell_others(Some(session), || Msg::Config(config.clone()));
        }
        let sink = self
            .shared
            .emoji
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .clone();
        if let Some(sink) = sink {
            sink(on);
        }
    }

    /// OVL-LANG: the overlay's language: the player's pick in its settings, else the launcher's.
    /// The game starts in it ([`crate::LANG_ARG`]) and the launcher words everything it writes
    /// for the mod in it.
    pub fn language(&self) -> Lang {
        self.lock().language()
    }

    /// The language the player picked in the overlay's settings (`None`: they never did).
    pub fn language_pick(&self) -> Option<Lang> {
        self.lock().lang_pick
    }

    /// The pick as the launcher kept it ([`read_language_pick`]), at its start. Nobody hears it
    /// back.
    pub fn set_language_pick(&self, pick: Option<Lang>) {
        let mut inner = self.lock();
        let before = inner.language();
        inner.lang_pick = pick;
        Self::tell_language(&inner, before);
    }

    /// The launcher's own language, at its start and whenever the player changes it there: the
    /// overlay follows it while the player has picked none in the game.
    pub fn set_launcher_language(&self, lang: Lang) {
        let mut inner = self.lock();
        let before = inner.language();
        inner.launcher_lang = lang;
        Self::tell_language(&inner, before);
    }

    /// The running sessions hear the overlay's language when it is no longer `before`.
    fn tell_language(inner: &Inner, before: Lang) {
        let now = inner.language();
        if now != before {
            inner.tell_others(None, || Msg::Language(now));
        }
    }

    /// The language the player picks in the overlay's settings (OVL-LANG): `sink` keeps it
    /// ([`write_language_pick`]). The overlay speaks it at once.
    pub fn on_language(&self, sink: impl Fn(Lang) + Send + Sync + 'static) {
        *self
            .shared
            .lang
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner()) = Some(Arc::new(sink));
    }

    /// A session's mod picked the overlay's language: it holds from now on (the other games'
    /// sessions follow it, the sessions that start later too), then the launcher keeps it. Only a
    /// running session counts.
    fn language_picked(&self, session: u64, lang: Lang) {
        {
            let mut inner = self.lock();
            if inner.session(session).is_none() {
                return;
            }
            let before = inner.language();
            inner.lang_pick = Some(lang);
            if inner.language() != before {
                inner.tell_others(Some(session), || Msg::Language(lang));
            }
        }
        let sink = self
            .shared
            .lang
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .clone();
        if let Some(sink) = sink {
            sink(lang);
        }
    }

    /// The page's choices. The sessions running now follow them; turning the overlay off ends
    /// them (`bye{disabled}`), as does turning off the emoji picker of games that have only that.
    /// Returns whether anything changed.
    pub fn configure(&self, config: OverlayConfig) -> bool {
        let ended = {
            let mut inner = self.lock();
            if inner.config == config {
                return false;
            }
            // The panel of a running game cannot go away while it runs: switching it off ends the
            // session, as before. A game started with the emoji picker alone keeps its session
            // while the picker stays on.
            let panel_off = inner.config.enabled && !config.enabled;
            inner.config = config.clone();
            if panel_off || !config.wants_mod() {
                std::mem::take(&mut inner.sessions)
            } else {
                inner.tell_others(None, || Msg::Config(config.clone()));
                Vec::new()
            }
        };
        if !ended.is_empty() {
            tracing::info!("the in-game overlay was turned off during the game");
            self.recount_voice();
        }
        for running in ended {
            let _ = running.msgs.send(Msg::Stop {
                reason: ByeReason::Disabled,
                done: None,
            });
            self.report(running.id, false);
        }
        true
    }

    /// Hears whether a mod is connected (the launcher tells its page).
    pub fn on_status(&self, sink: impl Fn(OverlayStatus) + Send + Sync + 'static) {
        *self
            .shared
            .status
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner()) = Some(Arc::new(sink));
    }

    /// The mod in a running game is connected now.
    pub fn connected(&self) -> bool {
        self.shared.connected.load(Ordering::SeqCst)
    }

    /// A game session has a bridge now.
    pub fn active(&self) -> bool {
        !self.lock().sessions.is_empty()
    }

    /// Everything the friends feature tells the launcher's page goes to every game's session too.
    /// Without a game session it is dropped at once.
    pub fn on_social(&self, update: SocialUpdate) {
        let inner = self.lock();
        if inner.sessions.is_empty() {
            return;
        }
        match update {
            SocialUpdate::View(view) => {
                let view: Arc<_> = Arc::from(view);
                inner.tell_others(None, || Msg::View(Arc::clone(&view)));
            }
            SocialUpdate::Notice(notice) => inner.tell_others(None, || Msg::Notice(notice.clone())),
            SocialUpdate::Chat(change) => inner.tell_others(None, || Msg::Chat(change.clone())),
            // "Yazıyor…" (CHAT2): the sessions pass it on while the panel is open.
            SocialUpdate::Typing(typing) => inner.tell_others(None, || Msg::Typing(typing.clone())),
            // The player's own crew tag taken off by its crew's leader (TEAM6): the next view
            // greets the mod again without it (the panel's header drops the chip, OVL-UX); the
            // launcher's toast says why.
            SocialUpdate::TagOff(_) => {}
        }
    }

    /// A fresh bridge for a game about to start; the sessions of games already running stay
    /// (PLAY-AGAIN). The endpoint's two JVM arguments go on the game's command line.
    pub async fn start<S: SocialActions>(
        &self,
        social: S,
        launcher: impl Into<String>,
    ) -> io::Result<Endpoint> {
        self.open(social, launcher.into(), None).await
    }

    /// [`Overlay::start`] for a game that plays as the account `game` (its game name): the
    /// session vouches for that account only when a Projects server asks the game (SKIN1-O,
    /// codeless linking).
    pub async fn start_with_game<S: SocialActions>(
        &self,
        social: S,
        launcher: impl Into<String>,
        game: impl Into<String>,
    ) -> io::Result<Endpoint> {
        self.open(social, launcher.into(), Some(game.into())).await
    }

    async fn open<S: SocialActions>(
        &self,
        social: S,
        launcher: String,
        game: Option<String>,
    ) -> io::Result<Endpoint> {
        let (bridge, endpoint) = Bridge::bind().await?;
        let id = self.shared.next.fetch_add(1, Ordering::Relaxed);
        let (control, control_rx) = mpsc::unbounded_channel();
        let (events_tx, events) = mpsc::unbounded_channel();
        let (msgs, msgs_rx) = mpsc::unbounded_channel();
        let (config, worlds, lang, emojis, subs, voice, speaking, room_log, capes) = {
            let mut inner = self.lock();
            // The first game's session is the one world sharing follows, until the launcher names
            // another (`set_host`); a game started beside others sees no world sharing.
            if inner.sessions.is_empty() {
                inner.host = Some(id);
            }
            inner.sessions.push(Running {
                id,
                port: endpoint.port(),
                msgs: msgs.clone(),
                connected: false,
                voice: false,
                hello: None,
                kinds: Vec::new(),
            });
            (
                inner.config.clone(),
                inner.worlds_for(id),
                inner.language(),
                Arc::clone(&inner.emojis),
                Arc::clone(&inner.sub_servers),
                inner.voice.clone(),
                inner.voice_speaking.clone(),
                inner.room_log.clone(),
                inner.capes,
            )
        };
        // The game starts in the overlay's language (G2), with the panel and the emoji picker as
        // they are now (CHAT-EMOJI).
        let endpoint = endpoint
            .speaking(lang)
            .switched(config.enabled, config.emoji);
        let hub = self.clone();
        let connected: ConnectedFn = Arc::new(move |on| hub.report(id, on));
        let hub = self.clone();
        let host: HostSink = Arc::new(move |signal| hub.host_signal(id, signal));
        let hub = self.clone();
        let discord: DiscordFn = Arc::new(move |friend, url| hub.open_discord(friend, url));
        let hub = self.clone();
        let people: PeopleFn = Arc::new(move |change| hub.people_change(id, change));
        let hub = self.clone();
        let picked: LangFn = Arc::new(move |lang| hub.language_picked(id, lang));
        let hub = self.clone();
        let emoji: EmojiFn = Arc::new(move |on| hub.emoji_switched(id, on));
        let hub = self.clone();
        let act: VoiceActFn = Arc::new(move |press| hub.voice_act(press));
        let hub = self.clone();
        let thumb: ThumbFn = Arc::new(move |room, user, n| hub.voice_thumb(room, user, n));
        let hub = self.clone();
        let shown: ConnectedFn = Arc::new(move |on| hub.voice_report(id, on));
        let hub = self.clone();
        let kinds: KindsFn = Arc::new(move |kinds| hub.kinds_report(id, kinds));
        let hub = self.clone();
        let room_act: RoomChatActFn = Arc::new(move |act| hub.room_act(act));
        let hub = self.clone();
        let typing: ConnectedFn = Arc::new(move |on| hub.typing_report(id, on));
        let hub = self.clone();
        let who_wears: CapesFn = Arc::new(move |names| hub.who_wears(names));
        let session = Session::new(
            social,
            launcher,
            config,
            control,
            connected,
            host,
            worlds,
            game,
            discord,
            people,
            (lang, picked),
            (emojis, emoji),
            VoiceHooks {
                state: voice,
                speaking,
                act,
                shown,
                quiet: Arc::clone(&self.shared.share_quiet),
                thumb,
                room_log,
                room_act,
                typing,
            },
            Arc::clone(&self.shared.pictures),
            subs,
        )
        .with_kinds(kinds)
        .with_capes(capes, who_wears);
        tokio::spawn(bridge.serve(control_rx, events_tx));
        tokio::spawn(session.run(msgs_rx, events));
        tracing::info!(port = endpoint.port(), "in-game overlay bridge ready");
        Ok(endpoint)
    }

    /// "Bağlan" (a crew call, an invite, a plan), which the player chose and confirmed in the
    /// launcher: the running game joins `target` (`host[:port]`) through its overlay instead of
    /// starting again. Never call it on the launcher's own initiative (a reminder, a timer).
    ///
    /// Only Projects or an address a friend or crew shares right now, one at a time, and only with
    /// a mod that can (`connect` in its hello). [`ConnectOutcome::Unavailable`] when any of that
    /// fails or the game does not answer within [`CONNECT_WAIT`]: the caller then starts the game
    /// again as before.
    pub async fn connect_in_game(&self, target: &str) -> ConnectOutcome {
        self.connect(None, target.to_owned(), None, None).await
    }

    /// [`Overlay::connect_in_game`] for the game whose bridge is on `game` (PLAY-AGAIN: the one the
    /// player meant among several); `None`: the newest game. `sub`: the sub-server of Projects a
    /// call from one of our games waits on, by its id in Studio's list: the mod goes on to it
    /// after the lobby (one that is not listed: the lobby).
    pub async fn connect_in_game_at(
        &self,
        game: Option<u16>,
        target: &str,
        sub: Option<String>,
    ) -> ConnectOutcome {
        self.connect(game, target.to_owned(), None, sub).await
    }

    /// HOST1 (H12): "Katıl" on a friend's world while the game runs: the game moves to the
    /// launcher's own way to that world (`127.0.0.1:port`) and the mod shows `label` ("Arkadaş
    /// dünyası: Ayşe") instead of an address. The same rules as [`Overlay::connect_in_game`], and
    /// only with a mod whose hello lists `host`.
    pub async fn connect_world_in_game(&self, port: u16, label: String) -> ConnectOutcome {
        self.connect(None, format!("127.0.0.1:{port}"), Some(label), None)
            .await
    }

    /// [`Overlay::connect_world_in_game`] for the game whose bridge is on `game`; `None`: the
    /// newest game.
    pub async fn connect_world_in_game_at(
        &self,
        game: Option<u16>,
        port: u16,
        label: String,
    ) -> ConnectOutcome {
        self.connect(game, format!("127.0.0.1:{port}"), Some(label), None)
            .await
    }

    async fn connect(
        &self,
        game: Option<u16>,
        target: String,
        label: Option<String>,
        sub: Option<String>,
    ) -> ConnectOutcome {
        let msgs = {
            let inner = self.lock();
            let running = match game {
                Some(port) => inner.sessions.iter().find(|running| running.port == port),
                None => inner.sessions.last(),
            };
            match running {
                Some(running) => running.msgs.clone(),
                None => return ConnectOutcome::unavailable("no-overlay"),
            }
        };
        let (reply, answer) = oneshot::channel();
        let asked = Msg::Connect {
            target,
            label,
            sub,
            reply,
        };
        if msgs.send(asked).is_err() {
            return ConnectOutcome::unavailable("no-overlay");
        }
        match tokio::time::timeout(CONNECT_WAIT, answer).await {
            Ok(Ok(outcome)) => outcome,
            Ok(Err(_)) => ConnectOutcome::unavailable("no-overlay"),
            Err(_) => ConnectOutcome::unavailable("timeout"),
        }
    }

    /// Ends every running session: each mod hears `bye{reason}` (when it is still there) and the
    /// bridges close. Waits for that, at most [`STOP_WAIT`].
    pub async fn stop(&self, reason: ByeReason) {
        self.end(|_| true, reason).await;
    }

    /// [`Overlay::stop`] for the session of the bridge on `port` only (its game ended, its launch
    /// stopped): the other games' sessions are left alone.
    pub async fn stop_for(&self, port: u16, reason: ByeReason) {
        self.end(|running| running.port == port, reason).await;
    }

    async fn end(&self, which: impl Fn(&Running) -> bool, reason: ByeReason) {
        let ended: Vec<Running> = {
            let mut inner = self.lock();
            let (ended, kept) = std::mem::take(&mut inner.sessions)
                .into_iter()
                .partition(|running| which(running));
            inner.sessions = kept;
            ended
        };
        if !ended.is_empty() {
            self.recount_voice();
        }
        let mut closing = Vec::new();
        for running in ended {
            self.report(running.id, false);
            let (done, closed) = oneshot::channel();
            if running
                .msgs
                .send(Msg::Stop {
                    reason,
                    done: Some(done),
                })
                .is_ok()
            {
                closing.push(closed);
            }
        }
        if closing.is_empty() {
            return;
        }
        let _ = tokio::time::timeout(STOP_WAIT, async {
            for closed in closing {
                let _ = closed.await;
            }
        })
        .await;
    }

    /// HOST1 with several games (PLAY-AGAIN): world sharing follows the game whose bridge is on
    /// `port` from now on (`None`: no game; the launcher names the game that took over when the
    /// one it followed ended). The session that leaves the role sees no world sharing any more;
    /// the one that takes it gets what world sharing shows, and its mod's last hello is told to
    /// world sharing again.
    pub fn set_host(&self, port: Option<u16>) {
        let (left, took, hello, worlds) = {
            let mut inner = self.lock();
            let next = port.and_then(|port| {
                inner
                    .sessions
                    .iter()
                    .find(|running| running.port == port)
                    .map(|running| running.id)
            });
            if next == inner.host {
                return;
            }
            let left = inner
                .host
                .and_then(|id| inner.session(id))
                .map(|running| running.msgs.clone());
            inner.host = next;
            let took = next.and_then(|id| inner.session(id));
            (
                left,
                took.map(|running| running.msgs.clone()),
                took.and_then(|running| running.hello.clone()),
                inner.worlds.clone(),
            )
        };
        if let Some(left) = left {
            let _ = left.send(Msg::Worlds(WorldsShown::default()));
        }
        if let Some(took) = took {
            let _ = took.send(Msg::Worlds(worlds));
        }
        if let Some(hello) = hello {
            self.tell_host(hello);
        }
    }

    /// The port of the session world sharing follows, while it runs.
    pub fn host_port(&self) -> Option<u16> {
        let inner = self.lock();
        inner
            .host
            .and_then(|id| inner.session(id))
            .map(|running| running.port)
    }

    /// World sharing (HOST1) hears the running game's mod: its hello (whether it hosts), its
    /// `host-*` frames, an in-game "Katıl" on a world invite, and its going.
    pub fn on_host(&self, sink: impl Fn(HostSignal) + Send + Sync + 'static) {
        *self
            .shared
            .host
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner()) = Some(Arc::new(sink));
    }

    /// "Discord'dan mesaj at" from the game's friend menu (OVL-UX): `sink` opens a friend's
    /// profile (their Discord user id, their web profile) the launcher's own way.
    pub fn on_discord(&self, sink: impl Fn(String, String) + Send + Sync + 'static) {
        *self
            .shared
            .discord
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner()) = Some(Arc::new(sink));
    }

    /// OVL-AVATARS: how people's pictures are fetched (the launcher's HTTP client; only addresses on
    /// `pl_content::LAUNCHER_IMAGE_HOSTS` are asked for, and only bytes up to
    /// [`crate::avatar::MAX_SOURCE`] are used). Without it the faces keep their letters, presets aside.
    pub fn on_pictures<F, Fut>(&self, fetch: F)
    where
        F: Fn(String) -> Fut + Send + Sync + 'static,
        Fut: std::future::Future<Output = Option<Vec<u8>>> + Send + 'static,
    {
        self.shared
            .pictures
            .set_fetch(crate::avatar::fetch_fn(fetch));
    }

    /// CREW-CAPE: who wears which crew cape. `who` gets the players a game sees (their names as the
    /// game has them, [`crate::capes::MAX_ASKED`] at most) and answers the ones who wear a cape, by
    /// the name it was asked with, each with its finished picture; anyone it leaves out wears none.
    /// It is asked once about a player per game connection, so it answers from the newest list it
    /// has and says [`Self::capes_changed`] when it has a newer one (also after a list it could not
    /// get at first).
    pub fn on_capes<F, Fut>(&self, who: F)
    where
        F: Fn(Vec<String>) -> Fut + Send + Sync + 'static,
        Fut: std::future::Future<Output = HashMap<String, Cape>> + Send + 'static,
    {
        *self
            .shared
            .capes
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner()) =
            Some(Arc::new(move |names| -> CapesFuture {
                Box::pin(who(names))
            }));
    }

    /// Asks the launcher who of `names` wears a cape; none while the app did not wire it.
    fn who_wears(&self, names: Vec<String>) -> Option<CapesFuture> {
        let sink = self
            .shared
            .capes
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .clone();
        sink.map(|sink| sink(names))
    }

    /// CREW-CAPE: the launcher's switch (off until this says otherwise). The games running now
    /// follow it at once. It alone brings no mod into a game ([`OverlayConfig::wants_mod`]).
    pub fn set_capes(&self, on: bool) {
        let mut inner = self.lock();
        if inner.capes != on {
            inner.capes = on;
            inner.tell_others(None, || Msg::Capes(on));
        }
    }

    /// CREW-CAPE: who wears what changed (a newer list, the player's own choice): the games ask
    /// again about the players they see.
    pub fn capes_changed(&self) {
        self.lock().tell_others(None, || Msg::CapesChanged);
    }

    /// Favourites and "Çevrimiçi olunca bildir" changed from the game's person menu (OVL-UX2):
    /// `sink` hands them to the launcher's page, which keeps them (and pushes its choices back).
    pub fn on_people(&self, sink: impl Fn(PeopleChange) + Send + Sync + 'static) {
        *self
            .shared
            .people
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner()) = Some(Arc::new(sink));
    }

    /// A session's mod changed a friend's mark: the choices here follow at once (the other games'
    /// sessions hear them, the sessions that start later too, and the page pushing the same choices
    /// back changes nothing), then the page hears it. Only a running session counts.
    fn people_change(&self, session: u64, change: PeopleChange) {
        {
            let mut inner = self.lock();
            if inner.session(session).is_none() {
                return;
            }
            let notify = &mut inner.config.notify;
            let marked = match &change {
                PeopleChange::Favorite { friend, on } => {
                    notify.set_favorite(friend, *on);
                    true
                }
                PeopleChange::Alert { friend, on } => {
                    notify.online_alerts.insert(friend.clone(), *on);
                    true
                }
                // OVL-SOC 2: the page changes the status; every game hears it in the next view.
                PeopleChange::Status { .. } => false,
                // OVL-SOC2: a notification switch from the overlay's settings.
                PeopleChange::Notify { key, on } => {
                    match key.as_str() {
                        "favoritesOnline" => notify.favorites_online = *on,
                        "favoritesProjects" => notify.favorites_projects = *on,
                        "crewCalls" => notify.crew_calls = *on,
                        "crewChat" => notify.crew_chat = *on,
                        "joinRequests" => notify.join_requests = *on,
                        _ => {}
                    }
                    true
                }
            };
            if marked {
                let config = inner.config.clone();
                inner.tell_others(Some(session), || Msg::Config(config.clone()));
            }
        }
        let sink = self
            .shared
            .people
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .clone();
        if let Some(sink) = sink {
            sink(change);
        }
    }

    /// Hands a friend's Discord profile to the launcher's opener; false without one.
    fn open_discord(&self, friend: &str, url: &str) -> bool {
        let sink = self
            .shared
            .discord
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .clone();
        sink.is_some_and(|sink| {
            sink(friend.to_owned(), url.to_owned());
            true
        })
    }

    /// HOST1: frames for the mod of the game world sharing follows (H5, H8, H10, H11, H14),
    /// dropped unless its hello lists `host`. Only right after the player's own press, or for a
    /// security event (H16).
    pub fn host_send(&self, frames: Vec<ToGame>) {
        let inner = self.lock();
        if let Some(running) = inner.host.and_then(|id| inner.session(id)) {
            let _ = running.msgs.send(Msg::Host(frames));
        }
    }

    /// HOST1: what the game world sharing follows shows of it (H2, H13): the friends who invited
    /// the player to their open world, and whether the player may open theirs now. Kept for the
    /// sessions that start later.
    pub fn set_worlds(&self, worlds: WorldsShown) {
        let msgs = {
            let mut inner = self.lock();
            if inner.worlds == worlds {
                return;
            }
            inner.worlds = worlds.clone();
            inner
                .host
                .and_then(|id| inner.session(id))
                .map(|running| running.msgs.clone())
        };
        if let Some(msgs) = msgs {
            let _ = msgs.send(Msg::Worlds(worlds));
        }
    }

    /// A session's mod said something to world sharing: only the session it follows counts (also
    /// its going after the hub took it away). Every session's hello is kept, for the day its game
    /// becomes the one world sharing follows.
    fn host_signal(&self, session: u64, signal: HostSignal) {
        let counts = {
            let mut inner = self.lock();
            if let Some(running) = inner.sessions.iter_mut().find(|r| r.id == session) {
                match &signal {
                    HostSignal::Connected { .. } => running.hello = Some(signal.clone()),
                    HostSignal::Gone => running.hello = None,
                    _ => {}
                }
            }
            inner.host == Some(session)
        };
        if counts {
            self.tell_host(signal);
        }
    }

    /// Hands `signal` to world sharing.
    fn tell_host(&self, signal: HostSignal) {
        let sink = self
            .shared
            .host
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .clone();
        if let Some(sink) = sink {
            sink(signal);
        }
    }

    // --- voice chat (VOICE-O) ----------------------------------------------------------------------

    /// The launcher's voice chat, for the game's presses: `sink` carries a press out (one it does
    /// at once before it returns, so two quick ones keep their order) and answers how it went.
    pub fn on_voice(&self, sink: impl Fn(VoiceAct) -> VoiceFuture + Send + Sync + 'static) {
        *self
            .shared
            .voice
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner()) = Some(Arc::new(sink));
    }

    /// Voice chat's state after a change (the app's `Platform::state`): kept for the games that
    /// start later, and every running game's session hears it. `ring_in_game`: the launcher's
    /// window is away, so nothing of the launcher's rings for a ring and the game's card does.
    pub fn set_voice(&self, state: &VoiceState, ring_in_game: bool) {
        let mut inner = self.lock();
        let state = Arc::new(state.clone());
        inner.voice = Some((Arc::clone(&state), ring_in_game));
        // The state's own speaking flags are the newest now.
        inner.voice_speaking = None;
        // SQOL-O: the room chat's messages go with their room.
        inner
            .room_log
            .keep_room(state.room.as_ref().map(|room| room.id.as_str()));
        inner.tell_others(None, || Msg::Voice(Arc::clone(&state), ring_in_game));
    }

    /// SQOL-O: the voice room chat's news (the app's `Platform::voice_chat`: a message, one taken
    /// away, the whole log anew): kept for the games that start later, and every running game's
    /// session hears it.
    pub fn room_chat(&self, event: &VoiceChatEvent) {
        let mut inner = self.lock();
        inner.room_log.apply(event);
        if !inner.sessions.is_empty() {
            inner.tell_others(None, || Msg::RoomChat(event.clone()));
        }
    }

    /// SQOL-O: the launcher's voice chat, for the game's room chat requests: `sink` sends, deletes
    /// or reports and answers how it went (a deletion's and a report's as
    /// [`crate::rchat::answer_of`] makes them).
    pub fn on_room_chat(
        &self,
        sink: impl Fn(RoomChatAct) -> RoomChatFuture + Send + Sync + 'static,
    ) {
        *self
            .shared
            .room_chat
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner()) = Some(Arc::new(sink));
    }

    /// SQOL-O: a text field in a running game has the keyboard now (its overlay said so within
    /// `crate::typing::HOLD`): the launcher's single-key voice shortcuts rest, as they do while one of
    /// its own text fields has it. Cheap: read on every key the voice shortcuts watch.
    pub fn game_typing(&self) -> bool {
        self.shared
            .typing
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .typing_at(std::time::Instant::now())
    }

    /// A session says whether a text field in its game has the keyboard.
    fn typing_report(&self, session: u64, on: bool) {
        self.shared
            .typing
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .set(session, on, std::time::Instant::now());
    }

    /// Hands a room chat request to the launcher's voice chat; none while the app did not wire it.
    fn room_act(&self, act: RoomChatAct) -> Option<RoomChatFuture> {
        let sink = self
            .shared
            .room_chat
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .clone();
        sink.map(|sink| sink(act))
    }

    /// Who speaks now (the app's `Platform::speaking`; changes only, at most ten a second): kept
    /// for the games that start later, and every running game's session hears it.
    pub fn voice_speaking(&self, speaking: &VoiceSpeaking) {
        let mut inner = self.lock();
        inner.voice_speaking = Some(speaking.clone());
        inner.tell_others(None, || Msg::Speaking(speaking.clone()));
    }

    /// A voice chat moment worth a note (the app's `Platform::notice`). Without a game it is
    /// dropped at once.
    pub fn voice_notice(&self, notice: &VoiceNotice) {
        let inner = self.lock();
        if !inner.sessions.is_empty() {
            inner.tell_others(None, || Msg::VoiceNotice(notice.clone()));
        }
    }

    /// OVL-SHARE: whether the player shares and hides notifications while sharing (the app's
    /// `Platform::share_privacy`): while the game is in a share, cards keep their words to
    /// themselves.
    pub fn share_privacy(&self, quiet: bool) {
        // Read when a card goes out: nothing to tell the sessions now.
        self.shared.share_quiet.store(quiet, Ordering::SeqCst);
    }

    /// OVL-SHARE: a screen sharing moment worth a note (the app's `Platform::share_notice`, and a
    /// refusal of the game's "Oyunu paylaş"). Without a game it is dropped at once.
    pub fn share_notice(&self, notice: &ShareNotice) {
        let inner = self.lock();
        if !inner.sessions.is_empty() {
            inner.tell_others(None, || Msg::ShareNotice(notice.clone()));
        }
    }

    /// A game's mod shows voice chat now: its cards stand in for the launcher's own notifications
    /// of rings, removals and a moderator's mute.
    pub fn shows_voice(&self) -> bool {
        self.shared.voice_shown.load(Ordering::SeqCst)
    }

    /// Hands a press to the launcher's voice chat; none while the app did not wire it.
    fn voice_act(&self, act: VoiceAct) -> Option<VoiceFuture> {
        let sink = self
            .shared
            .voice
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .clone();
        sink.map(|sink| sink(act))
    }

    /// SHARE-LIVE: the launcher's still pictures for the game's hover card: `sink` answers one
    /// for share `n` of a sharer in a room (the same as the launcher's own `share_thumb`).
    pub fn on_thumb(
        &self,
        sink: impl Fn(String, String, u8) -> crate::voice::ThumbFuture + Send + Sync + 'static,
    ) {
        *self
            .shared
            .thumb
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner()) = Some(Arc::new(sink));
    }

    /// Asks the launcher for a still picture; none while the app did not wire it.
    fn voice_thumb(&self, room: String, user: String, n: u8) -> Option<crate::voice::ThumbFuture> {
        let sink = self
            .shared
            .thumb
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .clone();
        sink.map(|sink| sink(room, user, n))
    }

    /// A session says whether its mod shows voice chat (a session already gone cannot).
    fn voice_report(&self, session: u64, shown: bool) {
        {
            let mut inner = self.lock();
            match inner
                .sessions
                .iter_mut()
                .find(|running| running.id == session)
            {
                Some(running) => running.voice = shown,
                None if shown => return,
                None => {}
            }
        }
        self.recount_voice();
    }

    /// Whether any running game's mod shows voice chat, after sessions came or went.
    fn recount_voice(&self) {
        // Stored under the lock: two sessions reporting at once leave the last count standing.
        let inner = self.lock();
        let any = inner.sessions.iter().any(|running| running.voice);
        self.shared.voice_shown.store(any, Ordering::SeqCst);
    }

    /// A session says whether its mod is connected (the hub itself, `false`, for a session it just
    /// took away). The page hears whether any game's mod is connected; a session already gone
    /// cannot connect.
    fn report(&self, session: u64, connected: bool) {
        let connected = {
            let mut inner = self.lock();
            match inner
                .sessions
                .iter_mut()
                .find(|running| running.id == session)
            {
                Some(running) => running.connected = connected,
                None if connected => return,
                None => {}
            }
            inner.sessions.iter().any(|running| running.connected)
        };
        if self.shared.connected.swap(connected, Ordering::SeqCst) == connected {
            return;
        }
        self.tell_status(true);
    }

    /// OVL-SOC2: a session says which notice kinds its game shows as cards now (none: its mod
    /// went). The page hears every connected game's together when they changed.
    fn kinds_report(&self, session: u64, kinds: Vec<&'static str>) {
        let missed = {
            let mut inner = self.lock();
            // Only a connected game's change is news now: one connecting or going is told with its connection.
            let told = match inner
                .sessions
                .iter_mut()
                .find(|running| running.id == session)
            {
                Some(running) => {
                    running.kinds = kinds;
                    running.connected
                }
                None if !kinds.is_empty() => return,
                None => false,
            };
            let missed = inner
                .sessions
                .iter()
                .any(|running| running.kinds.contains(&"voiceMissed"));
            (missed, told)
        };
        let (missed, told) = missed;
        self.shared.missed_shown.store(missed, Ordering::SeqCst);
        if told {
            self.tell_status(false);
        }
    }

    /// The page hears whether a game's mod is connected and the kinds its cards stand in for, when
    /// either changed since it last heard (`connected_changed`: the caller saw it change).
    fn tell_status(&self, connected_changed: bool) {
        let status = {
            let inner = self.lock();
            let mut kinds: Vec<String> = Vec::new();
            for kind in inner
                .sessions
                .iter()
                .flat_map(|running| running.kinds.iter())
            {
                if !kinds.iter().any(|known| known == kind) {
                    kinds.push((*kind).to_owned());
                }
            }
            kinds.sort();
            OverlayStatus {
                connected: self.shared.connected.load(Ordering::SeqCst),
                kinds,
            }
        };
        {
            let mut told = self
                .shared
                .kinds_told
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner());
            if !connected_changed && *told == status.kinds {
                return;
            }
            told.clone_from(&status.kinds);
        }
        let sink = self
            .shared
            .status
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .clone();
        if let Some(sink) = sink {
            sink(status);
        }
    }

    /// OVL-SOC2: a game's mod shows missed calls as cards now: the launcher's own notification of
    /// one stays quiet.
    pub fn shows_missed(&self) -> bool {
        self.shared.missed_shown.load(Ordering::SeqCst)
    }

    /// OVL-SOC2: the kinds connected games show as cards now (the page asks at its start).
    pub fn shown_kinds(&self) -> Vec<String> {
        self.shared
            .kinds_told
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .clone()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_config_reads_the_pages_json_and_defaults_to_on() {
        let config: OverlayConfig = serde_json::from_str("{}").unwrap();
        assert_eq!(config, OverlayConfig::default());
        assert!(config.enabled && !config.notify.crew_chat && config.notify.crew_calls);
        let config: OverlayConfig = serde_json::from_str(
            r#"{"enabled":false,"reducedMotion":true,"notify":{"crewChat":true},"later":1}"#,
        )
        .unwrap();
        assert!(!config.enabled && config.reduced_motion && config.notify.crew_chat);
        // CHAT-EMOJI: a file from before the emoji picker has it on; the mod is wanted for it.
        assert!(config.emoji && config.wants_mod());
        // DIALOG-FOCUS: the page's push names its tweaks; one that names none has them on.
        let config: OverlayConfig =
            serde_json::from_str(r#"{"enabled":false,"emoji":false}"#).unwrap();
        assert!(config.tweaks.dialog_focus && config.wants_mod());
        let config: OverlayConfig = serde_json::from_value(serde_json::json!({
            "enabled": false,
            "emoji": false,
            "tweaks": {
                "dialogFocus": false,
                "passwordEye": false,
                "tooltipFit": false,
                "dialogWheel": false,
            },
        }))
        .unwrap();
        assert!(!config.wants_mod());
        // TIP-EYE: a push that does not name a tweak has it on (the page names every one).
        let config: OverlayConfig = serde_json::from_str(
            r#"{"enabled":false,"emoji":false,"tweaks":{"dialogFocus":false}}"#,
        )
        .unwrap();
        assert!(config.tweaks.password_eye && config.tweaks.tooltip_fit && config.wants_mod());
        // DIALOG-WHEEL: the same for a push from before the wheel's tweak.
        let config: OverlayConfig = serde_json::from_str(
            r#"{"enabled":false,"emoji":false,"tweaks":{"dialogFocus":false,"passwordEye":false,"tooltipFit":false}}"#,
        )
        .unwrap();
        assert!(config.tweaks.dialog_wheel && config.wants_mod());
    }

    #[test]
    fn a_tweak_alone_wants_the_mod() {
        let config = OverlayConfig {
            enabled: false,
            emoji: false,
            ..OverlayConfig::default()
        };
        assert!(config.wants_mod(), "the third mode: tweaks only");
        let config = OverlayConfig {
            tweaks: ClientTweaks::OFF,
            ..config
        };
        assert!(!config.wants_mod());
    }

    #[test]
    fn a_saved_file_from_before_the_tweaks_keeps_a_mod_taken_out_out() {
        // Both switches off: the player took the mod out of their games (or the crash help did).
        let config = OverlayConfig::from_saved(br#"{"enabled":false,"emoji":false}"#).unwrap();
        assert_eq!(config.tweaks, ClientTweaks::OFF);
        assert!(!config.wants_mod());
        // Either one on: the tweaks come with their defaults.
        let config = OverlayConfig::from_saved(br#"{"enabled":false,"emoji":true}"#).unwrap();
        assert_eq!(config.tweaks, ClientTweaks::ON);
        let config = OverlayConfig::from_saved(br#"{"enabled":true}"#).unwrap();
        assert_eq!(config.tweaks, ClientTweaks::ON);
        // A file that names them keeps them as they are, the tweak alone too.
        let alone = OverlayConfig {
            enabled: false,
            emoji: false,
            ..OverlayConfig::default()
        };
        let saved = serde_json::to_vec(&alone).unwrap();
        assert_eq!(OverlayConfig::from_saved(&saved), Some(alone));
        let off = OverlayConfig {
            tweaks: ClientTweaks::OFF,
            ..OverlayConfig::default()
        };
        let saved = serde_json::to_vec(&off).unwrap();
        assert_eq!(OverlayConfig::from_saved(&saved), Some(off));
        // Unreadable: none (the launcher's defaults).
        assert_eq!(OverlayConfig::from_saved(b"{"), None);
        assert_eq!(OverlayConfig::from_saved(b"null"), None);
    }

    #[test]
    fn a_tweak_a_saved_file_does_not_name_stays_off_for_a_mod_taken_out() {
        // TIP-EYE: a file from DIALOG-FOCUS names its one tweak. Both switches off: the newer
        // tweaks start off, so the jar stays out of the games it was taken out of.
        let config = OverlayConfig::from_saved(
            br#"{"enabled":false,"emoji":false,"tweaks":{"dialogFocus":false}}"#,
        )
        .unwrap();
        assert_eq!(config.tweaks, ClientTweaks::OFF);
        assert!(!config.wants_mod());
        // The tweak it names keeps the player's choice; the newer ones still start off.
        let config = OverlayConfig::from_saved(
            br#"{"enabled":false,"emoji":false,"tweaks":{"dialogFocus":true}}"#,
        )
        .unwrap();
        assert_eq!(
            config.tweaks,
            ClientTweaks {
                dialog_focus: true,
                ..ClientTweaks::OFF
            }
        );
        // Either switch on: the newer tweaks come with their default.
        let config = OverlayConfig::from_saved(
            br#"{"enabled":true,"emoji":false,"tweaks":{"dialogFocus":false}}"#,
        )
        .unwrap();
        assert_eq!(
            config.tweaks,
            ClientTweaks {
                dialog_focus: false,
                ..ClientTweaks::ON
            }
        );
        // DIALOG-WHEEL: a file from TIP-EYE names three tweaks. Both switches off: the wheel's
        // starts off, the three keep the player's choice.
        let config = OverlayConfig::from_saved(
            br#"{"enabled":false,"emoji":false,"tweaks":{"dialogFocus":true,"passwordEye":true,"tooltipFit":true}}"#,
        )
        .unwrap();
        assert_eq!(
            config.tweaks,
            ClientTweaks {
                dialog_wheel: false,
                ..ClientTweaks::ON
            }
        );
        // A file that names every tweak keeps them as they are, any mix.
        let mixed = OverlayConfig {
            enabled: false,
            emoji: false,
            tweaks: ClientTweaks {
                password_eye: false,
                ..ClientTweaks::ON
            },
            ..OverlayConfig::default()
        };
        let saved = serde_json::to_vec(&mixed).unwrap();
        assert_eq!(OverlayConfig::from_saved(&saved), Some(mixed));
    }

    #[test]
    fn the_overlays_language_is_the_players_pick_else_the_launchers() {
        let overlay = Overlay::new(OverlayConfig::default());
        assert_eq!(overlay.language(), Lang::Tr);
        overlay.set_launcher_language(Lang::En);
        assert_eq!(overlay.language(), Lang::En, "it follows the launcher");
        assert_eq!(overlay.language_pick(), None);
        overlay.set_language_pick(Some(Lang::Tr));
        assert_eq!(overlay.language(), Lang::Tr);
        overlay.set_launcher_language(Lang::Tr);
        overlay.set_launcher_language(Lang::En);
        assert_eq!(
            overlay.language(),
            Lang::Tr,
            "a pick holds, whatever the launcher speaks"
        );
        overlay.set_language_pick(None);
        assert_eq!(overlay.language(), Lang::En);
    }

    #[test]
    fn the_pick_is_kept_in_the_data_folder() {
        let dir = tempfile::tempdir().unwrap();
        assert_eq!(read_language_pick(dir.path()), None, "never picked");
        write_language_pick(dir.path(), Some(Lang::En)).unwrap();
        assert_eq!(read_language_pick(dir.path()), Some(Lang::En));
        assert_eq!(
            std::fs::read_to_string(dir.path().join(LANGUAGE_FILE)).unwrap(),
            "en"
        );
        write_language_pick(dir.path(), Some(Lang::Tr)).unwrap();
        assert_eq!(read_language_pick(dir.path()), Some(Lang::Tr));
        write_language_pick(dir.path(), None).unwrap();
        assert_eq!(read_language_pick(dir.path()), None);
        std::fs::write(dir.path().join(LANGUAGE_FILE), "\u{0}garbage").unwrap();
        assert_eq!(
            read_language_pick(dir.path()),
            None,
            "unreadable: the launcher's"
        );
        assert!(!dir.path().join("overlay-language.tmp").exists());
    }

    #[test]
    fn configure_says_whether_anything_changed() {
        let overlay = Overlay::new(OverlayConfig::default());
        assert!(!overlay.configure(OverlayConfig::default()));
        let off = OverlayConfig {
            enabled: false,
            ..OverlayConfig::default()
        };
        assert!(overlay.configure(off.clone()));
        assert!(!overlay.enabled());
        assert_eq!(overlay.config(), off);
        // Without a game nothing runs, and updates are dropped.
        assert!(!overlay.active() && !overlay.connected());
        overlay.on_social(SocialUpdate::Notice(
            pl_social::SocialNotice::SignedOutRemotely,
        ));
    }
}
