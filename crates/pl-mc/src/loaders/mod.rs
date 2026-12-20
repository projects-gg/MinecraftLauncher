//! Mod loaders. The installers (Fabric, Quilt, Forge, NeoForge) live in submodules of this folder;
//! [`LoaderKind`] is shared by the whole crate (instances, mods, Modrinth, modpacks).
//!
//! - [`list_loader_versions`]: installable loader versions for a Minecraft version, newest first,
//!   cached in `meta/loaders/` so the list also works offline.
//! - [`supported_minecraft_versions`]: which Minecraft versions a loader has builds for (the
//!   version selector of an instance), cached the same way.
//! - [`install_loader`]: writes the loader profile `versions/<id>/<id>.json` (inheriting from the
//!   vanilla version), runs the loader's own install steps (Forge/NeoForge installers) and the
//!   core `install_version`, and returns the version id to launch.
//! - [`loader_profile_id`]: that id, without installing anything.

mod common;
mod fabric;
mod forge;
mod listing;
mod order;

#[cfg(test)]
mod integration_tests;

use std::time::Instant;

use serde::{Deserialize, Serialize};

pub(crate) use forge::{PROFILE_MARKER, installer_outputs_blocking, mark_profile_blocking};
pub use listing::{LoaderVersion, list_loader_versions, supported_minecraft_versions};

use crate::error::{Error, Result};
use crate::install::{InstallOptions, McContext};
use crate::paths::{DataDirs, safe_name};
use listing::NEOFORGE_LEGACY_MC;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub enum LoaderKind {
    Vanilla,
    Fabric,
    Quilt,
    Forge,
    NeoForge,
}

impl LoaderKind {
    /// Loader name as used by the Modrinth API (`loaders` facet).
    pub fn modrinth_name(self) -> Option<&'static str> {
        match self {
            Self::Vanilla => None,
            Self::Fabric => Some("fabric"),
            Self::Quilt => Some("quilt"),
            Self::Forge => Some("forge"),
            Self::NeoForge => Some("neoforge"),
        }
    }

    /// Key used in the `.mrpack` `dependencies` object.
    pub fn mrpack_dependency_key(self) -> Option<&'static str> {
        match self {
            Self::Vanilla => None,
            Self::Fabric => Some("fabric-loader"),
            Self::Quilt => Some("quilt-loader"),
            Self::Forge => Some("forge"),
            Self::NeoForge => Some("neoforge"),
        }
    }

    /// The inverse of [`Self::modrinth_name`]; an empty name is vanilla, an unknown one `None`.
    pub fn from_modrinth_name(name: &str) -> Option<Self> {
        match name.trim().to_ascii_lowercase().as_str() {
            "" | "vanilla" | "minecraft" => Some(Self::Vanilla),
            "fabric" => Some(Self::Fabric),
            "quilt" => Some(Self::Quilt),
            "forge" => Some(Self::Forge),
            "neoforge" => Some(Self::NeoForge),
            _ => None,
        }
    }

    pub fn from_mrpack_dependency_key(key: &str) -> Option<Self> {
        match key {
            "fabric-loader" => Some(Self::Fabric),
            "quilt-loader" => Some(Self::Quilt),
            "forge" => Some(Self::Forge),
            "neoforge" => Some(Self::NeoForge),
            _ => None,
        }
    }

    pub fn display_name(self) -> &'static str {
        match self {
            Self::Vanilla => "Vanilla",
            Self::Fabric => "Fabric",
            Self::Quilt => "Quilt",
            Self::Forge => "Forge",
            Self::NeoForge => "NeoForge",
        }
    }
}

