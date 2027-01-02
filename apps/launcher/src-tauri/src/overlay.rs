//! The in-game overlay (OVL2, OVL-B): the player's choices, kept in the data folder so the starts
//! before the page asks follow them too; the mod's jars, shipped with the launcher, and for the
//! Minecraft versions those leave out the signed content's (OVL-AUTO, fetched when a start needs
//! one); one bridge per game start; what the page hears.
//!
//! The logic lives in `pl_overlay` (tested there): this module wires it to the app. Right before a
//! game starts, the instance gets the jar for its Minecraft version while "Oyun içi katman" or
//! "Sohbette emoji seçici" (CHAT-EMOJI) is on and it is a Fabric instance the mod supports,
//! official pack or not ([`prepare_mod`]), and then a bridge ([`for_launch`]); the game's exit,
//! "Oyun açılınca launcher: Kapansın", quitting and the switches going off end it. With only the
//! emoji picker on, the mod runs the picker alone. The mod's client tweaks (DIALOG-FOCUS) bring
//! the jar too, and reach the game on their own launch property ([`tweaks_arg`]), bridge or not.
//! Between games the overlay costs nothing.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, OnceLock};
use std::time::Duration;

use pl_content::{ContentSnapshot, LauncherItems, RootIndex};
use pl_mc::addons::{AddonInstallOptions, Addons};
use pl_mc::gamefiles::ImportKind;
use pl_mc::instance::Instance;
use pl_mc::loaders::LoaderKind;
use pl_mc::modrinth::ModrinthResolveTarget;
use pl_net::CancellationToken;
use pl_overlay::fabric_wait::Watched;
use pl_overlay::install::{BUNDLE_DIR, Bundle, ContentJar, Jars, Outcome, Pick, Request};
use pl_overlay::protocol::{ByeReason, PROTO};
use pl_overlay::{ClientTweaks, ConnectOutcome, Endpoint, Overlay, OverlayConfig};
use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager, State};

use crate::state::AppState;

/// The page hears whether the mod in the running game is connected (`OverlayStatus`): while it
/// is, its toasts stand in for the system notifications of the same events.
pub const STATUS_EVENT: &str = "overlay-status";
/// The switch changed without the page (the crash help's "Bu modu kapat" on the overlay).
pub const ENABLED_EVENT: &str = "overlay-enabled";
/// A friend's favourite or "Çevrimiçi olunca bildir" changed from the game's person menu
/// (`PeopleChange`, OVL-UX2): the page keeps those marks, as its own buttons would.
pub const PEOPLE_EVENT: &str = "overlay-people";
/// The chat's emoji picker was switched in the overlay's settings (CHAT-EMOJI): the page keeps the
/// switch, which its Settings → Genel shows too.
pub const EMOJI_EVENT: &str = "overlay-emoji";
/// The client tweaks' switches changed without the page (DIALOG-FOCUS; the crash help's "Bu modu
/// kapat" takes them off with the rest of the mod): the page keeps them (`ClientTweaks`).
pub const TWEAKS_EVENT: &str = "overlay-tweaks";
/// The choices, in the data folder.
const CONFIG_FILE: &str = "overlay.json";
/// FABRIC-PART: the wait for the Fabric API the overlay's jar needs follows its progress: a
/// download with no new byte for this long is stuck, and the game starts without the overlay this
/// time.
const FABRIC_API_STALL: Duration = Duration::from_secs(15);
/// The most a start waits for Fabric API however steadily it moves (a slow line still gets it).
const FABRIC_API_TOTAL: Duration = Duration::from_secs(150);
/// How long a start waits for the chat emoji list of a newer content index (CHAT-EMOJI): past it,
/// the game starts with the list the launcher has, and the newer one follows into the game.
const EMOJI_WAIT: Duration = Duration::from_secs(3);
/// How long a start waits for the signed content's overlay jar (OVL-AUTO, ~1 MB): past it, the
/// game starts without the overlay this time.
const JAR_WAIT: Duration = Duration::from_secs(20);

/// Whether the mod is wanted ("Oyun içi katman", "Sohbette emoji seçici" or a client tweak), for
/// the code that plans pack syncs far from the app state (the mod center, repairs, version
/// switches, background preparation). Follows the hub's settings.
static ENABLED: AtomicBool = AtomicBool::new(true);

/// CHAT-EMOJI: the newest content index applied whose chat emojis the overlay does not have yet
/// ([`content_applied`], [`sync_emojis`]).
static EMOJI_INDEX: Mutex<Option<RootIndex>> = Mutex::new(None);

