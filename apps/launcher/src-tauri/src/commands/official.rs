//! The official Projects pack: one instance follows the pack family the content index publishes
//! and is brought up to date right before every launch.
//!
//! 1. `prepare_pack` (before the game files): the instance follows the family member published
//!    for its Minecraft version (an in-place Minecraft update of the same pack is followed like
//!    any update). When the family no longer offers that version the installed set keeps
//!    working and the player is told which version is recommended; versions never change
//!    silently.
//! 2. `sync_pack_files` (after the game files): the pack's files are planned and applied with
//!    pl-content's sync engine, which never touches files the player added and adopts the
//!    changes they made in the mods folder (reported as a non-blocking notice).
//!
//! Nothing here blocks offline play: without the network the instance launches with what is
//! already installed, on the versions it is installed for ([`installed_set`]), and the update waits.
//! A pack that was never installed has nothing to launch with: it needs the network once.

use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

use pl_content::{
    ContentSnapshot, PackLoader, PackManifest, PackRef, PackState, RootIndex, SyncProgress,
    SyncProgressFn, apply_sync, discard_incoming, plan_sync,
};
use pl_lang::pick;
use pl_mc::install::{LaunchBar, McContext};
use pl_mc::instance::model::{ManagedPack, ServerAddress};
use pl_mc::instance::{
    Instance, InstanceIcon, InstanceLoader, NewInstance, OfficialChoice, OfficialEnsure,
    find_official,
};
use pl_mc::loaders::LoaderKind;
use pl_net::{CancellationToken, DownloadOptions, VerifyMode};
use serde::Serialize;
use tauri::State;

use crate::commands::instances::{
    InstalledMarker, InstanceView, read_marker, seed_default_server_once, view,
};
use crate::commands::launch::{EventSink, LaunchEventView, ProgressView};
use crate::commands::{modcenter, modsets};
use crate::error::{CmdError, CmdResult};
use crate::state::AppState;

/// The community server every Projects instance joins.
pub const PROJECTS_SERVER: &str = "play.projects.gg";
const PROJECTS_NAME: &str = "Projects";
const PROJECTS_ICON: &str = "dragon-egg";

#[derive(Debug, Clone, Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct OfficialPackView {
    pub id: String,
    pub name: String,
    pub version: String,
    pub mc_version: String,
    pub loader: LoaderKind,
    pub summary: Option<String>,
}

#[derive(Debug, Clone, Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct OfficialStatus {
    /// The pack the official instance follows (or, before it exists, the one new installs get);
    /// `None` until one is published (or while offline without a cache).
    pub pack: Option<OfficialPackView>,
    /// The instance following that pack family, or the "Projects" instance when none is
    /// published.
    pub instance_id: Option<String>,
    /// There is no official instance because the player deleted it: nothing makes it again by
    /// itself; the library and OYNA offer "Resmî paketi kur" (LIB1).
    pub removed: bool,
}

pub(crate) fn pack_error(error: pl_content::Error) -> CmdError {
    if matches!(error, pl_content::Error::Cancelled) {
        CmdError::new("IPTAL", pick("İşlem iptal edildi.", "Cancelled."), "")
    } else if error.is_offline() {
        // A server answered a moment ago (NET-HEAL): the line broke on the way while the internet
        // was there. What came stays; a launch's toast goes on from it ("Devam Et").
        if let pl_content::Error::Net(net) = &error
            && net.reached()
        {
            let mut out = CmdError::connection_dropped(error.to_string());
            out.usage = Some(format!(
                "{}.{}.{}",
                CmdError::CONNECTION_DROPPED,
                net.cause(),
                net.origin()
            ));
            return out;
        }
        // Usage data keeps the request's closed words (`PAKET-AG.timeout.projects`); a launch or
        // [`official_instance_ensure`] that finds the internet working turns it into AG-SUNUCU,
        // naming the server that was out of reach (UPD-RETRY).
        let usage = match &error {
            pl_content::Error::Net(net) => {
                format!(
                    "{}.{}.{}",
                    CmdError::PACK_OFFLINE,
                    net.cause(),
                    net.origin()
                )
            }
            _ => format!("{}.offline.pack", CmdError::PACK_OFFLINE),
        };
        let mut out = CmdError::new(
            CmdError::PACK_OFFLINE,
            pick(
                "Projects paketi indirilemedi. İnternet bağlantınızı kontrol edip tekrar deneyin.",
                "Couldn't download the Projects pack. Check your internet connection and try again.",
            ),
            error.to_string(),
        );
        out.usage = Some(usage);
        out
    } else {
        CmdError::new(
            "PAKET",
            pick(
                "Projects paketi hazırlanamadı. Tekrar deneyin. Sürerse ayrıntıları destek ekibine gönderin.",
                "Couldn't get the Projects pack ready. Try again. If it keeps happening, send the details to support.",
            ),
            error.to_string(),
        )
    }
}

