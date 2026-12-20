//! Fabric and Quilt: the launcher profile comes ready-made from their meta servers
//! (`/versions/loader/<mc>/<loader>/profile/json`); its libraries are plain Maven coordinates with
//! a repository `url` (plus `sha1`/`size` on Fabric) that the core installer downloads.

use pl_net::{NetError, VerifyMode};
use serde_json::Value;

use crate::error::{Error, Need, Result};
use crate::install::{InstallOptions, McContext};
use crate::loaders::LoaderKind;
use crate::loaders::common::{
    Progress, check_cancel, existing_profile, finish, manifest_for, prepare_profile, write_profile,
};
use crate::loaders::listing::{FABRIC_META_URL, QUILT_META_URL, meta_url};
use crate::version::reach::{PATIENT_WAITS, patiently};

/// Profile JSON URL of `loader` for `mc`.
pub(super) fn profile_url(kind: LoaderKind, mc: &str, loader: &str) -> Result<String> {
    let base = match kind {
        LoaderKind::Fabric => FABRIC_META_URL,
        LoaderKind::Quilt => QUILT_META_URL,
        other => return Err(Error::Unsupported(format!("{other:?} has no meta profile"))),
    };
    meta_url(base, &["versions", "loader", mc, loader, "profile", "json"])
}

pub(super) async fn install(
    ctx: &McContext,
    kind: LoaderKind,
    mc: &str,
    loader: &str,
    id: &str,
    options: &InstallOptions,
) -> Result<String> {
    ensure_profile(ctx, kind, mc, loader, id, options).await?;
    let manifest = manifest_for(ctx, options).await?;
    finish(ctx, id, manifest.as_ref(), options).await
}

/// The loader's own step alone: its profile in place (fetched when missing, or again for a full
/// check). The game's files, its libraries included, are left to the core install.
pub(super) async fn ensure_profile(
    ctx: &McContext,
    kind: LoaderKind,
    mc: &str,
    loader: &str,
    id: &str,
    options: &InstallOptions,
) -> Result<()> {
    let progress = Progress::new(options);
    let installed = existing_profile(ctx, id, mc).await.is_some();
    // Profiles never change for a loader/Minecraft pair; only a full repair fetches it again.
    let reuse = installed && (options.offline || options.verify != VerifyMode::Full);
    if !reuse {
        if options.offline {
            tracing::warn!(%id, "loader profile missing in offline mode");
            return Err(Error::Offline(Need::Loader));
        }
        check_cancel(options)?;
        // The profile is the loader's only own step; its libraries come with the core install.
        progress.loader(0, 1);
        let url = profile_url(kind, mc, loader)?;
        // Not installed yet, the game cannot start without it (NET-OFFLINE): a line that broke
        // for a moment is waited for. An installed one goes on with what it has.
        let waits: &[std::time::Duration] = if installed { &[] } else { &PATIENT_WAITS };
        let fetched = pl_net::until_cancelled(
            &options.cancel,
            patiently(waits, || async { Ok(ctx.http.get_bytes(&url).await?) }),
        )
        .await;
        match fetched {
            Ok(bytes) => {
                let value: Value = serde_json::from_slice(&bytes)
                    .map_err(|e| Error::json(format!("{} profile", kind.display_name()), e))?;
                let value =
                    prepare_profile(value, id, mc, &format!("{} profile", kind.display_name()))?;
                write_profile(ctx, id, &value).await?;
                // The launcher's mark: "Özel" (CUSTOM-VER) leaves its own profiles out.
                if let Err(error) =
                    super::forge::mark_profile(&ctx.dirs, id, kind, mc, loader).await
                {
                    tracing::warn!(%error, %id, "could not mark the loader profile");
                }
                progress.loader(1, 1);
                tracing::info!(%id, "loader profile written");
            }
            Err(Error::Net(NetError::Status {
                status: 400 | 404, ..
            })) => {
                return Err(Error::NotFound(format!(
                    "{} {loader} for Minecraft {mc}",
                    kind.display_name()
                )));
            }
            Err(error) if installed && error.is_offline() && !error.is_cancelled() => {
                tracing::warn!(%error, %id, "profile refresh failed, keeping the installed one");
            }
            Err(error) => return Err(error),
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn profile_urls() {
        assert_eq!(
            profile_url(LoaderKind::Fabric, "1.21.1", "0.16.10").unwrap(),
            "https://meta.fabricmc.net/v2/versions/loader/1.21.1/0.16.10/profile/json"
        );
        assert_eq!(
            profile_url(LoaderKind::Quilt, "26.3", "0.30.1").unwrap(),
            "https://meta.quiltmc.org/v3/versions/loader/26.3/0.30.1/profile/json"
        );
        assert!(profile_url(LoaderKind::Forge, "1.20.1", "47.4.10").is_err());
    }
}