/// The jars this build ships, read once at the start ([`load_bundle`]).
static BUNDLE: OnceLock<Option<Bundle>> = OnceLock::new();

/// OVL-AUTO: the signed content's jars this launcher may use, from the newest applied index while
/// its `features.overlayJars` is on (else none): they cover the versions the shipped ones leave out.
static CONTENT_JARS: Mutex<Vec<ContentJar>> = Mutex::new(Vec::new());

/// SQOL-O: the hub, for the voice shortcuts' watch (its own thread, no app state there).
static HUB: OnceLock<Overlay> = OnceLock::new();

/// SQOL-O: a text field in a running game has the keyboard now, as its overlay says (the game's
/// side of `voice_typing`): the voice shortcuts' watch leaves single keys without Ctrl, Alt or Shift
/// alone meanwhile. A word that is not said again stops counting by itself (`pl_overlay`'s hold).
/// Windows only: the voice input's raw key watch reads it there (`voice::input`).
#[cfg(windows)]
pub fn game_typing() -> bool {
    HUB.get().is_some_and(Overlay::game_typing)
}

fn bundle() -> Option<&'static Bundle> {
    BUNDLE.get().and_then(Option::as_ref)
}

/// The crew capes' agent this build ships, with its SHA-1 (`crate::capes::agent`).
pub(crate) fn cape_agent() -> Option<(Vec<u8>, &'static str)> {
    bundle().and_then(Bundle::read_agent)
}

fn content_jars() -> Vec<ContentJar> {
    CONTENT_JARS
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .clone()
}

/// The overlay with the choices saved in `root` (or the defaults). Status changes reach the page.
/// Reads the shipped jars' index too.
pub fn create(app: &AppHandle, root: &Path) -> Overlay {
    let _ = BUNDLE.set(load_bundle(app));
    // A file from before the client tweaks keeps a mod the player took out of their games out.
    let config: OverlayConfig = std::fs::read(root.join(CONFIG_FILE))
        .ok()
        .and_then(|bytes| OverlayConfig::from_saved(&bytes))
        .unwrap_or_default();
    ENABLED.store(config.wants_mod(), Ordering::Relaxed);
    let overlay = Overlay::new(config);
    let _ = HUB.set(overlay.clone());
    // The overlay's language (OVL-LANG): the one the player picked in its settings, kept here in
    // the data folder for every install and game, else the launcher's own (it follows changes).
    overlay.set_launcher_language(pl_lang::Lang::current());
    overlay.set_language_pick(pl_overlay::read_language_pick(root));
    let kept = root.to_path_buf();
    overlay.on_language(move |lang| {
        if let Err(error) = pl_overlay::write_language_pick(&kept, Some(lang)) {
            tracing::warn!(%error, "the overlay's language pick was not kept");
        }
    });
    let emitter = app.clone();
    overlay.on_status(move |status| {
        let _ = emitter.emit(STATUS_EVENT, status);
    });
    // Favourites and "Çevrimiçi olunca bildir" from the game's person menu (OVL-UX2): the page keeps
    // them, so it hears the change awake (a resting page is woken for it on the main thread), and
    // the data folder's copy follows for the starts before the page pushes its choices again.
    let emitter = app.clone();
    overlay.on_people(move |change| {
        if let Some(state) = emitter.try_state::<AppState>() {
            save(&state.root, &state.overlay.config());
        }
        let main = emitter.clone();
        let _ = emitter.run_on_main_thread(move || {
            crate::webview_rest::wake_if_suspended(&main, "overlay-people");
            let _ = main.emit(PEOPLE_EVENT, change);
        });
    });
    // The chat's emoji picker switched in the overlay's settings (CHAT-EMOJI): the data folder's
    // copy follows at once, and the page (which keeps the switch) hears it awake.
    let emitter = app.clone();
    overlay.on_emoji(move |on| {
        if let Some(state) = emitter.try_state::<AppState>() {
            let config = state.overlay.config();
            ENABLED.store(config.wants_mod(), Ordering::Relaxed);
            save(&state.root, &config);
        }
        let main = emitter.clone();
        let _ = emitter.run_on_main_thread(move || {
            crate::webview_rest::wake_if_suspended(&main, "overlay-emoji");
            let _ = main.emit(EMOJI_EVENT, on);
        });
    });
    // "Discord'dan mesaj at" from the game's friend menu (OVL-UX): the profile in the Discord app
    // when it is installed, else the web profile (`https://` only), as the page's button does.
    overlay.on_discord(|id, url| {
        tauri::async_runtime::spawn_blocking(move || {
            let in_app = pl_desktop::discord::open_profile_in_app(&id, |link| {
                tauri_plugin_opener::open_url(link, None::<&str>).is_ok()
            });
            if !in_app
                && url.starts_with("https://")
                && let Err(error) = tauri_plugin_opener::open_url(&url, None::<&str>)
            {
                tracing::warn!(%error, "could not open a friend's Discord profile");
            }
        });
    });
    // People's pictures on the game's faces (OVL-AVATARS): fetched once each (pl_overlay keeps
    // them, and asks only the launcher's picture hosts) by a client of their own that follows no
    // redirect, so nothing off those hosts is ever contacted (as the page's CSP keeps its own).
    let mut config = pl_net::HttpConfig::new(format!(
        "ProjectsLauncher/{} (+https://projects.gg)",
        app.package_info().version
    ));
    config.retries = 1;
    config.read_timeout = Duration::from_secs(10);
    match pl_net::Http::new_without_redirects(config) {
        Ok(http) => overlay.on_pictures(move |url| {
            let http = http.clone();
            async move { fetch_picture(&http, &url).await }
        }),
        Err(error) => tracing::warn!(%error, "the overlay's faces keep their letters"),
    }
    overlay
}