/// The pack's PAKET-AG while the internet works: its server was out of reach, and the line names it
/// instead of sending the player to check the connection (NET-OFFLINE; every pack download, not
/// only a launch's, CRASH-2220).
pub(crate) async fn service_if_online(state: &AppState, error: CmdError) -> CmdError {
    if error.code == CmdError::PACK_OFFLINE
        && crate::commands::launch::internet_up(&state.http).await
    {
        tracing::warn!(kind = %error.usage_category(), "the pack's server is out of reach while the internet works");
        error.service_unreachable(LoaderKind::Vanilla)
    } else {
        error
    }
}

/// [`pack_error`] of a pack's or a ready-made set's files on their way to the disk.
pub(crate) async fn pack_download_error(state: &AppState, error: pl_content::Error) -> CmdError {
    // A disk that fills up on the way says so (and offers "Yer aç").
    let details = error.to_string();
    if pl_net::mentions_disk_full(&details) {
        CmdError::disk_full(details)
    } else {
        service_if_online(state, pack_error(error)).await
    }
}

pub(crate) fn loader_kind(loader: PackLoader) -> LoaderKind {
    match loader {
        PackLoader::Fabric => LoaderKind::Fabric,
        PackLoader::Quilt => LoaderKind::Quilt,
        PackLoader::Forge => LoaderKind::Forge,
        PackLoader::NeoForge => LoaderKind::NeoForge,
    }
}

pub(crate) fn pack_loader(manifest: &PackManifest) -> InstanceLoader {
    match manifest.dependencies.loader() {
        Some((loader, version)) => InstanceLoader {
            kind: loader_kind(loader),
            version: Some(version.to_owned()),
        },
        None => InstanceLoader::default(),
    }
}

/// One published member of the official pack family (PACK-OFFER): what the launcher can suggest
/// when the player picks its Minecraft version by hand.
#[derive(Debug, Clone, Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct FamilyMemberView {
    pub pack_id: String,
    pub name: String,
    pub version: String,
    pub minecraft: String,
    /// The member new installs get.
    pub default: bool,
}

/// The official pack family as the suggestions need it (PACK-OFFER).
#[derive(Debug, Clone, Default, Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct OfficialFamilyView {
    /// The members with a Minecraft version, newest first; empty while nothing is published (or
    /// offline without a cache).
    pub members: Vec<FamilyMemberView>,
    /// The member published for the asked Minecraft version, with its loader (read from its
    /// manifest, which is cached and immutable). `None` when there is none or it cannot be read.
    pub matched: Option<OfficialPackView>,
    /// The official instance, when there is one.
    pub instance_id: Option<String>,
    /// Its Minecraft version.
    pub instance_minecraft: Option<String>,
    /// The player deleted the official instance (LIB1).
    pub removed: bool,
}

/// The pack new installs use: the default member of `recommendedPack`'s family, else of the
/// first published pack's family.
pub(crate) fn official_pack_ref(snapshot: &ContentSnapshot) -> Option<&PackRef> {
    snapshot
        .index
        .recommended_pack(snapshot.config.recommended_pack.as_deref())
}

/// The family a managed instance follows: its pack's family in the index, else the family its
/// installed set records (the pack left the index), else its pack id. `None` for instances
/// without a pack.
pub(crate) fn instance_family(
    index: &RootIndex,
    instance: &Instance,
    game_dir: Option<&Path>,
) -> Option<String> {
    let managed = instance.managed_pack.as_ref()?;
    if let Some(pack) = index.pack(&managed.pack_id) {
        return Some(pack.family_id().to_owned());
    }
    let recorded = game_dir
        .and_then(|dir| std::fs::read(PackState::path(dir)).ok())
        .and_then(|bytes| serde_json::from_slice::<PackState>(&bytes).ok())
        .map(|state| state.family)
        .filter(|family| !family.is_empty());
    Some(recorded.unwrap_or_else(|| managed.pack_id.clone()))
}

/// Which pack a managed instance uses for its Minecraft version.
pub(crate) enum Followed<'a> {
    /// The family member published for the instance's version (it may be another pack id
    /// than the one recorded, when Studio split the family).
    Member(&'a PackRef),
    /// The pack the instance follows moved to another Minecraft version in place: an
    /// ordinary update.
    InPlace(&'a PackRef),
    /// The family no longer offers the instance's version: the installed set keeps working.
    Dropped { recommended: Option<&'a PackRef> },
}

pub(crate) fn followed_pack<'a>(
    index: &'a RootIndex,
    instance: &Instance,
    family: &str,
) -> Followed<'a> {
    if let Some(member) = index.family_member(family, &instance.mc_version) {
        return Followed::Member(member);
    }
    let pack_id = instance
        .managed_pack
        .as_ref()
        .map(|managed| managed.pack_id.as_str())
        .unwrap_or_default();
    match index.pack(pack_id) {
        Some(pack) => Followed::InPlace(pack),
        None => Followed::Dropped {
            recommended: index.family_default(family),
        },
    }
}

/// Content for decisions that may wait for the network: the cache first, then a refresh.
pub(crate) async fn cached_or_fresh(state: &AppState) -> Option<ContentSnapshot> {
    match state.content.load_cached().await {
        Ok(snapshot) => Some(snapshot),
        Err(_) => state.content.refresh().await.ok(),
    }
}