/// Loader version as used in ids and by the installers: trimmed; Forge Maven versions
/// (`1.20.1-47.4.10`, `1.7.10-10.13.4.1614-1.7.10`) are reduced to the loader part, NeoForge
/// 1.20.1 Maven versions (`1.20.1-47.1.106`) lose the Minecraft prefix, and Fabric and Quilt
/// versions the Minecraft version CurseForge writes after them (`0.16.9-1.21.1`; VER-MISS: such an
/// instance asked Fabric for a loader it does not have, BULUNAMADI.loader-version).
pub fn normalize_loader_version(kind: LoaderKind, mc: &str, loader: &str) -> Result<String> {
    if kind == LoaderKind::Vanilla {
        return Ok(String::new());
    }
    let loader = loader.trim();
    let without_mc = loader
        .strip_prefix(mc)
        .and_then(|rest| rest.strip_prefix('-'));
    let normalized = match kind {
        LoaderKind::Forge => {
            let rest = without_mc.unwrap_or(loader);
            rest.split('-').next().unwrap_or(rest)
        }
        LoaderKind::NeoForge if mc == NEOFORGE_LEGACY_MC => without_mc.unwrap_or(loader),
        LoaderKind::Fabric | LoaderKind::Quilt if !mc.is_empty() => loader
            .strip_suffix(mc)
            .and_then(|rest| rest.strip_suffix('-'))
            .filter(|rest| !rest.is_empty())
            .unwrap_or(loader),
        _ => loader,
    };
    if normalized.is_empty()
        || normalized
            .chars()
            .any(|c| c.is_whitespace() || c.is_control() || matches!(c, '/' | '\\' | ':'))
    {
        return Err(Error::Invalid(format!(
            "{} version `{loader}`",
            kind.display_name()
        )));
    }
    Ok(normalized.to_owned())
}

/// Version id [`install_loader`] installs and returns for this loader:
/// `fabric-loader-<loader>-<mc>`, `quilt-loader-<loader>-<mc>`, `<mc>-forge-<loader>`,
/// `neoforge-<loader>` (`1.20.1-neoforge-<loader>` for NeoForge on 1.20.1), or `mc` for vanilla.
pub fn loader_profile_id(
    kind: LoaderKind,
    mc_version: &str,
    loader_version: &str,
) -> Result<String> {
    let mc = mc_version.trim();
    safe_name(mc)?;
    let loader = normalize_loader_version(kind, mc, loader_version)?;
    let id = match kind {
        LoaderKind::Vanilla => mc.to_owned(),
        LoaderKind::Fabric => format!("fabric-loader-{loader}-{mc}"),
        LoaderKind::Quilt => format!("quilt-loader-{loader}-{mc}"),
        LoaderKind::Forge => format!("{mc}-forge-{loader}"),
        LoaderKind::NeoForge if mc == NEOFORGE_LEGACY_MC => format!("{mc}-neoforge-{loader}"),
        LoaderKind::NeoForge => format!("neoforge-{loader}"),
    };
    safe_name(&id)?;
    Ok(id)
}

/// The mod loader and loader version whose profile the launcher names `id` on top of Minecraft
/// `minecraft` (the profile's `inheritsFrom`): exactly what [`loader_profile_id`] gives back,
/// never a look-alike (`1.21.1-forge-52.0.16-OptiFine` is none).
pub fn profile_of(id: &str, minecraft: &str) -> Option<(LoaderKind, String)> {
    let mc = minecraft.trim();
    let candidates = [
        (
            LoaderKind::Fabric,
            id.strip_prefix("fabric-loader-")
                .and_then(|rest| rest.strip_suffix(mc))
                .and_then(|rest| rest.strip_suffix('-')),
        ),
        (
            LoaderKind::Quilt,
            id.strip_prefix("quilt-loader-")
                .and_then(|rest| rest.strip_suffix(mc))
                .and_then(|rest| rest.strip_suffix('-')),
        ),
        (
            LoaderKind::Forge,
            id.strip_prefix(mc)
                .and_then(|rest| rest.strip_prefix("-forge-")),
        ),
        (
            LoaderKind::NeoForge,
            if mc == NEOFORGE_LEGACY_MC {
                id.strip_prefix(mc)
                    .and_then(|rest| rest.strip_prefix("-neoforge-"))
            } else {
                id.strip_prefix("neoforge-")
            },
        ),
    ];
    candidates.into_iter().find_map(|(kind, loader)| {
        let loader = loader.filter(|l| !l.is_empty())?;
        (loader_profile_id(kind, mc, loader).ok()? == id).then(|| (kind, loader.to_owned()))
    })
}