/// A picture's bytes for the overlay's faces, none past [`pl_overlay::avatar::MAX_SOURCE`] or on
/// any failure (the face keeps its letter; nothing is logged: the address names the person).
async fn fetch_picture(http: &pl_net::Http, url: &str) -> Option<Vec<u8>> {
    let max = pl_overlay::avatar::MAX_SOURCE;
    let mut response = http.get(url).await.ok()?;
    if response
        .content_length()
        .is_some_and(|length| length > max as u64)
    {
        return None;
    }
    let mut bytes = Vec::new();
    while let Some(chunk) = response.chunk().await.ok()? {
        if bytes.len() + chunk.len() > max {
            return None;
        }
        bytes.extend_from_slice(&chunk);
    }
    Some(bytes)
}

/// The resources' `overlay/` folder (`scripts/release/overlay-jars.mjs` fills it before a build).
/// Debug builds take `PROJECTS_OVERLAY_JARS=<folder>` instead (a test exe copied out of the target
/// folder has no resources next to it).
fn load_bundle(app: &AppHandle) -> Option<Bundle> {
    let dir = debug_jars_dir().or_else(|| {
        app.path()
            .resource_dir()
            .ok()
            .map(|dir| dir.join(BUNDLE_DIR))
    })?;
    let bundle = Bundle::load(&dir);
    match &bundle {
        Some(bundle) => tracing::info!(versions = ?bundle.versions(), "in-game overlay jars"),
        None => tracing::info!(
            dir = %dir.display(),
            "no in-game overlay jars in this build; the official pack's item stands in"
        ),
    }
    bundle
}

fn debug_jars_dir() -> Option<PathBuf> {
    #[cfg(debug_assertions)]
    {
        std::env::var_os("PROJECTS_OVERLAY_JARS")
            .filter(|dir| !dir.is_empty())
            .map(PathBuf::from)
    }
    #[cfg(not(debug_assertions))]
    {
        None
    }
}

/// The overlay's part of the launcher settings that own pack items (every pack sync takes them
/// through `crate::fastpack::pack_items`): with jars of its own (shipped or from the signed
/// content) the launcher never installs the pack's overlay item and keeps the pack's Fabric API
/// for its jar.
pub fn pack_items() -> LauncherItems {
    let content = content_jars();
    LauncherItems {
        overlay: ENABLED.load(Ordering::Relaxed),
        overlay_bundled: Jars {
            bundle: bundle(),
            content: &content,
        }
        .any(),
        ..LauncherItems::default()
    }
}

fn save(root: &Path, config: &OverlayConfig) {
    let saved = serde_json::to_vec(config)
        .map_err(|error| error.to_string())
        .and_then(|bytes| {
            pl_mc::paths::write_atomic_blocking(&root.join(CONFIG_FILE), &bytes)
                .map_err(|error| error.to_string())
        });
    if let Err(error) = saved {
        tracing::warn!(%error, "overlay setting not saved");
    }
}