/// Content right before a launch: the network when reachable, otherwise the cache. The flag
/// is true when the network brought a newer index than the cached one.
pub(crate) async fn latest(state: &AppState, offline: bool) -> Option<(ContentSnapshot, bool)> {
    let cached = state.content.load_cached().await.ok();
    if !offline {
        let known = cached.as_ref().map(|s| s.index.sequence);
        match state.content.refresh().await {
            Ok(snapshot) => {
                let changed = !snapshot.from_cache && Some(snapshot.index.sequence) != known;
                return Some((snapshot, changed));
            }
            Err(error) => tracing::info!(%error, "content refresh before launch failed"),
        }
    }
    cached.map(|snapshot| (snapshot, false))
}

/// The family stopped offering the instance's Minecraft version.
pub(crate) struct VersionDropped {
    pub minecraft: String,
    /// The family's recommended Minecraft version, when known.
    pub recommended: Option<String>,
}

/// What [`prepare_pack`] found.
#[derive(Default)]
pub(crate) struct PreparedPack {
    /// Manifest for [`sync_pack_files`]; `None` when the instance launches as it is.
    pub manifest: Option<PackManifest>,
    /// New content arrived while preparing (the home screen should refresh).
    pub content_changed: bool,
    /// The installed set is used as is because its version is no longer offered.
    pub dropped: Option<VersionDropped>,
}

fn instance_follows(
    state: &AppState,
    index: &RootIndex,
    instance: &Instance,
    family: &str,
) -> bool {
    let game_dir = state.instances.game_dir(&instance.id).ok();
    instance_family(index, instance, game_dir.as_deref()).as_deref() == Some(family)
}

/// The official instance among `instances`, the one rule the status, the creation and the
/// deletion memory share: the one following the published pack's family, else (nothing published,
/// no content at hand) the "Projects" instance (`pl_mc::instance::find_official`).
pub(crate) fn official_of<'a>(
    state: &AppState,
    instances: &'a [Instance],
    snapshot: Option<&ContentSnapshot>,
) -> Option<&'a Instance> {
    match snapshot.and_then(|s| official_pack_ref(s).map(|pack| (s, pack.family_id()))) {
        Some((snapshot, family)) => {
            let follows = |i: &Instance| instance_follows(state, &snapshot.index, i, family);
            find_official(instances, Some(&follows))
        }
        None => find_official(instances, None),
    }
}

/// Held while the player's choice about the official instance (`official.json`) is read or
/// changed, across a whole deletion (the move and its memory) and a whole creation, so the two
/// never interleave: a creation that looks in the middle of a deletion would make it again.
static CHOICE: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

/// Whether an official instance is on disk now. The cached content only: a deletion or "Geri al"
/// never waits for the network.
async fn official_there(state: &AppState) -> bool {
    let Ok(instances) = state.instances.list().await else {
        return false;
    };
    let snapshot = state.content.load_cached().await.ok();
    official_of(state, &instances, snapshot.as_ref()).is_some()
}

/// A deletion under way ([`begin_deletion`]): it holds the memory's lock until it is recorded or
/// dropped (the move failed).
pub(crate) struct Deletion {
    _guard: tokio::sync::MutexGuard<'static, ()>,
    official_before: bool,
}

/// Right before an instance goes to the trash (its game folder still there): whether an official
/// instance is there now. No creation starts until the deletion is recorded ([`Deletion::record`]).
pub(crate) async fn begin_deletion(state: &AppState) -> Deletion {
    let guard = CHOICE.lock().await;
    Deletion {
        official_before: official_there(state).await,
        _guard: guard,
    }
}

impl Deletion {
    /// The instance has gone: when an official instance was there before and none is left now (a
    /// copy of the pack still counts), the deletion is remembered, so nothing makes it again by
    /// itself; "Resmî paketi kur" and "Geri al" still bring it back.
    pub(crate) async fn record(self, state: &AppState) {
        if !self.official_before {
            return;
        }
        let after = official_there(state).await;
        let mut choice = OfficialChoice::load(&state.root).await;
        if !choice.record_deletion(self.official_before, after, jiff::Timestamp::now()) {
            return;
        }
        match choice.save(&state.root).await {
            Ok(()) => {
                tracing::info!("the official instance was deleted; it is not made again by itself")
            }
            Err(error) => {
                tracing::warn!(%error, "could not remember the deletion of the official instance")
            }
        }
    }
}

/// An official instance is there again (the player installed it, or put it back from the trash):
/// an earlier deletion is forgotten. The caller holds [`CHOICE`].
async fn forget_removal_locked(state: &AppState) {
    let mut choice = OfficialChoice::load(&state.root).await;
    if !choice.forget() {
        return;
    }
    match choice.save(&state.root).await {
        Ok(()) => tracing::info!("the official instance is back"),
        Err(error) => {
            tracing::warn!(%error, "could not forget the deletion of the official instance")
        }
    }
}

/// "Geri al" of a deletion put an instance back: when that brought an official instance back, the
/// deletion is forgotten.
pub(crate) async fn instance_restored(state: &AppState) {
    let _guard = CHOICE.lock().await;
    if official_there(state).await {
        forget_removal_locked(state).await;
    }
}

