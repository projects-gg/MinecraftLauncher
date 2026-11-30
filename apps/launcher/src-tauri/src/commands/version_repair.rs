//! VER-MISS: a launch repairs what made SURUM-YOK and BULUNAMADI.loader-version for versions the
//! launcher itself took in. An import kept another launcher's name for the Minecraft version
//! (`Fabric 1.21.4`, `1.14 pre-release 1`), which Mojang's list does not have, or CurseForge's name
//! for the loader version (`0.16.9-1.21.1`), which Fabric does not have: the instance takes the
//! names the sources know, once, and the launch goes on. What cannot be repaired is said with the
//! way out the toast offers ("Sürümü Değiştir").

use pl_lang::pick;
use pl_mc::install::{InstallOptions, McContext};
use pl_mc::instance::{Instance, VersionNames};
use pl_mc::loaders::{LoaderFallback, LoaderKind};
use pl_mc::version::VersionManifest;

use crate::error::{CmdError, CmdResult};
use crate::state::AppState;

/// The code of a launch whose mod loader has no version for the instance's Minecraft version: its
/// toast offers "Sürümü Değiştir" (as SURUM-YOK's does).
pub(crate) const LOADER_UNAVAILABLE: &str = "YUKLEYICI-YOK";

/// YUKLEYICI-YOK: `kind` has nothing for Minecraft `mc`.
pub(crate) fn loader_unavailable(kind: LoaderKind, mc: &str) -> CmdError {
    CmdError::new(
        LOADER_UNAVAILABLE,
        pick(
            "Bu Minecraft sürümü için seçilen mod yükleyici bulunamadı.",
            "The chosen mod loader wasn't found for this Minecraft version.",
        ),
        format!("{kind:?} for {mc}"),
    )
}

/// Before the game files: an instance whose Minecraft version Mojang's list (`manifest`, as the
/// launch has it) does not have as written takes the id it stands for
/// ([`pl_mc::version::repair::closest_id`]), and a Fabric or Quilt version with the Minecraft
/// version written after it loses it. Saved, so the instance reads right everywhere; a version
/// that is not out (or newer than the list) stays as it is. The official pack follows its pack and
/// another installer's version is its own: neither is touched. The save changes only these names,
/// on the instance as it is on disk then ([`save_names`]).
pub(crate) async fn repair_instance_version(
    state: &AppState,
    instance: &mut Instance,
    manifest: Option<&VersionManifest>,
) {
    if instance.managed_pack.is_some() || instance.custom_id().is_some() {
        return;
    }
    let read = VersionNames::of(instance);
    let mut changed = false;
    if let Some(manifest) = manifest
        && let Some(id) = pl_mc::version::repair::closest_id(manifest, &instance.mc_version)
    {
        tracing::warn!(instance = %instance.id, from = %instance.mc_version, to = %id, "the instance's Minecraft version is read as Mojang's id");
        instance.mc_version = id;
        changed = true;
    }
    if matches!(instance.loader.kind, LoaderKind::Fabric | LoaderKind::Quilt)
        && let Some(stored) = instance.loader.version.clone()
        && let Ok(clean) = pl_mc::loaders::normalize_loader_version(
            instance.loader.kind,
            &instance.mc_version,
            &stored,
        )
        && clean != stored
    {
        tracing::warn!(instance = %instance.id, from = %stored, to = %clean, "the instance's loader version is read as the loader's own");
        instance.loader.version = Some(clean);
        changed = true;
    }
    if changed {
        save_names(state, &instance.id, &read, VersionNames::of(instance)).await;
    }
}

/// Saves the names a launch repaired from `read` on the instance as it is on disk now
/// ([`VersionNames::apply`]; VER-MISS review P3-10: the launch's whole copy, read before its
/// downloads and from background preparation too, carried an older name and memory over the
/// player's change made meanwhile). A failed save leaves the launch going on with the repaired
/// names; the next one repairs them again.
async fn save_names(state: &AppState, id: &str, read: &VersionNames, repaired: VersionNames) {
    let result = state
        .instances
        .modify(id, |saved| repaired.apply(saved, read))
        .await;
    if let Err(error) = result {
        tracing::warn!(%error, instance = %id, "could not save the repaired version names");
    }
}

/// [`pl_mc::loaders::install_loader_profile`], and when the loader's own source has no such
/// version for this Minecraft (`BULUNAMADI.loader-version`): its newest stable version instead
/// ([`pl_mc::loaders::replacement_loader_version`]). Returns the version id to launch and the
/// loader version that replaced the instance's, for the caller to keep ([`keep_loader_version`]).
/// A loader with nothing for this Minecraft is YUKLEYICI-YOK.
pub(crate) async fn install_loader_profile_or_newest(
    ctx: &McContext,
    instance: &Instance,
    loader_version: &str,
    offline: bool,
    options: impl Fn() -> InstallOptions,
) -> CmdResult<(String, Option<String>)> {
    let (kind, mc) = (instance.loader.kind, instance.mc_version.as_str());
    let missing = match pl_mc::loaders::install_loader_profile(
        ctx,
        mc,
        kind,
        loader_version,
        options(),
    )
    .await
    {
        Ok(id) => return Ok((id, None)),
        Err(error) if !offline && pl_mc::loaders::is_missing_loader_version(&error) => error,
        Err(error) => return Err(error.into()),
    };
    let replacement =
        match pl_mc::loaders::replacement_loader_version(ctx, kind, mc, loader_version).await {
            Ok(LoaderFallback::Newest(version)) => version,
            Ok(LoaderFallback::Unsupported) => return Err(loader_unavailable(kind, mc)),
            Ok(LoaderFallback::Listed) => return Err(missing.into()),
            Err(error) => {
                tracing::warn!(%error, "the loader's versions could not be listed");
                return Err(missing.into());
            }
        };
    tracing::warn!(instance = %instance.id, from = %loader_version, to = %replacement, "the loader has no such version; installing its newest");
    let id = pl_mc::loaders::install_loader_profile(ctx, mc, kind, &replacement, options())
        .await
        .map_err(CmdError::from)?;
    Ok((id, Some(replacement)))
}

/// The loader version [`install_loader_profile_or_newest`] installed instead of the instance's:
/// the instance keeps it (the next launch asks for it directly).
pub(crate) async fn keep_loader_version(
    state: &AppState,
    instance: &mut Instance,
    version: String,
) {
    let read = VersionNames::of(instance);
    instance.loader.version = Some(version);
    save_names(state, &instance.id, &read, VersionNames::of(instance)).await;
}