/// Applies (and keeps) new choices: a running session follows them, turning the overlay off ends
/// it, the next start (and pack sync) installs or removes the mod.
fn apply(state: &AppState, config: OverlayConfig) {
    if state.overlay.configure(config.clone()) {
        state.overlay.set_capes(config.capes);
        crate::capes::agent::touch();
        ENABLED.store(config.wants_mod(), Ordering::Relaxed);
        save(&state.root, &config);
    }
}

/// The switch alone (a launch's settings, the crash help): the rest of the choices stay.
pub fn set_enabled(app: &AppHandle, enabled: bool) {
    let state = app.state::<AppState>();
    let mut config = state.overlay.config();
    if config.enabled == enabled {
        return;
    }
    config.enabled = enabled;
    tracing::info!(enabled, "in-game overlay switched");
    apply(&state, config);
}

/// "Sohbette emoji seçici" alone (a launch's settings): the rest of the choices stay.
pub fn set_emoji(app: &AppHandle, emoji: bool) {
    let state = app.state::<AppState>();
    let mut config = state.overlay.config();
    if config.emoji == emoji {
        return;
    }
    config.emoji = emoji;
    tracing::info!(emoji, "the chat's emoji picker switched");
    apply(&state, config);
}

/// The client tweaks' switches alone (a launch's settings, DIALOG-FOCUS): the rest of the choices
/// stay.
pub fn set_tweaks(app: &AppHandle, tweaks: ClientTweaks) {
    let state = app.state::<AppState>();
    let mut config = state.overlay.config();
    if config.tweaks == tweaks {
        return;
    }
    config.tweaks = tweaks;
    tracing::info!(on = ?tweaks.ids(), "the overlay's client tweaks switched");
    apply(&state, config);
}

/// A content snapshot was applied (a refresh, the cache at the start): its chat emojis go to the
/// overlay with the next [`sync_emojis`] (CHAT-EMOJI), and its overlay jars count from the next
/// start on while `features.overlayJars` is on (OVL-AUTO). Studio's sub-servers reach a running
/// game at once (a call from one of our games leads to one); those only testers see stay out.
pub fn content_applied(overlay: &Overlay, snapshot: &ContentSnapshot) {
    overlay.set_sub_servers(
        snapshot
            .config
            .sub_servers_for(pl_content::SUB_SERVER_HOST)
            .into_iter()
            .filter(|sub| !sub.testers_only)
            .cloned()
            .collect(),
    );
    *EMOJI_INDEX.lock().unwrap_or_else(|e| e.into_inner()) = Some(snapshot.index.clone());
    let jars = match &snapshot.index.overlay {
        Some(release) if snapshot.config.features.overlay_jars => {
            ContentJar::usable(release, PROTO)
        }
        _ => Vec::new(),
    };
    let mut current = CONTENT_JARS.lock().unwrap_or_else(|e| e.into_inner());
    if *current != jars {
        tracing::info!(
            versions = ?jars.iter().map(|jar| jar.minecraft.as_str()).collect::<Vec<_>>(),
            "in-game overlay jars from the content"
        );
        *current = jars;
    }
}

/// The chat emojis of the newest applied index into the overlay (Studio's list, else the built-in
/// one); a running game hears a different list. Nothing to do when the overlay has them already; a
/// list that cannot be fetched now is tried again next time.
pub async fn sync_emojis(state: &AppState) {
    let Some(index) = EMOJI_INDEX
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .clone()
    else {
        return;
    };
    match state.content.chat_emojis(&index).await {
        Ok(emojis) => {
            state.overlay.set_emojis(emojis);
            let mut pending = EMOJI_INDEX.lock().unwrap_or_else(|e| e.into_inner());
            if pending.as_ref().map(|newest| newest.sequence) == Some(index.sequence) {
                *pending = None;
            }
        }
        Err(error) => tracing::info!(%error, "the chat emojis could not be read now"),
    }
}

/// [`sync_emojis`] on a task of its own (after a refresh, while a game may run).
pub fn sync_emojis_soon(app: &AppHandle) {
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        sync_emojis(&app.state::<AppState>()).await;
    });
}

/// The launcher's own language changed (Settings → Dil): the overlay follows it while the player
/// has picked no language in the game (OVL-LANG).
pub fn launcher_language(app: &AppHandle, lang: pl_lang::Lang) {
    if let Some(state) = app.try_state::<AppState>() {
        state.overlay.set_launcher_language(lang);
    }
}