/// Whether the launcher wrote the loader profile `id` (its mark in the folder; CUSTOM-VER).
pub fn launcher_wrote(dirs: &DataDirs, id: &str) -> bool {
    dirs.version_dir(id)
        .is_ok_and(|dir| dir.join(PROFILE_MARKER).is_file())
}

/// Install `kind` `loader_version` for Minecraft `mc_version` and everything a launch needs;
/// returns the version id to launch (a profile that `inheritsFrom` the vanilla version).
///
/// Idempotent: files that verify (per `options.verify`) are kept, so this is also the repair and
/// the pre-launch check. With `options.offline` nothing is downloaded; it succeeds when the loader
/// was installed before and fails with [`Error::Offline`] otherwise. `LoaderKind::Vanilla`
/// installs the vanilla version (`loader_version` is ignored).
///
/// Errors: [`Error::NotFound`] for unknown loader versions, [`Error::Process`] when a Forge or
/// NeoForge installer step fails (with the end of its output), [`Error::Invalid`] for profiles or
/// installers that do not fit, [`Error::Cancelled`] when `options.cancel` fires.
pub async fn install_loader(
    ctx: &McContext,
    mc_version: &str,
    kind: LoaderKind,
    loader_version: &str,
    options: InstallOptions,
) -> Result<String> {
    let mc = mc_version.trim();
    let id = loader_profile_id(kind, mc, loader_version)?;
    let loader = normalize_loader_version(kind, mc, loader_version)?;
    let started = Instant::now();
    let result = match kind {
        LoaderKind::Vanilla => match common::manifest_for(ctx, &options).await {
            Ok(manifest) => common::finish(ctx, &id, manifest.as_ref(), &options).await,
            Err(error) => Err(error),
        },
        LoaderKind::Fabric | LoaderKind::Quilt => {
            fabric::install(ctx, kind, mc, &loader, &id, &options).await
        }
        LoaderKind::Forge | LoaderKind::NeoForge => {
            forge::install(ctx, kind, mc, &loader, &id, &options).await
        }
    };
    match &result {
        Ok(_) => tracing::info!(
            %id,
            offline = options.offline,
            elapsed_ms = started.elapsed().as_millis() as u64,
            "loader ready"
        ),
        Err(error) => tracing::warn!(%id, %error, "loader install failed"),
    }
    result
}

/// Whether `error` says the loader's own source has no such version of it for that Minecraft
/// version: Fabric's and Quilt's meta answer 400/404 for the profile, Forge's list lacks it
/// (`Error::NotFound("Fabric 0.16.9-1.21.1 for Minecraft 1.21.1")`), a NeoForge version is made for
/// another Minecraft (VER-MISS).
pub fn is_missing_loader_version(error: &Error) -> bool {
    match error {
        Error::NotFound(what) => {
            [
                LoaderKind::Fabric,
                LoaderKind::Quilt,
                LoaderKind::Forge,
                LoaderKind::NeoForge,
            ]
            .iter()
            .any(|kind| what.starts_with(&format!("{} ", kind.display_name())))
                && what.contains(" for Minecraft ")
        }
        Error::Invalid(what) => {
            what.starts_with("NeoForge ") && what.contains(" is not made for Minecraft ")
        }
        _ => false,
    }
}

/// What a loader's list says of a version its source did not have ([`replacement_loader_version`]).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LoaderFallback {
    /// The list has it after all: the failure was something else.
    Listed,
    /// The version to install instead.
    Newest(String),
    /// The loader has no version for that Minecraft at all.
    Unsupported,
}

/// What to install instead of `stored` when the loader's own source does not have it for Minecraft
/// `mc_version` (VER-MISS: another launcher's odd name for it, a build taken down): the loader's
/// newest stable version for that Minecraft, else its newest. Fabric and Quilt load the mods made
/// for older loaders, and a Forge build those of older builds for the same Minecraft, so the newest
/// is the safe pick.
pub async fn replacement_loader_version(
    ctx: &McContext,
    kind: LoaderKind,
    mc_version: &str,
    stored: &str,
) -> Result<LoaderFallback> {
    if kind == LoaderKind::Vanilla {
        return Ok(LoaderFallback::Listed);
    }
    let mc = mc_version.trim();
    let wanted =
        normalize_loader_version(kind, mc, stored).unwrap_or_else(|_| stored.trim().to_owned());
    let listed = list_loader_versions(ctx, kind, mc).await?;
    Ok(pick_replacement(&listed, &wanted))
}

