//! Installing Modrinth versions into a game directory.

use std::collections::HashMap;
use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

use parking_lot::Mutex;
use pl_net::{
    CancellationToken, Checksum, DownloadItem, DownloadOptions, DownloadProgress, Downloader,
    HashAlgo, ProgressFn, VerifyMode,
};
use serde::{Deserialize, Serialize};

use super::index::{AddonRecord, AddonSource, DISABLED_SUFFIX, HeldUpdate, index_key};
use super::{AddonEntry, Addons, SeenFile, now_ms};
use crate::error::{Error, Result};
use crate::gamefiles::ImportKind;
use crate::gamefiles::fsops::{blocking, modified_ms};
use crate::modpack::safe_path::validate_file_name;
use crate::modrinth::{
    ModrinthClient, ModrinthDependencyConflict, ModrinthDependencyResolution, ModrinthInstalled,
    ModrinthResolveTarget, ModrinthUnresolvedDependency, ModrinthVersion,
};
use crate::mods::check::CheckEnvironment;
use crate::mods::guard::{Held, IncomingJar, updates_to_hold};
use crate::mods::scan::{ModScanner, ScannedJar, scan_jar_file};

/// Progress of [`Addons::install`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(tag = "stage", rename_all = "camelCase")]
pub enum AddonProgress {
    /// Looking at installed files and resolving dependencies.
    Resolving,
    #[serde(rename_all = "camelCase")]
    Downloading {
        done_files: u64,
        total_files: u64,
        done_bytes: u64,
        total_bytes: u64,
        bytes_per_sec: u64,
    },
    /// Replacing older files and updating the index.
    Finishing,
}

pub type AddonProgressFn = Arc<dyn Fn(AddonProgress) + Send + Sync>;

#[derive(Clone)]
pub struct AddonInstallOptions {
    /// Also install required dependencies (mods only).
    pub with_dependencies: bool,
    /// Parallel downloads.
    pub concurrency: usize,
    pub cancel: CancellationToken,
    pub progress: Option<AddonProgressFn>,
    /// The game the mods are for: new jars are read before they replace the old ones, and an
    /// update that would stop a mod that works stays out ([`AddonInstallReport::held`], UPD-PAIR).
    pub hold_breaking: Option<CheckEnvironment>,
}

impl Default for AddonInstallOptions {
    fn default() -> Self {
        Self {
            with_dependencies: true,
            concurrency: 6,
            cancel: CancellationToken::new(),
            progress: None,
            hold_breaking: None,
        }
    }
}

impl std::fmt::Debug for AddonInstallOptions {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("AddonInstallOptions")
            .field("with_dependencies", &self.with_dependencies)
            .field("concurrency", &self.concurrency)
            .field("hold_breaking", &self.hold_breaking)
            .finish()
    }
}

/// A file [`Addons::install`] put in place (or found already there).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct AddonInstalled {
    pub kind: ImportKind,
    pub project_id: String,
    pub version_id: String,
    pub version_number: String,
    pub title: Option<String>,
    pub file_name: String,
    /// Installed because another project requires it.
    pub dependency: bool,
}

/// An update left out because it does not work with another installed mod (UPD-PAIR).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct AddonHeld {
    pub project_id: String,
    pub title: Option<String>,
    pub version_number: String,
    /// The mod it does not work with.
    pub because: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct AddonInstallReport {
    /// New files, the requested versions first, then dependencies.
    pub installed: Vec<AddonInstalled>,
    /// Requested versions that were already installed.
    pub already_installed: Vec<AddonInstalled>,
    /// Older files of the same projects that were removed.
    pub replaced: Vec<String>,
    /// Required dependencies that could not be installed.
    pub unresolved: Vec<ModrinthUnresolvedDependency>,
    /// Installed projects that a new version declares incompatible.
    pub conflicts: Vec<ModrinthDependencyConflict>,
    /// Updates left out ([`AddonInstallOptions::hold_breaking`]).
    pub held: Vec<AddonHeld>,
}

struct Planned {
    kind: ImportKind,
    version: ModrinthVersion,
    title: Option<String>,
    icon_url: Option<String>,
    dependency: bool,
}

impl Planned {
    fn report(&self, file_name: &str) -> AddonInstalled {
        AddonInstalled {
            kind: self.kind,
            project_id: self.version.project_id.clone(),
            version_id: self.version.id.clone(),
            version_number: self.version.version_number.clone(),
            title: self.title.clone(),
            file_name: file_name.to_owned(),
            dependency: self.dependency,
        }
    }
}