/// The overlay's mod was switched outside Settings (the crash help's "Bu modu kapat"): the mod as a
/// whole, so all its switches follow ("Oyun içi katman", "Sohbette emoji seçici", CHAT-EMOJI, and
/// the client tweaks, DIALOG-FOCUS; with any one still on the jar would come back), and so do the
/// page's. The next start removes or brings back the mod.
pub fn switched_elsewhere(app: &AppHandle, enabled: bool) {
    let state = app.state::<AppState>();
    let mut config = state.overlay.config();
    let tweaks = if enabled {
        ClientTweaks::ON
    } else {
        ClientTweaks::OFF
    };
    if config.enabled != enabled || config.emoji != enabled || config.tweaks != tweaks {
        config.enabled = enabled;
        config.emoji = enabled;
        config.tweaks = tweaks;
        tracing::info!(
            enabled,
            "the in-game overlay's mod switched outside Settings"
        );
        apply(&state, config);
    }
    let _ = app.emit(ENABLED_EVENT, enabled);
    let _ = app.emit(EMOJI_EVENT, enabled);
    let _ = app.emit(TWEAKS_EVENT, tweaks);
}

/// The overlay jars the launcher put in this game folder (lowercase file names without
/// `.disabled`): mod lists leave them out, "Bu modu kapat" on one turns the switch off.
pub fn owned_files(game_dir: &Path) -> std::collections::HashSet<String> {
    pl_overlay::install::owned_files(game_dir)
}

/// What a start gets of the overlay mod ([`prepare_mod`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PreparedMod {
    /// An enabled overlay mod is in the folder (ours, or a copy someone else put there): the game
    /// gets a bridge.
    pub present: bool,
    /// It is this launcher's own jar, so it knows everything this launcher passes (OVL-FIX: the
    /// "Devam et" world it opens itself, `pl_overlay::world_jvm_arg`). A jar from the signed content
    /// (OVL-AUTO) counts too: CI builds those from a source that knows every launch property of
    /// bridge protocol 1 up to AUTOJOIN's route; a property added later needs the jar to declare it
    /// before a launcher relies on it.
    pub ours: bool,
}

/// Right before a start, after the pack's sync and before the mod check: the overlay's jar for
/// this instance in place, or ours taken away (`pl_overlay::install`). Fabric API the jar needs
/// comes from Modrinth the way the launcher installs mods ([`install_fabric_api`]). Answers whether
/// the game gets an overlay mod, and whether it is ours. Never stops a launch.
pub async fn prepare_mod(
    state: &AppState,
    instance: &Instance,
    (instance_dir, game_dir): (&Path, &Path),
    java_major: u32,
    cancel: &CancellationToken,
) -> PreparedMod {
    let env = crate::commands::modhealth::environment(instance, Some(java_major));
    // The jar is there for the panel, the chat's emoji picker or both (CHAT-EMOJI).
    let enabled = state.overlay.wants_mod();
    if enabled && instance.loader.kind == LoaderKind::Fabric {
        // FABRIC-PART: a Fabric API part an older launcher left goes at the next start.
        pl_overlay::fabric_wait::sweep_parts(&game_dir.join("mods"));
    }
    let content = content_jars();
    let jars = Jars {
        bundle: bundle(),
        content: &content,
    };
    // OVL-AUTO: the signed content's jar for this version, fetched (or found in the cache) and
    // checked against its entry now; the folder's own copy serves while that fails.
    let fetched = match jars.jar_for(&instance.mc_version) {
        Some(Pick::Content(jar))
            if enabled && instance.loader.kind == LoaderKind::Fabric && !cancel.is_cancelled() =>
        {
            match tokio::time::timeout(JAR_WAIT, state.content.overlay_jar(&jar.entry)).await {
                Ok(Ok(path)) => Some(path),
                Ok(Err(error)) => {
                    tracing::info!(%error, minecraft = %jar.minecraft, "the overlay's jar could not be fetched now");
                    None
                }
                Err(_) => {
                    tracing::info!(minecraft = %jar.minecraft, "the overlay's jar took too long");
                    None
                }
            }
        }
        _ => None,
    };
    let ask = |ask_fabric_api: bool| {
        pl_overlay::install::reconcile(Request {
            game_dir,
            jars,
            fetched: fetched.as_deref(),
            env: &env,
            enabled,
            ask_fabric_api,
        })
    };
    let outcome = match ask(true).await {
        Outcome::NeedsFabricApi => {
            install_fabric_api(state, instance, (instance_dir, game_dir), cancel).await;
            ask(false).await
        }
        outcome => outcome,
    };
    match outcome {
        Outcome::Ready { ours } => PreparedMod {
            present: true,
            ours,
        },
        Outcome::NeedsFabricApi | Outcome::Off(_) => PreparedMod {
            present: false,
            ours: false,
        },
    }
}