#[tauri::command]
#[specta::specta]
pub async fn official_status(state: State<'_, AppState>) -> CmdResult<OfficialStatus> {
    let instances = state.instances.list().await.map_err(CmdError::from)?;
    let snapshot = cached_or_fresh(&state).await;
    let instance = official_of(&state, &instances, snapshot.as_ref());
    // Only while there is none: an official instance put back meanwhile leaves nothing to offer.
    let removed = instance.is_none() && OfficialChoice::load(&state.root).await.removed();
    let Some((snapshot, recommended)) = snapshot
        .as_ref()
        .and_then(|s| official_pack_ref(s).map(|pack| (s, pack)))
    else {
        return Ok(OfficialStatus {
            pack: None,
            instance_id: instance.map(|i| i.id.clone()),
            removed,
        });
    };
    let family = recommended.family_id();
    // The member the official instance follows (its version), else the one new installs get.
    let pack = instance
        .and_then(|i| match followed_pack(&snapshot.index, i, family) {
            Followed::Member(pack) | Followed::InPlace(pack) => Some(pack),
            Followed::Dropped { .. } => None,
        })
        .unwrap_or(recommended);
    let manifest = state.content.pack_manifest(pack).await.ok();
    Ok(OfficialStatus {
        pack: Some(OfficialPackView {
            id: pack.id.clone(),
            name: pack.name.clone(),
            version: pack.latest.clone(),
            mc_version: manifest
                .as_ref()
                .map(|m| m.dependencies.minecraft.clone())
                .unwrap_or_default(),
            loader: manifest
                .as_ref()
                .map_or(LoaderKind::Vanilla, |m| pack_loader(m).kind),
            summary: manifest.and_then(|m| m.summary),
        }),
        instance_id: instance.map(|i| i.id.clone()),
        removed,
    })
}

/// The official pack family (PACK-OFFER): its members, and the member published for `minecraft`
/// with its loader, so the page can suggest the pack when the player picks that version by hand
/// (a new instance, an empty one). Nothing is fetched but the matching member's manifest.
#[tauri::command]
#[specta::specta]
pub async fn official_family(
    state: State<'_, AppState>,
    minecraft: Option<String>,
) -> CmdResult<OfficialFamilyView> {
    let instances = state.instances.list().await.map_err(CmdError::from)?;
    let snapshot = cached_or_fresh(&state).await;
    let instance = official_of(&state, &instances, snapshot.as_ref());
    let removed = instance.is_none() && OfficialChoice::load(&state.root).await.removed();
    let mut view = OfficialFamilyView {
        instance_id: instance.map(|i| i.id.clone()),
        instance_minecraft: instance.map(|i| i.mc_version.clone()),
        removed,
        ..OfficialFamilyView::default()
    };
    let Some(snapshot) = snapshot.as_ref() else {
        return Ok(view);
    };
    let Some(official) = official_pack_ref(snapshot) else {
        return Ok(view);
    };
    let family = official.family_id();
    let default_id = snapshot.index.family_default(family).map(|p| p.id.clone());
    view.members = snapshot
        .index
        .family_members(family)
        .into_iter()
        .filter_map(|pack| {
            Some(FamilyMemberView {
                pack_id: pack.id.clone(),
                name: pack.name.clone(),
                version: pack.latest.clone(),
                minecraft: pack.minecraft()?.to_owned(),
                default: default_id.as_deref() == Some(pack.id.as_str()),
            })
        })
        .collect();
    let asked = minecraft
        .as_deref()
        .map(str::trim)
        .filter(|m| !m.is_empty());
    if let Some(member) = asked.and_then(|mc| snapshot.index.family_member(family, mc)) {
        match state.content.pack_manifest(member).await {
            Ok(manifest) => {
                view.matched = Some(OfficialPackView {
                    id: member.id.clone(),
                    name: member.name.clone(),
                    version: member.latest.clone(),
                    mc_version: manifest.dependencies.minecraft.clone(),
                    loader: pack_loader(&manifest).kind,
                    summary: manifest.summary.clone(),
                })
            }
            Err(error) => {
                tracing::info!(%error, pack = %member.id, "family member manifest unread")
            }
        }
    }
    Ok(view)
}

/// The Projects instance, made when there is none. It follows the official pack family when one
/// is published (new installs get the family's default member); until then it is vanilla on the
/// newest release. Files are installed by the first launch.
///
/// `install` is the player's own "Resmî paketi kur": it always makes one and forgets an earlier
/// deletion. Without it (the first start, the pack watcher, the welcome flow, "Katıl", the tray,
/// an import) nothing is made once the player deleted the official instance: `None` comes back
/// and the page offers "Resmî paketi kur" instead (LIB1).
///
/// `minecraft` (PACK-OFFER): a new instance follows the family member published for that version
/// instead of the default one (the suggestion after the player picked the version by hand). An
/// existing official instance comes back unchanged; moving it is the version switch's job.
#[tauri::command]
#[specta::specta]
pub async fn official_instance_ensure(
    state: State<'_, AppState>,
    install: bool,
    minecraft: Option<String>,
) -> CmdResult<Option<InstanceView>> {
    let instance = match ensure_official_at(&state, install, minecraft.as_deref()).await {
        Ok(instance) => instance,
        Err(error) => return Err(service_if_online(&state, error).await),
    };
    Ok(instance.map(|instance| view(&state, &instance)))
}