fn checksum_of(file: &crate::modrinth::ModrinthFile) -> Option<Checksum> {
    match (&file.hashes.sha512, &file.hashes.sha1) {
        (Some(sha512), _) if !sha512.trim().is_empty() => {
            Some(Checksum::new(HashAlgo::Sha512, sha512))
        }
        (_, Some(sha1)) if !sha1.trim().is_empty() => Some(Checksum::new(HashAlgo::Sha1, sha1)),
        _ => None,
    }
}

/// Moves a file into its place, over an older one of the same name.
async fn move_into_place(from: &Path, to: &Path) -> Result<()> {
    if let Some(folder) = to.parent() {
        tokio::fs::create_dir_all(folder)
            .await
            .map_err(|e| Error::io(folder, e))?;
    }
    tokio::fs::rename(from, to)
        .await
        .map_err(|e| Error::io(to, e))
}

impl Addons {
    /// Which of the downloaded jars in `waiting` would stop a mod that works now, by their place
    /// in `todo`, in ascending order.
    async fn held_updates(
        &self,
        env: &CheckEnvironment,
        waiting: &Path,
        files: &[SeenFile],
        todo: &[(Planned, String, Option<String>)],
        owner: impl Fn(&SeenFile) -> Option<String>,
    ) -> Result<Vec<(usize, Held)>> {
        let coming: Vec<(String, Vec<String>, bool)> = todo
            .iter()
            .map(|(planned, file_name, _)| {
                let key = index_key(planned.kind.folder(), file_name);
                let old: Vec<&SeenFile> = files
                    .iter()
                    .filter(|f| f.kind == planned.kind)
                    .filter(|f| {
                        f.key == key || owner(f).is_some_and(|id| id == planned.version.project_id)
                    })
                    .collect();
                let enabled = old.iter().all(|f| f.enabled);
                let replaces = old.iter().map(|f| f.file_name.clone()).collect();
                (file_name.clone(), replaces, enabled)
            })
            .collect();
        let mods = self.game_dir().join(ImportKind::Mod.folder());
        let (env, waiting) = (env.clone(), waiting.to_path_buf());
        let mut held = blocking(move || {
            let before = ModScanner::shared().scan_dir(&mods);
            let incoming: Vec<IncomingJar> = coming
                .into_iter()
                .map(|(file_name, replaces, enabled)| {
                    let path = waiting.join(&file_name);
                    let jar = ScannedJar {
                        contents: Arc::new(scan_jar_file(&path)),
                        size: 0,
                        modified_ms: None,
                        enabled,
                        path,
                        file_name,
                    };
                    IncomingJar { jar, replaces }
                })
                .collect();
            Ok(updates_to_hold(&before, &incoming, &env))
        })
        .await?;
        held.sort_by_key(|held| held.index);
        Ok(held.into_iter().map(|held| (held.index, held)).collect())
    }

    /// Install `roots` (Modrinth versions of projects of `kind`) and, for mods, their required
    /// dependencies compatible with `target`. Files are verified against Modrinth's hashes.
    /// Older files of the same projects are removed afterwards; a project the player had
    /// disabled stays disabled.
    pub async fn install(
        &self,
        client: &ModrinthClient,
        downloader: &Downloader,
        kind: ImportKind,
        roots: Vec<ModrinthVersion>,
        target: &ModrinthResolveTarget,
        options: AddonInstallOptions,
    ) -> Result<AddonInstallReport> {
        self.install_noted(
            client,
            downloader,
            kind,
            roots,
            target,
            options,
            &Mutex::default(),
        )
        .await
    }