/// AUTOJOIN: whether a start of `instance` would get this launcher's own overlay jar, as far as
/// the settings and the shipped jars tell before the start (Fabric, a jar for its Minecraft
/// version, the overlay, the chat's emoji picker or a client tweak on: with the first two off the
/// mod runs as for the picker alone, sub-server and all): only then is a sub-server offered beside
/// "Doğrudan sunucuya bağlan". The start itself decides again ([`PreparedMod::ours`]).
pub fn fits(state: &AppState, instance: &Instance) -> bool {
    let (fabric, jar, wanted) = carries(state, instance);
    fabric && jar && wanted
}

/// What [`fits`] asks for, apart: the instance is Fabric, a jar is made for its Minecraft version,
/// and a switch of the player's asks for the mod.
pub fn carries(state: &AppState, instance: &Instance) -> (bool, bool, bool) {
    let content = content_jars();
    let jars = Jars {
        bundle: bundle(),
        content: &content,
    };
    (
        instance.loader.kind == LoaderKind::Fabric,
        jars.jar_for(&instance.mc_version).is_some(),
        state.overlay.wants_mod(),
    )
}

/// [`prepare_mod`] for a game started beside another game of the same folder (PLAY-AGAIN): the
/// running game holds the mods folder, so nothing in it changes; the new game gets a bridge when
/// the launcher's own jar is there and on.
pub fn present_mod(state: &AppState, game_dir: &Path) -> PreparedMod {
    let mods = game_dir.join("mods");
    let ours = state.overlay.wants_mod()
        && owned_files(game_dir)
            .iter()
            .any(|name| mods.join(name).is_file());
    PreparedMod {
        present: ours,
        ours,
    }
}

/// The client tweaks the player keeps on (DIALOG-FOCUS), for the command line of a game whose
/// overlay mod is in place (`prepared`): the mod reads them on its own, with or without a bridge.
/// None while every tweak is off, or without the mod. A mod from before the tweaks ignores it.
pub fn tweaks_arg(state: &AppState, prepared: PreparedMod) -> Option<String> {
    if !prepared.present {
        return None;
    }
    state.overlay.config().tweaks.jvm_arg()
}

/// Fabric API for the overlay's jar: its newest version for the instance's Minecraft, installed
/// as the mod pages install a mod (verified, recorded in the instance's add-on index, so the
/// player sees it and can update it). It stays when the overlay goes: other mods may need it.
async fn install_fabric_api(
    state: &AppState,
    instance: &Instance,
    (instance_dir, game_dir): (&Path, &Path),
    cancel: &CancellationToken,
) {
    let client = crate::commands::modrinth::modrinth_client(state);
    let addons = Addons::new(
        game_dir,
        crate::commands::modrinth::addon_index_path(instance_dir),
    )
    .with_icon_dir(crate::commands::modrinth::icon_dir(state));
    let target = ModrinthResolveTarget::for_loader(LoaderKind::Fabric, instance.mc_version.clone());
    let mods = game_dir.join("mods");
    // Parts an older launcher left (it dropped the download at 30 s): never junk in the player's
    // folder.
    pl_overlay::fabric_wait::sweep_parts(&mods);
    let limits = pl_overlay::fabric_wait::Limits {
        stall: FABRIC_API_STALL,
        total: FABRIC_API_TOTAL,
        poll: Duration::from_millis(500),
    };
    let watched = pl_overlay::fabric_wait::watch(cancel, limits, |stop, seen| async move {
        let version = client
            .best_version(pl_content::FABRIC_API_PROJECT, &target)
            .await?
            .ok_or_else(|| pl_mc::Error::NotFound("Fabric API for this version".to_owned()))?;
        seen.store(1, std::sync::atomic::Ordering::Relaxed);
        let progress: pl_mc::addons::AddonProgressFn = std::sync::Arc::new(move |event| {
            let mark = match event {
                pl_mc::addons::AddonProgress::Downloading { done_bytes, .. } => done_bytes + 2,
                pl_mc::addons::AddonProgress::Finishing => u64::MAX,
                _ => 1,
            };
            seen.store(mark, std::sync::atomic::Ordering::Relaxed);
        });
        addons
            .install(
                &client,
                &state.mc.downloader,
                ImportKind::Mod,
                vec![version],
                &target,
                AddonInstallOptions {
                    hold_breaking: None,
                    with_dependencies: true,
                    concurrency: 4,
                    cancel: stop,
                    progress: Some(progress),
                },
            )
            .await
    })
    .await;
    match watched {
        Watched::Done(Ok(report)) => tracing::info!(
            installed = ?report.installed.iter().map(|i| &i.file_name).collect::<Vec<_>>(),
            "Fabric API installed for the in-game overlay"
        ),
        Watched::Done(Err(error)) => {
            tracing::info!(%error, "Fabric API not installed; the game starts without the overlay");
        }
        Watched::Stalled => {
            tracing::info!("Fabric API stalled; the game starts without the overlay");
        }
        Watched::TooLong => {
            tracing::info!("Fabric API took too long; the game starts without the overlay");
        }
    }
    // Cancelled, stalled or failed: whatever part is left goes.
    pl_overlay::fabric_wait::sweep_parts(&mods);
}