/// [`official_instance_ensure`] for the backend (the import's shared items).
pub(crate) async fn ensure_official(
    state: &AppState,
    install: bool,
) -> CmdResult<Option<Instance>> {
    ensure_official_at(state, install, None).await
}

/// [`ensure_official`], a new instance following the member published for `minecraft`.
async fn ensure_official_at(
    state: &AppState,
    install: bool,
    minecraft: Option<&str>,
) -> CmdResult<Option<Instance>> {
    // The first-run screen and the pack watcher may ask at the same time: one creation only.
    static ENSURE: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());
    let _guard = ENSURE.lock().await;
    // The content first (it may wait for the network); then a deletion under way finishes, and is
    // remembered, before the instances are looked at (LIB1).
    let snapshot = cached_or_fresh(state).await;
    let _choice = CHOICE.lock().await;
    let instances = state.instances.list().await.map_err(CmdError::from)?;
    let found = official_of(state, &instances, snapshot.as_ref()).cloned();
    match OfficialChoice::load(&state.root)
        .await
        .decide(found.is_some(), install)
    {
        OfficialEnsure::Existing => {
            if install {
                forget_removal_locked(state).await;
            }
            return Ok(found);
        }
        OfficialEnsure::Offer => {
            tracing::info!("the player deleted the official instance; it is not made again");
            return Ok(None);
        }
        OfficialEnsure::Create => {}
    }
    let created = create_official(state, &instances, snapshot.as_ref(), minecraft).await?;
    if install {
        forget_removal_locked(state).await;
    }
    Ok(Some(created))
}

/// Makes the official instance (there is none): following the published pack (the member for
/// `minecraft` when the family has one, else the default member), else vanilla.
async fn create_official(
    state: &AppState,
    instances: &[Instance],
    snapshot: Option<&ContentSnapshot>,
    minecraft: Option<&str>,
) -> CmdResult<Instance> {
    if let Some(snapshot) = snapshot
        && let Some(official) = official_pack_ref(snapshot)
    {
        let pack = minecraft
            .and_then(|mc| {
                snapshot
                    .index
                    .family_member(official.family_id(), mc.trim())
            })
            .unwrap_or(official);
        let manifest = state
            .content
            .pack_manifest(pack)
            .await
            .map_err(pack_error)?;
        let unmanaged: Vec<&Instance> = instances
            .iter()
            .filter(|i| i.managed_pack.is_none() && i.name.eq_ignore_ascii_case(PROJECTS_NAME))
            .collect();
        // A vanilla "Projects" (made before any pack was published) simply starts following
        // the pack: it has no mods that could clash with the pack's.
        // One that launches another installer's version (CUSTOM-VER, OptiFine's is Vanilla) is
        // not adopted: it keeps its version and is renamed like a modded one.
        if let Some(vanilla) = unmanaged
            .iter()
            .find(|i| i.loader.kind == LoaderKind::Vanilla && i.custom_id().is_none())
        {
            let mut adopted = (*vanilla).clone();
            adopted.managed_pack = Some(ManagedPack {
                pack_id: pack.id.clone(),
                version: String::new(),
            });
            adopted.mc_version = manifest.dependencies.minecraft.clone();
            adopted.loader = pack_loader(&manifest);
            let total = pl_mc::instance::system_memory_mb();
            let recommended = pl_mc::instance::recommended_memory(total, adopted.is_modded());
            if adopted.memory.max_mb < recommended.max_mb {
                adopted.memory = recommended;
            }
            state
                .instances
                .update(&adopted)
                .await
                .map_err(CmdError::from)?;
            return Ok(adopted);
        }
        // A modded one (e.g. imported from v1) keeps its files under a name that tells the
        // two apart.
        for old in unmanaged {
            let mut renamed = old.clone();
            renamed.name = pick(
                format!("{PROJECTS_NAME} (eski)"),
                format!("{PROJECTS_NAME} (old)"),
            );
            state
                .instances
                .update(&renamed)
                .await
                .map_err(CmdError::from)?;
        }
        return create_projects_instance(
            state,
            manifest.dependencies.minecraft.clone(),
            pack_loader(&manifest),
            Some(ManagedPack {
                pack_id: pack.id.clone(),
                // Empty until the first sync records the installed version.
                version: String::new(),
            }),
            manifest.projects.recommended_memory_mb,
        )
        .await;
    }

    let manifest = match pl_mc::version::manifest::load_manifest(&state.mc, false).await {
        Ok(manifest) => manifest,
        Err(error) if error.is_offline() => {
            pl_mc::version::manifest::load_manifest(&state.mc, true)
                .await
                .map_err(CmdError::from)?
        }
        Err(error) => return Err(error.into()),
    };
    create_projects_instance(
        state,
        manifest.latest.release.clone(),
        InstanceLoader::default(),
        None,
        None,
    )
    .await
}