    /// [`install`](Self::install), with the names of the new files in `placed` before the first of
    /// them is written: an install that fails half way has no report, and whoever takes back what
    /// came knows it from what the player put there meanwhile.
    #[allow(clippy::too_many_arguments)]
    pub(crate) async fn install_noted(
        &self,
        client: &ModrinthClient,
        downloader: &Downloader,
        kind: ImportKind,
        roots: Vec<ModrinthVersion>,
        target: &ModrinthResolveTarget,
        options: AddonInstallOptions,
        placed: &Mutex<Vec<String>>,
    ) -> Result<AddonInstallReport> {
        let progress = |p: AddonProgress| {
            if let Some(report) = &options.progress {
                report(p);
            }
        };
        let cancel = &options.cancel;
        progress(AddonProgress::Resolving);

        let mut index = self.load_index().await;
        let files = self.scan_into(&mut index, kind).await?;
        // Best effort: an unknown file only weakens dependency skipping and replacement.
        self.lookup_sources(client, &mut index, kind.folder()).await;
        if cancel.is_cancelled() {
            return Err(Error::Cancelled);
        }
        let sources: HashMap<String, AddonSource> = files
            .iter()
            .filter_map(|f| {
                let source = index.files.get(&f.key)?.source.clone()?;
                Some((f.key.clone(), source))
            })
            .collect();
        let source_of = |f: &SeenFile| sources.get(&f.key);

        let resolution = if options.with_dependencies && kind == ImportKind::Mod {
            let installed = ModrinthInstalled {
                project_ids: files
                    .iter()
                    .filter_map(|f| source_of(f).map(|s| s.project_id.clone()))
                    .collect(),
                hashes: files.iter().map(|f| f.sha1.clone()).collect(),
            };
            tokio::select! {
                _ = cancel.cancelled() => return Err(Error::Cancelled),
                resolved = client.resolve_dependencies(&roots, target, &installed) => resolved?,
            }
        } else {
            ModrinthDependencyResolution::default()
        };

        // Titles and icons of the requested projects (dependencies already carry theirs).
        let root_ids: Vec<String> = roots.iter().map(|v| v.project_id.clone()).collect();
        let root_info: HashMap<String, (String, Option<String>)> =
            match client.projects(&root_ids).await {
                Ok(projects) => projects
                    .into_iter()
                    .map(|p| (p.id, (p.title, p.icon_url)))
                    .collect(),
                Err(error) => {
                    tracing::debug!(%error, "could not fetch project titles");
                    HashMap::new()
                }
            };
        let mut plan: Vec<Planned> = roots
            .into_iter()
            .map(|version| {
                let (title, icon_url) = root_info
                    .get(&version.project_id)
                    .cloned()
                    .map_or((None, None), |(t, i)| (Some(t), i));
                Planned {
                    kind,
                    version,
                    title,
                    icon_url,
                    dependency: false,
                }
            })
            .collect();
        plan.extend(resolution.to_install.into_iter().map(|dep| Planned {
            kind: ImportKind::Mod,
            version: dep.version,
            title: dep.title,
            icon_url: dep.icon_url,
            dependency: true,
        }));

        let mut report = AddonInstallReport {
            unresolved: resolution.unresolved,
            conflicts: resolution.conflicts,
            ..AddonInstallReport::default()
        };
        // With [`AddonInstallOptions::hold_breaking`] the new jars wait here until they are read.
        let waiting = (options.hold_breaking.is_some() && kind == ImportKind::Mod)
            .then(|| self.game_dir().join(".launcher").join("updates"));
        let mut items = Vec::new();
        let mut todo: Vec<(Planned, String, Option<String>)> = Vec::new();
        for planned in plan {
            let file = planned.version.primary_file().ok_or_else(|| {
                Error::NotFound(format!("files of Modrinth version {}", planned.version.id))
            })?;
            validate_file_name(&file.filename)?;
            let folder = planned.kind.folder();
            let key = index_key(folder, &file.filename);
            let wanted_sha1 = file.hashes.sha1.as_deref().map(str::to_ascii_lowercase);
            // The exact version (or the exact file, enabled or not) is already there.
            let existing = files.iter().find(|f| {
                f.kind == planned.kind
                    && (source_of(f).is_some_and(|s| s.version_id == planned.version.id)
                        || (f.key == key && wanted_sha1.as_deref() == Some(f.sha1.as_str())))
            });
            if let Some(existing) = existing {
                if !planned.dependency {
                    report
                        .already_installed
                        .push(planned.report(&existing.file_name));
                }
                continue;
            }
            let dest = match &waiting {
                Some(waiting) => waiting.join(&file.filename),
                None => self.game_dir().join(folder).join(&file.filename),
            };
            if waiting.is_none() && tokio::fs::symlink_metadata(&dest).await.is_err() {
                placed.lock().push(file.filename.clone());
            }
            items.push(
                DownloadItem::new(file.url.clone(), dest)
                    .checksum(checksum_of(file))
                    .size(Some(file.size)),
            );
            let name = file.filename.clone();
            todo.push((planned, name, wanted_sha1));
        }

        if !items.is_empty() {
            // Nothing starts that cannot fit on the disk (the launch's margin; "Yer aç").
            crate::install::space::ensure_room(
                self.game_dir(),
                crate::install::space::download_bytes(&items),
            )?;
            let download_progress: Option<ProgressFn> = options.progress.clone().map(|report| {
                Arc::new(move |p: DownloadProgress| {
                    report(AddonProgress::Downloading {
                        done_files: p.done_files as u64,
                        total_files: p.total_files as u64,
                        done_bytes: p.done_bytes,
                        total_bytes: p.total_bytes,
                        bytes_per_sec: p.bytes_per_sec,
                    })
                }) as ProgressFn
            });
            downloader
                .download_all(
                    items,
                    &DownloadOptions {
                        concurrency: options.concurrency.max(1),
                        verify: VerifyMode::Full,
                        cancel: cancel.clone(),
                        progress: download_progress,
                        progress_interval: Duration::from_millis(150),
                    },
                )
                .await?;
        }
        progress(AddonProgress::Finishing);

        if let (Some(env), Some(waiting)) = (&options.hold_breaking, &waiting)
            && !todo.is_empty()
        {
            let owner = |f: &SeenFile| source_of(f).map(|s| s.project_id.clone());
            let held = self
                .held_updates(env, waiting, &files, &todo, owner)
                .await?;
            for (place, held) in held.into_iter().rev() {
                let (planned, file_name, _) = todo.remove(place);
                tracing::info!(
                    file = file_name,
                    with = held.with,
                    "the update does not work with another mod and stays out"
                );
                let _ = tokio::fs::remove_file(waiting.join(&file_name)).await;
                // The other side: a mod that was here, or another update of this run.
                let with_sha1 = todo
                    .iter()
                    .find(|(_, name, _)| *name == held.with)
                    .and_then(|(_, _, sha1)| sha1.clone())
                    .or_else(|| {
                        let file = files.iter().find(|f| f.file_name == held.with)?;
                        Some(file.sha1.clone())
                    });
                if let Some(with_sha1) = with_sha1 {
                    index.held.insert(
                        planned.version.project_id.clone(),
                        HeldUpdate {
                            version_id: planned.version.id.clone(),
                            with_sha1,
                        },
                    );
                }
                report.held.insert(
                    0,
                    AddonHeld {
                        project_id: planned.version.project_id.clone(),
                        title: planned.title.clone(),
                        version_number: planned.version.version_number.clone(),
                        because: held.because,
                    },
                );
            }
            for (planned, file_name, _) in &todo {
                let dest = self.game_dir().join(planned.kind.folder()).join(file_name);
                move_into_place(&waiting.join(file_name), &dest).await?;
            }
            let _ = tokio::fs::remove_dir(waiting).await;
        }

        for (planned, file_name, sha1) in todo {
            let folder = planned.kind.folder();
            let dest = self.game_dir().join(folder).join(&file_name);
            let key = index_key(folder, &file_name);
            // Older files of the project, and a disabled twin of the new file name.
            let old: Vec<&SeenFile> = files
                .iter()
                .filter(|f| f.kind == planned.kind && f.path != dest)
                .filter(|f| {
                    f.key == key
                        || source_of(f).is_some_and(|s| s.project_id == planned.version.project_id)
                })
                .collect();
            let was_disabled = old.iter().any(|f| !f.enabled);
            for file in old {
                match self.delete_file(&file.path).await {
                    Ok(_) => {
                        report.replaced.push(file.file_name.clone());
                        if file.key != key {
                            index.files.remove(&file.key);
                        }
                    }
                    Err(error) => {
                        tracing::warn!(path = %file.path.display(), %error, "could not remove the old file");
                    }
                }
            }
            let mut final_name = file_name.clone();
            if was_disabled {
                let disabled_name = format!("{file_name}{DISABLED_SUFFIX}");
                let disabled = dest.with_file_name(&disabled_name);
                if tokio::fs::symlink_metadata(&disabled).await.is_err()
                    && tokio::fs::rename(&dest, &disabled).await.is_ok()
                {
                    final_name = disabled_name;
                }
            }
            let path = dest.with_file_name(&final_name);
            let meta = tokio::fs::metadata(&path)
                .await
                .map_err(|e| Error::io(&path, e))?;
            let sha1 = match sha1 {
                Some(sha1) if sha1.len() == 40 => sha1,
                _ => pl_net::hash_file(&path, HashAlgo::Sha1).await?,
            };
            index.held.remove(&planned.version.project_id);
            index.files.insert(
                key,
                AddonRecord {
                    size: meta.len(),
                    modified_ms: modified_ms(&meta),
                    sha1,
                    source: Some(AddonSource {
                        project_id: planned.version.project_id.clone(),
                        version_id: planned.version.id.clone(),
                        version_number: Some(planned.version.version_number.clone()),
                        title: planned.title.clone(),
                        icon_url: planned.icon_url.clone(),
                    }),
                    looked_up_ms: Some(now_ms()),
                },
            );
            report.installed.push(planned.report(&final_name));
        }
        self.save_index(&index).await?;

        let fresh: Vec<AddonEntry> = report
            .installed
            .iter()
            .filter_map(|installed| {
                let key = index_key(installed.kind.folder(), &installed.file_name);
                let record = index.files.get(&key)?;
                Some(AddonEntry {
                    kind: installed.kind,
                    file_name: installed.file_name.clone(),
                    enabled: !installed.file_name.ends_with(DISABLED_SUFFIX),
                    size: record.size,
                    sha1: record.sha1.clone(),
                    source: record.source.clone(),
                    update: None,
                })
            })
            .collect();
        self.cache_icons(client.http(), &fresh).await;
        Ok(report)
    }
}