/// `PROJECTS_OVERLAY_ALWAYS=1` (debug builds only): every launch gets a bridge, for a local test
/// without the mod (a stand-in Java, a mock mod client).
fn debug_always() -> bool {
    #[cfg(debug_assertions)]
    {
        std::env::var("PROJECTS_OVERLAY_ALWAYS").is_ok_and(|value| value == "1")
    }
    #[cfg(not(debug_assertions))]
    {
        false
    }
}

/// A launch's bridge. Dropped without [`OverlayLaunch::keep`] (the launch stopped before its game
/// ran), it closes again.
pub struct OverlayLaunch {
    overlay: Option<Overlay>,
    endpoint: Option<Endpoint>,
}

impl OverlayLaunch {
    pub fn endpoint(&self) -> Option<&Endpoint> {
        self.endpoint.as_ref()
    }

    /// The game started: the bridge stays until it ends. Answers the bridge's port for
    /// [`game_ended`].
    pub fn keep(mut self) -> Option<u16> {
        self.overlay = None;
        self.endpoint.as_ref().map(Endpoint::port)
    }
}

impl Drop for OverlayLaunch {
    fn drop(&mut self) {
        if let Some(overlay) = self.overlay.take()
            && let Some(port) = self.endpoint.as_ref().map(Endpoint::port)
        {
            // Only this launch's bridge: a newer launch may have its own already.
            tauri::async_runtime::spawn(async move {
                overlay.stop_for(port, ByeReason::LauncherExit).await;
            });
        }
    }
}

/// A fresh bridge for the game about to start, when the switch is on and the instance has an
/// overlay mod ([`prepare_mod`]). Never stops a launch: a bridge that cannot open means a game
/// without it. `game_name` is the account the game plays as: codeless linking (SKIN1-O) vouches
/// only for it.
pub async fn for_launch(
    state: &AppState,
    has_mod: bool,
    launcher_version: &str,
    game_name: &str,
) -> OverlayLaunch {
    let none = OverlayLaunch {
        overlay: None,
        endpoint: None,
    };
    if !state.overlay.wants_mod() {
        return none;
    }
    if !has_mod && !debug_always() {
        return none;
    }
    // The chat emojis of a content index applied since the last game go with this one.
    if tokio::time::timeout(EMOJI_WAIT, sync_emojis(state))
        .await
        .is_err()
    {
        tracing::info!("the chat emojis took too long; the game starts with the list it has");
    }
    match state
        .overlay
        .start_with_game(state.social.clone(), launcher_version, game_name)
        .await
    {
        Ok(endpoint) => OverlayLaunch {
            overlay: Some(state.overlay.clone()),
            endpoint: Some(endpoint),
        },
        Err(error) => {
            tracing::warn!(%error, "the in-game overlay's bridge did not open; the game starts without it");
            none
        }
    }
}

/// The game ended: its bridge (`port`, from [`OverlayLaunch::keep`]) goes; the other games' stay.
pub async fn game_ended(state: &AppState, port: Option<u16>) {
    if let Some(port) = port {
        state.overlay.stop_for(port, ByeReason::LauncherExit).await;
    }
}

/// The launcher quits: the mod hears why (`launcher-exit`, or `game-start-close` for "Oyun açılınca
/// launcher: Kapansın") before the bridge goes.
pub async fn leaving(app: &AppHandle, reason: ByeReason) {
    if let Some(state) = app.try_state::<AppState>() {
        state.overlay.stop(reason).await;
    }
}