async fn create_projects_instance(
    state: &AppState,
    mc_version: String,
    loader: InstanceLoader,
    managed_pack: Option<ManagedPack>,
    recommended_memory_mb: Option<u32>,
) -> CmdResult<Instance> {
    let total = pl_mc::instance::system_memory_mb();
    let modded = loader.kind != LoaderKind::Vanilla;
    let mut memory = pl_mc::instance::recommended_memory(total, modded);
    if let Some(mb) = recommended_memory_mb {
        memory.max_mb = memory.max_mb.max(mb);
        memory = pl_mc::instance::clamp_memory(&memory, total);
    }
    let mut created = state
        .instances
        .create(NewInstance {
            name: PROJECTS_NAME.to_owned(),
            mc_version,
            loader,
            icon: Some(InstanceIcon::Builtin {
                key: PROJECTS_ICON.to_owned(),
            }),
            group: None,
            memory: Some(memory),
            managed_pack,
        })
        .await
        .map_err(CmdError::from)?;
    created.auto_join = Some(ServerAddress {
        host: PROJECTS_SERVER.to_owned(),
        port: None,
    });
    // "Otomatik" (never below the pack's recommendation); the values above stay for "Özel".
    created.memory_auto = true;
    state
        .instances
        .update(&created)
        .await
        .map_err(CmdError::from)?;
    seed_default_server_once(state, &mut created).await;
    Ok(created)
}

/// Adds the pack's servers to the top of `servers.dat`, skipping addresses already listed. An
/// unreadable list is left alone.
async fn add_servers(game_dir: &Path, servers: &[(String, String)]) {
    if let Err(error) = pl_mc::instance::add_servers(game_dir, servers).await {
        tracing::warn!(%error, "servers.dat unreadable; not adding the pack's servers");
    }
}

/// The pack's set the instance can start without the network: what the last finished launch
/// preparation installed (its marker) together with the state of the pack sync it ended with, when
/// the two are for the same Minecraft version. `None` when the pack was never installed here, or a
/// version switch left its files for later.
pub(crate) async fn installed_set(
    instance_dir: &Path,
    game_dir: &Path,
) -> Option<(InstalledMarker, PackState)> {
    let marker = read_marker(instance_dir)?;
    let state = PackState::load(game_dir).await.ok().flatten()?;
    state
        .installed_for(&marker.mc_version)
        .then_some((marker, state))
}

/// Without the network: the instance goes back to the versions its installed set is for, when it
/// already followed its pack to others (whose files did not all come).
async fn stay_installed(
    state: &AppState,
    instance: &mut Instance,
    (marker, installed): &(InstalledMarker, PackState),
) -> CmdResult<()> {
    let loader = InstanceLoader {
        kind: marker.loader,
        version: marker.loader_version.clone(),
    };
    let mut changed = false;
    if instance.mc_version != marker.mc_version || instance.loader != loader {
        tracing::info!(
            from = %instance.mc_version,
            to = %marker.mc_version,
            "no internet: the managed instance stays on its installed version"
        );
        instance.mc_version = marker.mc_version.clone();
        instance.loader = loader;
        changed = true;
    }
    if let Some(managed) = instance.managed_pack.as_mut()
        && !installed.pack_id.is_empty()
        && managed.pack_id != installed.pack_id
    {
        managed.pack_id = installed.pack_id.clone();
        changed = true;
    }
    if changed {
        state
            .instances
            .update(instance)
            .await
            .map_err(CmdError::from)?;
    }
    Ok(())
}

/// The instance launches as it is, for want of its pack's manifest: without the network on its
/// installed versions. A pack that was never installed would start without its mods, so there
/// `error` ends the launch.
async fn launch_as_is(
    state: &AppState,
    instance: &mut Instance,
    (instance_dir, game_dir): (&Path, &Path),
    offline: bool,
    error: pl_content::Error,
) -> CmdResult<()> {
    let recorded = PackState::load(game_dir).await.map_err(pack_error)?;
    if recorded.is_none_or(|recorded| recorded.version_id.is_empty()) {
        return Err(pack_error(error));
    }
    if offline && let Some(set) = installed_set(instance_dir, game_dir).await {
        stay_installed(state, instance, &set).await?;
    }
    Ok(())
}

/// How long an offline launch gives the pack's manifest, which is on the disk unless the network
/// went between the pack's index and it.
const OFFLINE_ASK: Duration = Duration::from_secs(2);

/// Before the game files: a managed instance follows the family member of its Minecraft
/// version (or its pack's in-place update) and that pack's loader. The manifest is `None` when
/// the pack is unknown (not published, its version dropped, or offline without a cache) or
/// `offline` finds the instance installed for other versions than the pack's now, and the instance
/// launches as it is.
pub(crate) async fn prepare_pack(
    state: &AppState,
    instance: &mut Instance,
    dirs: (&Path, &Path),
    offline: bool,
    launcher_version: &str,
) -> CmdResult<PreparedPack> {
    if instance.managed_pack.is_none() {
        return Ok(PreparedPack::default());
    }
    let content = latest(state, offline).await;
    prepare_pack_from(state, instance, dirs, offline, content, launcher_version).await
}