fn pick_replacement(listed: &[LoaderVersion], wanted: &str) -> LoaderFallback {
    if listed.iter().any(|v| v.version == wanted) {
        return LoaderFallback::Listed;
    }
    listed
        .iter()
        .find(|v| v.stable)
        .or_else(|| listed.first())
        .map_or(LoaderFallback::Unsupported, |v| {
            LoaderFallback::Newest(v.version.clone())
        })
}

/// Whether [`install_loader_profile`] leaves the game's files to the caller: Fabric and Quilt,
/// whose only own step is their profile. Forge and NeoForge run installer steps on the game's
/// files, so they install those themselves.
pub fn profile_only(kind: LoaderKind) -> bool {
    matches!(kind, LoaderKind::Fabric | LoaderKind::Quilt)
}

/// [`install_loader`] for a caller that installs the returned version's game files itself right
/// after (a launch, LAUNCH-SPEED): for [`profile_only`] loaders only the profile is put in place,
/// so the game's files are checked once per launch instead of twice (and Mojang's version list is
/// not fetched a second time). Other loaders install as [`install_loader`] does.
pub async fn install_loader_profile(
    ctx: &McContext,
    mc_version: &str,
    kind: LoaderKind,
    loader_version: &str,
    options: InstallOptions,
) -> Result<String> {
    if !profile_only(kind) {
        return install_loader(ctx, mc_version, kind, loader_version, options).await;
    }
    let mc = mc_version.trim();
    let id = loader_profile_id(kind, mc, loader_version)?;
    let loader = normalize_loader_version(kind, mc, loader_version)?;
    let started = Instant::now();
    match fabric::ensure_profile(ctx, kind, mc, &loader, &id, &options).await {
        Ok(()) => {
            tracing::info!(
                %id,
                offline = options.offline,
                elapsed_ms = started.elapsed().as_millis() as u64,
                "loader profile ready"
            );
            Ok(id)
        }
        Err(error) => {
            tracing::warn!(%id, %error, "loader install failed");
            Err(error)
        }
    }
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use pl_net::{Http, HttpConfig};

    use super::*;
    use crate::paths::DataDirs;
    use crate::platform::{Arch, Os, Platform};

    /// VER-MISS: CurseForge's `fabric-0.16.9-1.21.1` came over as the loader version
    /// `0.16.9-1.21.1`; Fabric's meta answers 400 "no loader version found" for it (checked
    /// 30 Nov 2026). The id and the installer's version are the loader's own.
    #[test]
    fn loader_versions_with_the_minecraft_version_last() {
        let norm = |kind, mc, v| normalize_loader_version(kind, mc, v).unwrap();
        assert_eq!(
            norm(LoaderKind::Fabric, "1.21.1", "0.16.9-1.21.1"),
            "0.16.9"
        );
        assert_eq!(
            norm(LoaderKind::Quilt, "1.21.1", "0.26.4-beta.1-1.21.1"),
            "0.26.4-beta.1"
        );
        // Only that Minecraft version, only at the end.
        assert_eq!(
            norm(LoaderKind::Fabric, "1.21.4", "0.16.9-1.21.1"),
            "0.16.9-1.21.1"
        );
        assert_eq!(norm(LoaderKind::Quilt, "26.3", "0.30.1"), "0.30.1");
        assert_eq!(
            loader_profile_id(LoaderKind::Fabric, "1.21.1", "0.16.9-1.21.1").unwrap(),
            "fabric-loader-0.16.9-1.21.1"
        );
        assert_eq!(
            fabric::profile_url(
                LoaderKind::Fabric,
                "1.21.1",
                &norm(LoaderKind::Fabric, "1.21.1", "0.16.9-1.21.1")
            )
            .unwrap(),
            "https://meta.fabricmc.net/v2/versions/loader/1.21.1/0.16.9/profile/json"
        );
    }

    #[test]
    fn a_missing_loader_version_is_replaced_by_the_newest_stable() {
        let v = |version: &str, stable| LoaderVersion {
            version: version.to_owned(),
            stable,
            recommended: false,
        };
        let listed = [v("0.17.4", false), v("0.17.3", true), v("0.16.9", true)];
        assert_eq!(
            pick_replacement(&listed, "0.16.9-1.21.1"),
            LoaderFallback::Newest("0.17.3".into())
        );
        // Listed after all: the failure was something else.
        assert_eq!(pick_replacement(&listed, "0.16.9"), LoaderFallback::Listed);
        // Only unstable builds: the newest.
        assert_eq!(
            pick_replacement(&[v("21.1.0-beta", false)], "x"),
            LoaderFallback::Newest("21.1.0-beta".into())
        );
        // Nothing for that Minecraft: nothing to pick.
        assert_eq!(pick_replacement(&[], "x"), LoaderFallback::Unsupported);

        assert!(is_missing_loader_version(&Error::NotFound(
            "Fabric 0.16.9-1.21.1 for Minecraft 1.21.1".into()
        )));
        assert!(is_missing_loader_version(&Error::NotFound(
            "Forge 47.9.9 for Minecraft 1.20.1".into()
        )));
        assert!(is_missing_loader_version(&Error::Invalid(
            "NeoForge 21.1.77 is not made for Minecraft 1.21.4".into()
        )));
        assert!(!is_missing_loader_version(&Error::NotFound(
            "client jar of 26.1.2".into()
        )));
        assert!(!is_missing_loader_version(&Error::Invalid(
            "Fabric profile has no mainClass".into()
        )));
        assert!(!is_missing_loader_version(&Error::Offline(
            crate::Need::Loader
        )));
    }

    #[test]
    fn profile_names_are_read_back_exactly() {
        let read = |id: &str, mc: &str| profile_of(id, mc);
        assert_eq!(
            read("fabric-loader-0.20.1-1.21.11", "1.21.11"),
            Some((LoaderKind::Fabric, "0.20.1".to_owned()))
        );
        assert_eq!(
            read("quilt-loader-0.30.1-26.3", "26.3"),
            Some((LoaderKind::Quilt, "0.30.1".to_owned()))
        );
        assert_eq!(
            read("1.21.11-forge-61.2.5", "1.21.11"),
            Some((LoaderKind::Forge, "61.2.5".to_owned()))
        );
        assert_eq!(
            read("neoforge-21.11.38-beta", "1.21.11"),
            Some((LoaderKind::NeoForge, "21.11.38-beta".to_owned()))
        );
        assert_eq!(
            read("1.20.1-neoforge-47.1.106", "1.20.1"),
            Some((LoaderKind::NeoForge, "47.1.106".to_owned()))
        );
        // Look-alikes other installers write are not the launcher's.
        assert_eq!(read("1.20.1-forge-47.2.0-OptiFine_HD_U_I6", "1.20.1"), None);
        assert_eq!(read("iris-fabric-loader-0.16.5-1.21.1", "1.21.1"), None);
        assert_eq!(read("fabric-loader-0.16.5-1.21.1", "1.21.4"), None);
        assert_eq!(read("1.21.11-OptiFine_HD_U_J9", "1.21.11"), None);
        assert_eq!(read("neoforge-21.11.38-beta", "1.20.1"), None);
    }

    #[test]
    fn mrpack_keys_round_trip() {
        for kind in [
            LoaderKind::Fabric,
            LoaderKind::Quilt,
            LoaderKind::Forge,
            LoaderKind::NeoForge,
        ] {
            let key = kind.mrpack_dependency_key().unwrap();
            assert_eq!(LoaderKind::from_mrpack_dependency_key(key), Some(kind));
        }
        assert_eq!(LoaderKind::Vanilla.mrpack_dependency_key(), None);
        for kind in [
            LoaderKind::Fabric,
            LoaderKind::Quilt,
            LoaderKind::Forge,
            LoaderKind::NeoForge,
        ] {
            let name = kind.modrinth_name().unwrap();
            assert_eq!(LoaderKind::from_modrinth_name(name), Some(kind));
        }
        assert_eq!(
            LoaderKind::from_modrinth_name(""),
            Some(LoaderKind::Vanilla)
        );
        assert_eq!(LoaderKind::from_modrinth_name("liteloader"), None);
    }

    #[test]
    fn profile_ids() {
        let id = |kind, mc, loader| loader_profile_id(kind, mc, loader).unwrap();
        assert_eq!(
            id(LoaderKind::Fabric, "1.21.1", "0.16.10"),
            "fabric-loader-0.16.10-1.21.1"
        );
        assert_eq!(
            id(LoaderKind::Quilt, "1.21.1", " 0.29.2 "),
            "quilt-loader-0.29.2-1.21.1"
        );
        assert_eq!(
            id(LoaderKind::Forge, "1.20.1", "47.4.10"),
            "1.20.1-forge-47.4.10"
        );
        assert_eq!(
            id(LoaderKind::Forge, "1.20.1", "1.20.1-47.4.10"),
            "1.20.1-forge-47.4.10",
            "Maven versions are accepted"
        );
        assert_eq!(
            id(LoaderKind::Forge, "1.7.10", "1.7.10-10.13.4.1614-1.7.10"),
            "1.7.10-forge-10.13.4.1614"
        );
        assert_eq!(
            id(LoaderKind::Forge, "1.7.10", "10.13.4.1614-1.7.10"),
            "1.7.10-forge-10.13.4.1614"
        );
        assert_eq!(
            id(LoaderKind::NeoForge, "1.21.1", "21.1.262"),
            "neoforge-21.1.262"
        );
        assert_eq!(
            id(LoaderKind::NeoForge, "26.3", "26.3.0.83"),
            "neoforge-26.3.0.83"
        );
        assert_eq!(
            id(LoaderKind::NeoForge, "1.20.1", "1.20.1-47.1.106"),
            "1.20.1-neoforge-47.1.106"
        );
        assert_eq!(id(LoaderKind::Vanilla, "1.21.1", "ignored"), "1.21.1");
        for (kind, mc, loader) in [
            (LoaderKind::Fabric, "1.21.1", ""),
            (LoaderKind::Fabric, "1.21.1", "a b"),
            (LoaderKind::Fabric, "1.21.1", "../x"),
            (LoaderKind::Forge, "1.20.1", "1.20.1-"),
            (LoaderKind::Fabric, "../1.21.1", "0.16.10"),
            (LoaderKind::Fabric, "", "0.16.10"),
        ] {
            assert!(
                loader_profile_id(kind, mc, loader).is_err(),
                "{kind:?} {mc} {loader}"
            );
        }
    }

    /// Public futures must be `Send` when awaited inside a spawned task (Tauri commands).
    #[test]
    fn public_futures_are_send() {
        fn require_send<F: std::future::Future + Send + 'static>(_future: F) {}
        let ctx = McContext::new(
            Http::new(HttpConfig::new("pl-mc-test")).unwrap(),
            DataDirs::new("unused"),
        );
        let list_ctx = ctx.clone();
        require_send(async move {
            let _ = list_loader_versions(&list_ctx, LoaderKind::Forge, "1.20.1").await;
        });
        require_send(async move {
            let _ = install_loader(
                &ctx,
                "1.20.1",
                LoaderKind::Forge,
                "47.4.10",
                InstallOptions::default(),
            )
            .await;
        });
    }

    fn write(path: &Path, bytes: &[u8]) {
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, bytes).unwrap();
    }

    /// Offline installs use only what is on disk: a missing profile (or, for Forge, an install
    /// marker whose files no longer verify) is `Error::Offline`; a complete install succeeds.
    #[tokio::test]
    async fn offline_installs_use_installed_files_only() {
        let tmp = tempfile::tempdir().unwrap();
        let ctx = McContext::new(
            Http::new(HttpConfig::new("pl-mc-test")).unwrap(),
            DataDirs::new(tmp.path()),
        )
        .with_platform(Platform::new(Os::Linux, Arch::X86_64, "6.1"));
        let dirs = ctx.dirs.clone();
        let offline = || InstallOptions {
            offline: true,
            ..InstallOptions::default()
        };

        // An installed vanilla 1.12.2 with its Java 8 runtime.
        let runtime = dirs.runtime_dir("jre-legacy", "linux").unwrap();
        write(&runtime.join("bin").join("java"), b"");
        write(
            &runtime.join(".projects-runtime.json"),
            br#"{"component": "jre-legacy", "platform": "linux", "version": "8u202", "manifestSha1": "x"}"#,
        );
        write(
            &dirs.version_json("1.12.2").unwrap(),
            br#"{"id": "1.12.2", "type": "release", "mainClass": "net.minecraft.client.main.Main",
                "minecraftArguments": "--username ${auth_player_name}",
                "assetIndex": {"id": "1.12", "sha1": "00", "url": "https://example.invalid/1.12.json"},
                "downloads": {"client": {"sha1": "00", "url": "https://example.invalid/client.jar"}},
                "libraries": [{"name": "com.example:lib:1.0"}]}"#,
        );
        write(
            &dirs.asset_index_file("1.12").unwrap(),
            br#"{"objects": {}}"#,
        );
        write(
            &dirs
                .library_file("com/example/lib/1.0/lib-1.0.jar")
                .unwrap(),
            b"jar",
        );
        write(&dirs.version_jar("1.12.2").unwrap(), b"client");

        // Vanilla through the same entry point.
        assert_eq!(
            install_loader(&ctx, "1.12.2", LoaderKind::Vanilla, "", offline())
                .await
                .unwrap(),
            "1.12.2"
        );

        // Fabric: only the profile and its libraries are needed.
        assert!(matches!(
            install_loader(&ctx, "1.12.2", LoaderKind::Fabric, "0.16.10", offline()).await,
            Err(Error::Offline(_))
        ));
        let fabric_id = loader_profile_id(LoaderKind::Fabric, "1.12.2", "0.16.10").unwrap();
        write(
            &dirs.version_json(&fabric_id).unwrap(),
            format!(
                r#"{{"id": "{fabric_id}", "inheritsFrom": "1.12.2",
                    "mainClass": "net.fabricmc.loader.impl.launch.knot.KnotClient",
                    "libraries": [{{"name": "net.fabricmc:fabric-loader:0.16.10", "url": "https://maven.fabricmc.net/"}}]}}"#
            )
            .as_bytes(),
        );
        write(
            &dirs
                .library_file("net/fabricmc/fabric-loader/0.16.10/fabric-loader-0.16.10.jar")
                .unwrap(),
            b"loader",
        );
        assert_eq!(
            install_loader(&ctx, "1.12.2", LoaderKind::Fabric, "0.16.10", offline())
                .await
                .unwrap(),
            fabric_id
        );

        // Forge: the profile alone is not enough, the install marker must verify too.
        let forge_id = loader_profile_id(LoaderKind::Forge, "1.12.2", "14.23.5.2859").unwrap();
        let forge_path =
            "net/minecraftforge/forge/1.12.2-14.23.5.2859/forge-1.12.2-14.23.5.2859.jar";
        let forge_jar = dirs.library_file(forge_path).unwrap();
        write(&forge_jar, b"forge");
        let sha1 = pl_net::hash_bytes(b"forge", pl_net::HashAlgo::Sha1);
        write(
            &dirs.version_json(&forge_id).unwrap(),
            format!(
                r#"{{"id": "{forge_id}", "inheritsFrom": "1.12.2", "mainClass": "net.minecraft.launchwrapper.Launch",
                    "minecraftArguments": "--username ${{auth_player_name}} --tweakClass net.minecraftforge.fml.common.launcher.FMLTweaker",
                    "libraries": [{{"name": "net.minecraftforge:forge:1.12.2-14.23.5.2859",
                        "downloads": {{"artifact": {{"path": "{forge_path}", "url": "", "sha1": "{sha1}", "size": 5}}}}}}]}}"#
            )
            .as_bytes(),
        );
        assert!(matches!(
            install_loader(&ctx, "1.12.2", LoaderKind::Forge, "14.23.5.2859", offline()).await,
            Err(Error::Offline(_))
        ));
        write(
            &dirs
                .version_dir(&forge_id)
                .unwrap()
                .join("projects-loader.json"),
            format!(
                r#"{{"format": 1, "kind": "forge", "minecraft": "1.12.2", "loader": "14.23.5.2859",
                    "files": [{{"path": "libraries/{forge_path}", "sha1": "{sha1}", "size": 5}}]}}"#
            )
            .as_bytes(),
        );
        assert_eq!(
            install_loader(
                &ctx,
                "1.12.2",
                LoaderKind::Forge,
                "1.12.2-14.23.5.2859",
                offline()
            )
            .await
            .unwrap(),
            forge_id
        );
        assert!(
            dirs.version_jar(&forge_id).unwrap().is_file(),
            "client jar linked"
        );

        std::fs::remove_file(&forge_jar).unwrap();
        assert!(matches!(
            install_loader(&ctx, "1.12.2", LoaderKind::Forge, "14.23.5.2859", offline()).await,
            Err(Error::Offline(_))
        ));
    }

    /// A launch's loader step (`install_loader_profile`) puts only Fabric's and Quilt's profile in
    /// place and leaves the game's files to the launch's own install, which checks them once; the
    /// other loaders install everything as `install_loader` does.
    #[tokio::test]
    async fn profile_only_loaders_leave_the_game_files_to_the_launch() {
        let tmp = tempfile::tempdir().unwrap();
        let ctx = McContext::new(
            Http::new(HttpConfig::new("pl-mc-test")).unwrap(),
            DataDirs::new(tmp.path()),
        )
        .with_platform(Platform::new(Os::Linux, Arch::X86_64, "6.1"));
        let dirs = ctx.dirs.clone();
        let offline = || InstallOptions {
            offline: true,
            ..InstallOptions::default()
        };
        assert!(profile_only(LoaderKind::Fabric) && profile_only(LoaderKind::Quilt));
        assert!(!profile_only(LoaderKind::Forge) && !profile_only(LoaderKind::NeoForge));
        assert!(!profile_only(LoaderKind::Vanilla));

        // No profile yet: nothing to launch offline.
        assert!(matches!(
            install_loader_profile(&ctx, "26.1.2", LoaderKind::Fabric, "0.19.5", offline()).await,
            Err(Error::Offline(_))
        ));

        // The profile alone, none of the game's files (no vanilla JSON, no loader library).
        let fabric_id = loader_profile_id(LoaderKind::Fabric, "26.1.2", "0.19.5").unwrap();
        write(
            &dirs.version_json(&fabric_id).unwrap(),
            format!(
                r#"{{"id": "{fabric_id}", "inheritsFrom": "26.1.2",
                    "mainClass": "net.fabricmc.loader.impl.launch.knot.KnotClient",
                    "libraries": [{{"name": "net.fabricmc:fabric-loader:0.19.5", "url": "https://maven.fabricmc.net/"}}]}}"#
            )
            .as_bytes(),
        );
        assert!(matches!(
            install_loader(&ctx, "26.1.2", LoaderKind::Fabric, "0.19.5", offline()).await,
            Err(Error::Offline(_))
        ));
        assert_eq!(
            install_loader_profile(&ctx, "26.1.2", LoaderKind::Fabric, "0.19.5", offline())
                .await
                .unwrap(),
            fabric_id
        );
        assert!(
            !dirs
                .library_file("net/fabricmc/fabric-loader/0.19.5/fabric-loader-0.19.5.jar")
                .unwrap()
                .exists(),
            "the game's files are the launch's to install"
        );

        // Forge goes through the whole install.
        assert!(matches!(
            install_loader_profile(&ctx, "1.12.2", LoaderKind::Forge, "14.23.5.2859", offline())
                .await,
            Err(Error::Offline(_))
        ));
    }
}