/// "Bağlan" (a crew call, an invite, a plan), right after the player chose and confirmed it in
/// the launcher: the running game joins `target` (`host[:port]`: Projects, or an address a friend
/// or crew shares now) through its overlay instead of starting again. One at a time; `unavailable`
/// (no overlay, an older mod, another one on its way, a target nobody shares, no answer in 5 s,
/// the game said no): start the game again as before. Never call it on the launcher's own
/// initiative (a reminder, a timer). `game`: the game the player meant (PLAY-AGAIN: the page
/// names it among several); `None`, or a game without a bridge: the newest game's.
/// `sub`: the sub-server of Projects a call from one of our games waits on (its id in Studio's
/// list): the mod goes on to it after the lobby.
pub async fn connect_in_game(
    state: &AppState,
    target: &str,
    game: Option<u64>,
    sub: Option<String>,
) -> ConnectOutcome {
    let port = game.and_then(|id| {
        state
            .games
            .lock()
            .get(id)
            .and_then(|game| game.overlay_port)
    });
    state.overlay.connect_in_game_at(port, target, sub).await
}

/// [`connect_in_game`] for the page.
#[tauri::command]
#[specta::specta]
pub async fn overlay_connect_in_game(
    app: AppHandle,
    target: String,
    game: Option<u64>,
    sub: Option<String>,
) -> ConnectOutcome {
    connect_in_game(&app.state::<AppState>(), &target, game, sub).await
}

/// The page's choices: Settings → Genel "Oyun içi katman", the friends notification choices and
/// reduced motion, at its start and on every change.
#[tauri::command]
#[specta::specta]
pub fn overlay_configure(state: State<'_, AppState>, config: OverlayConfig) {
    apply(&state, config);
}

/// What the page shows at its start.
#[derive(Debug, Clone, Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct OverlayStateView {
    pub config: OverlayConfig,
    /// The mod in the running game is connected now.
    pub connected: bool,
    /// OVL-SOC2: the notice kinds connected games show as their own cards (`OverlayStatus::kinds`).
    pub kinds: Vec<String>,
    /// The Minecraft versions the launcher has the mod for (`26.1.2`, `26.2`, …): the ones this
    /// build ships, then those the signed content adds (OVL-AUTO). A Fabric instance on one of
    /// them gets it. Empty in a build without the jars and without the content's.
    pub versions: Vec<String>,
}

#[tauri::command]
#[specta::specta]
pub fn overlay_state(state: State<'_, AppState>) -> OverlayStateView {
    let content = content_jars();
    OverlayStateView {
        config: state.overlay.config(),
        connected: state.overlay.connected(),
        kinds: state.overlay.shown_kinds(),
        versions: Jars {
            bundle: bundle(),
            content: &content,
        }
        .versions(),
    }
}

/// SQOL-O: the game's room chat requests ("Oda" chip: send, "Sil", "Rapor Et") go to the same
/// voice chat and report path as the room panel's commands (`voice_chat_send`, `voice_chat_delete`,
/// `voice_chat_report`). Called once, where voice chat is made.
pub fn wire_room_chat(
    overlay: &Overlay,
    voice: &pl_voice::Voice,
    social: &pl_social::SocialService,
) {
    use pl_overlay::rchat::{RoomChatAct, RoomChatFuture, answer_of};
    use pl_voice::rchat::RoomChatError;

    let (voice, social) = (voice.clone(), social.clone());
    overlay.on_room_chat(move |act| -> RoomChatFuture {
        let (voice, social) = (voice.clone(), social.clone());
        match act {
            RoomChatAct::Send {
                room,
                text,
                sticker,
            } => Box::pin(async move { voice.chat_send(room, text, sticker).await }),
            RoomChatAct::Delete { room, id } => {
                Box::pin(async move { answer_of(voice.chat_delete(room, id).await) })
            }
            RoomChatAct::Report {
                room,
                id,
                reason,
                note,
            } => Box::pin(async move {
                // The message as the room sealed it and the ones before it (the report's evidence).
                let Some((message, before)) = voice.chat_evidence(&room, &id) else {
                    return answer_of(Some(RoomChatError::Gone));
                };
                let sent = social
                    .report_room_chat(&room, message, before, reason, note)
                    .await;
                answer_of(sent.err().map(|error| {
                    use pl_social::SocialError;
                    match error {
                        SocialError::RateLimited { .. } => RoomChatError::RateLimited,
                        SocialError::Unauthorized | SocialError::Restricted { .. } => {
                            RoomChatError::Off
                        }
                        SocialError::InvalidInput(_) => RoomChatError::Gone,
                        _ => RoomChatError::Failed,
                    }
                }))
            }),
        }
    });
}