/// [`prepare_pack`] with the content [`latest`] gave (a launch refreshes it while it asks Mojang,
/// LAUNCH-SPEED).
pub(crate) async fn prepare_pack_from(
    state: &AppState,
    instance: &mut Instance,
    (instance_dir, game_dir): (&Path, &Path),
    offline: bool,
    content: Option<(ContentSnapshot, bool)>,
    launcher_version: &str,
) -> CmdResult<PreparedPack> {
    let mut prepared = PreparedPack::default();
    if instance.managed_pack.is_none() {
        return Ok(prepared);
    }
    let dirs = (instance_dir, game_dir);
    let Some((snapshot, changed)) = content else {
        let error = pl_content::Error::Offline("the pack's index".to_owned());
        launch_as_is(state, instance, dirs, offline, error).await?;
        return Ok(prepared);
    };
    prepared.content_changed = changed;
    crate::commands::content::apply_snapshot(state, &snapshot);
    let family = instance_family(&snapshot.index, instance, Some(game_dir)).unwrap_or_default();
    let pack = match followed_pack(&snapshot.index, instance, &family) {
        Followed::Member(pack) | Followed::InPlace(pack) => pack,
        Followed::Dropped { recommended } => {
            tracing::info!(
                minecraft = %instance.mc_version,
                %family,
                "the pack family no longer offers this version; launching the installed set"
            );
            prepared.dropped = Some(VersionDropped {
                minecraft: instance.mc_version.clone(),
                recommended: recommended
                    .and_then(|pack| pack.minecraft())
                    .map(str::to_owned),
            });
            return Ok(prepared);
        }
    };
    let asked = state.content.pack_manifest(pack);
    let manifest = if offline {
        // Saved already, or not to be had: a line that swallows every request is not waited for.
        tokio::time::timeout(OFFLINE_ASK, asked)
            .await
            .unwrap_or_else(|_| Err(pl_content::Error::Offline("the pack's manifest".to_owned())))
    } else {
        asked.await
    };
    let manifest = match manifest {
        Ok(manifest) => manifest,
        Err(error) => {
            tracing::warn!(%error, "pack manifest unavailable");
            launch_as_is(state, instance, dirs, offline, error).await?;
            return Ok(prepared);
        }
    };
    if let (Some(min), Ok(current)) = (
        &manifest.projects.min_launcher_version,
        semver::Version::parse(launcher_version),
    ) && current < *min
    {
        // The set that is installed runs with this launcher; its update waits for both.
        if offline && let Some(set) = installed_set(instance_dir, game_dir).await {
            stay_installed(state, instance, &set).await?;
            return Ok(prepared);
        }
        return Err(CmdError::new(
            "PAKET-LAUNCHER",
            pick(
                "Projects paketinin yeni sürümü için launcher'ın güncellenmesi gerekiyor. Güncelleme hazır olunca üst çubukta göreceksiniz.",
                "The new Projects pack needs a launcher update. You'll see it in the top bar when it's ready.",
            ),
            format!("pack needs launcher {min}, running {current}"),
        ));
    }
    let loader = pack_loader(&manifest);
    // The files of a version the pack moved to since cannot come now.
    if offline
        && let Some(set) = installed_set(instance_dir, game_dir).await
        && (set.0.mc_version != manifest.dependencies.minecraft
            || set.0.loader != loader.kind
            || set.0.loader_version != loader.version)
    {
        tracing::info!("pack update to other versions pending until the network is back");
        stay_installed(state, instance, &set).await?;
        return Ok(prepared);
    }
    let mut changed_instance = false;
    if let Some(managed) = instance.managed_pack.as_mut()
        && managed.pack_id != pack.id
    {
        tracing::info!(from = %managed.pack_id, to = %pack.id, "managed instance follows the member of its version");
        managed.pack_id = pack.id.clone();
        changed_instance = true;
    }
    if instance.mc_version != manifest.dependencies.minecraft || instance.loader != loader {
        tracing::info!(
            from = %instance.mc_version,
            to = %manifest.dependencies.minecraft,
            "managed instance follows its pack"
        );
        instance.mc_version = manifest.dependencies.minecraft.clone();
        instance.loader = loader;
        changed_instance = true;
    }
    if changed_instance {
        state
            .instances
            .update(instance)
            .await
            .map_err(CmdError::from)?;
    }
    prepared.manifest = Some(manifest);
    Ok(prepared)
}

/// Where [`sync_pack_files`] reports (the launch's events, its progress on the launch's one bar)
/// and how it downloads: for the player's launch, or gently for background preparation
/// (`McContext::for_background`).
pub(crate) struct PackSync<'a> {
    pub events: &'a EventSink,
    pub bar: &'a Arc<LaunchBar>,
    pub ctx: &'a McContext,
}

/// After the game files: makes the pack's files match `manifest` (player-added files stay as
/// they are; changes the player made to pack mods are adopted and reported with `ModsNotice`).
/// Emits `PackUpdated` when an installed pack moved to a new version.
pub(crate) async fn sync_pack_files(
    state: &AppState,
    instance: &mut Instance,
    manifest: &PackManifest,
    game_dir: &Path,
    offline: bool,
    PackSync {
        events: on_event,
        bar,
        ctx,
    }: PackSync<'_>,
    cancel: &CancellationToken,
) -> CmdResult<()> {
    // REPAIR-RB: a pack mod's rollback override goes with its hold (going back did not help).
    crate::commands::rollback::end_unheld_rollbacks(state, instance, game_dir).await;
    // The player's versions of pack mods follow the pack again once it caught up (PACK-EDIT;
    // asks Modrinth only when the pack changed such a mod, never offline). A mod held after a
    // crash follows a pack that moved past the version that crashed; the player is told once.
    if !offline {
        let moved_on = crate::commands::packedit::follow_pack(state, manifest, game_dir).await;
        if !moved_on.is_empty() {
            on_event(LaunchEventView::PackRollbackEnded { names: moved_on });
        }
    }
    let previous = PackState::load(game_dir).await.map_err(pack_error)?;
    let first_install = previous.is_none();
    // "Oyun içi katman" installs or removes the overlay's mod (crate::overlay), "Hızlı doku paketi
    // yükleme" the fast packs (crate::fastpack); the player's jars stand in for pack mods.
    let policy = modcenter::quick(game_dir, previous.as_ref()).await;
    let plan = plan_sync(manifest, game_dir, previous.as_ref(), None, &policy)
        .await
        .map_err(pack_error)?;

    let mut changed = 0;
    let mut failed = 0;
    // The installed set starts as it is; the update stays to be done, and to be told, once online.
    let pending = offline && !plan.is_noop() && !plan.downloads.is_empty();
    let minecraft = &manifest.dependencies.minecraft;
    let ready = |state: &&PackState| state.installed_for(minecraft);
    let installed = previous.as_ref().filter(ready);
    if pending && installed.is_none() {
        let files = format!("{} files of a pack not installed yet", plan.downloads.len());
        return Err(pack_error(pl_content::Error::Offline(files)));
    }
    if plan.is_noop() && !offline {
        // What an update that is not wanted any more left waiting (stopped, then taken back).
        discard_incoming(game_dir).await;
    }
    if !plan.is_noop() {
        if pending {
            let back = match installed {
                Some(state) => plan.take_back_arrivals(state).await,
                None => 0,
            };
            tracing::info!(back, "pack update pending until the network is back");
        } else {
            let events = Arc::clone(on_event);
            let bar = Arc::clone(bar);
            let progress: SyncProgressFn = Arc::new(move |p: SyncProgress| {
                let fraction = if p.total_bytes > 0 {
                    p.done_bytes as f64 / p.total_bytes as f64
                } else if p.total_files > 0 {
                    p.done_files as f64 / p.total_files as f64
                } else {
                    1.0
                };
                let remaining = p.total_bytes.saturating_sub(p.done_bytes);
                events(LaunchEventView::Progress(ProgressView {
                    stage: "pack".to_owned(),
                    percent: bar.part_percent(fraction),
                    done_files: p.done_files as u64,
                    total_files: p.total_files as u64,
                    bytes_per_sec: p.bytes_per_sec,
                    eta_secs: (p.bytes_per_sec > 0 && remaining > 0)
                        .then(|| remaining / p.bytes_per_sec),
                }));
            });
            let options = DownloadOptions {
                concurrency: ctx.concurrency(8),
                verify: VerifyMode::Full,
                cancel: cancel.clone(),
                ..DownloadOptions::default()
            };
            let report = apply_sync(&plan, &ctx.downloader, &options, Some(progress))
                .await
                .map_err(pack_error)?;
            changed = report.downloaded + report.deleted + report.restored;
            failed = report.issues.len();
            // Mods this sync put in place get their first settings before the game starts
            // (Chest Tracker's container names off, CHEST-TRACKER).
            modsets::seed_mod_settings(game_dir, &plan.placed_mods(&manifest.projects.items)).await;
        }
    }
    if let Some(notice) = modcenter::notice(&plan, manifest, failed) {
        on_event(LaunchEventView::ModsNotice(notice));
    }

    if first_install {
        let mut servers: Vec<(String, String)> = manifest
            .projects
            .servers
            .iter()
            .map(|s| (s.name.clone(), s.address.clone()))
            .collect();
        if servers.is_empty() {
            servers.push((PROJECTS_NAME.to_owned(), PROJECTS_SERVER.to_owned()));
        }
        add_servers(game_dir, &servers).await;
    }

    let recorded = instance
        .managed_pack
        .as_ref()
        .map(|m| m.version.clone())
        .unwrap_or_default();
    // "Otomatik" memory never goes below what the pack recommends (kept for offline starts).
    let pack_memory = manifest.projects.recommended_memory_mb;
    let memory_changed = instance.pack_memory_mb != pack_memory;
    instance.pack_memory_mb = pack_memory;
    let updated = recorded != manifest.version_id && !pending;
    if updated || memory_changed {
        if updated && let Some(managed) = instance.managed_pack.as_mut() {
            managed.version = manifest.version_id.clone();
        }
        state
            .instances
            .update(instance)
            .await
            .map_err(CmdError::from)?;
        if updated && !first_install && !recorded.is_empty() {
            let changelog = manifest.projects.changelog.trim();
            on_event(LaunchEventView::PackUpdated {
                name: manifest.name.clone(),
                version: manifest.version_id.clone(),
                changelog: (!changelog.is_empty()).then(|| changelog.to_owned()),
                changed_files: changed as u64,
            });
        }
    }
    Ok(())
}
