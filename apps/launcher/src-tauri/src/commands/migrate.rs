//! Import from the v1 launcher (`%APPDATA%\.projects`, Windows only): premium session, offline
//! nickname, AFK accounts + client, and game data into the Projects instance. The game settings
//! and the server list follow the other launchers' rules (IMPORT-SET, `pl_import`): the player's
//! settings win and "Geri al" puts back what was there; the server list is merged. The legacy
//! folder is only read, never modified, so the old launcher keeps working during the transition.
//! Debug builds look under `PROJECTS_IMPORT_HOME` as the other launchers' import does
//! (`commands::import::locations`), so an end-to-end run never reads the real player's v1 data.

use std::path::{Path, PathBuf};

use pl_import::{OfficialTarget, SettingsChange};
use pl_mc::instance::{Instance, InstanceIcon, InstanceLoader, NewInstance};
use pl_mc::loaders::LoaderKind;
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, State};

use crate::commands::import::{RUNNING, already_running, locations};
use crate::commands::modrinth::instance_lock;
use crate::error::{CmdError, CmdResult};
use crate::state::AppState;
use pl_lang::pick;

/// The v1 launcher's folder, when it is there.
fn legacy_root() -> Option<PathBuf> {
    locations().projects_v1().filter(|root| root.is_dir())
}

/// The v1 launcher's premium session file (it may be missing), where the scan looks for it.
#[cfg_attr(not(windows), allow(dead_code))]
pub(crate) fn legacy_premium_file() -> Option<PathBuf> {
    locations()
        .projects_v1()
        .map(|root| root.join("premium.dat"))
}

fn dir_stats(dir: &Path) -> (u32, u64) {
    let mut count = 0u32;
    let mut bytes = 0u64;
    if let Ok(entries) = std::fs::read_dir(dir) {
        for entry in entries.flatten() {
            count += 1;
            bytes += tree_size(&entry.path());
        }
    }
    (count, bytes)
}

fn tree_size(path: &Path) -> u64 {
    match std::fs::metadata(path) {
        Ok(meta) if meta.is_file() => meta.len(),
        Ok(meta) if meta.is_dir() => std::fs::read_dir(path)
            .map(|entries| entries.flatten().map(|e| tree_size(&e.path())).sum())
            .unwrap_or(0),
        _ => 0,
    }
}

/// The v1 launcher kept the nickname in a .NET `user.config` under LocalAppData.
fn legacy_nickname() -> Option<String> {
    pl_import::projects_v1_nickname(&locations(), |name| {
        pl_auth::validate_offline_name(name).is_ok()
    })
}

#[derive(Debug, Clone, Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct LegacyScan {
    pub found: bool,
    pub has_premium: bool,
    pub nickname: Option<String>,
    pub afk_accounts: u32,
    pub has_afk_client: bool,
    pub worlds: u32,
    pub worlds_bytes: u64,
    pub screenshots: u32,
    pub resource_packs: u32,
    pub shader_packs: u32,
    pub free_bytes: Option<u64>,
}

#[tauri::command]
#[specta::specta]
pub async fn legacy_scan(state: State<'_, AppState>) -> CmdResult<LegacyScan> {
    let root_for_space = state.root.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let Some(root) = legacy_root() else {
            return LegacyScan {
                found: false,
                has_premium: false,
                nickname: None,
                afk_accounts: 0,
                has_afk_client: false,
                worlds: 0,
                worlds_bytes: 0,
                screenshots: 0,
                resource_packs: 0,
                shader_packs: 0,
                free_bytes: None,
            };
        };
        let afk_accounts = std::fs::read_to_string(root.join("afk").join("accounts.json"))
            .ok()
            .and_then(|json| pl_afk::legacy::parse_accounts(&json).ok())
            .map(|list| list.len() as u32)
            .unwrap_or(0);
        let (worlds, worlds_bytes) = dir_stats(&root.join("saves"));
        LegacyScan {
            found: true,
            has_premium: root.join("premium.dat").is_file(),
            nickname: legacy_nickname(),
            afk_accounts,
            has_afk_client: root
                .join("afk")
                .join("bin")
                .join(pl_afk::CLIENT_EXE_NAME)
                .is_file(),
            worlds,
            worlds_bytes,
            screenshots: dir_stats(&root.join("screenshots")).0,
            resource_packs: dir_stats(&root.join("resourcepacks")).0,
            shader_packs: dir_stats(&root.join("shaderpacks")).0,
            free_bytes: fs4::available_space(&root_for_space).ok(),
        }
    })
    .await
    .map_err(CmdError::internal)
}

#[derive(Debug, Clone, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct LegacyImportRequest {
    // Read on Windows only, where the premium session can be decrypted.
    #[cfg_attr(not(windows), allow(dead_code))]
    pub premium: bool,
    pub nickname: bool,
    pub afk: bool,
    pub game_data: bool,
    pub worlds: bool,
}

#[derive(Debug, Clone, Default, Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct LegacyImportReport {
    pub premium_imported: bool,
    pub nickname: Option<String>,
    pub afk_accounts: u32,
    pub afk_client: bool,
    pub instance_id: Option<String>,
    pub copied_files: u32,
    pub linked_files: u32,
    /// The game settings it brought into the Projects instance, for "Geri al"
    /// (`import_undo_settings`).
    pub settings: Option<SettingsChange>,
    /// Notes for the summary screen in the launcher's language (things skipped and why).
    pub notes: Vec<String>,
}

/// The Projects instance the v1 launcher's game data goes into: the official one (made now when
/// it is not there yet), else, when it cannot be prepared (offline at the first start), one named
/// "Projects" as before.
async fn projects_target(state: &AppState) -> CmdResult<Instance> {
    match crate::commands::official::ensure_official(state, true).await {
        Ok(Some(instance)) => return Ok(instance),
        Ok(None) => {}
        Err(error) => tracing::warn!(?error, "official instance unavailable for the v1 import"),
    }
    if let Some(existing) = state
        .instances
        .list()
        .await
        .unwrap_or_default()
        .into_iter()
        .find(|i| i.name == "Projects")
    {
        return Ok(existing);
    }
    state
        .instances
        .create(NewInstance {
            name: "Projects".to_owned(),
            mc_version: "26.1.2".to_owned(),
            loader: InstanceLoader {
                kind: LoaderKind::Fabric,
                version: None,
            },
            icon: Some(InstanceIcon::Builtin {
                key: "dragon-egg".to_owned(),
            }),
            group: None,
            memory: None,
            managed_pack: None,
        })
        .await
        .map_err(CmdError::from)
}

fn copy_tree(from: &Path, to: &Path, copied: &mut u32) -> std::io::Result<()> {
    if from.is_file() {
        if !to.exists() {
            if let Some(parent) = to.parent() {
                std::fs::create_dir_all(parent)?;
            }
            std::fs::copy(from, to)?;
            *copied += 1;
        }
        return Ok(());
    }
    if !from.is_dir() {
        return Ok(());
    }
    std::fs::create_dir_all(to)?;
    for entry in std::fs::read_dir(from)?.flatten() {
        copy_tree(&entry.path(), &to.join(entry.file_name()), copied)?;
    }
    Ok(())
}

/// Hard-links shared game files (same disk: no extra space, no re-download). Files that cannot be
/// linked are skipped; the installer downloads them when needed.
fn link_tree(from: &Path, to: &Path, linked: &mut u32) {
    for entry in walkdir::WalkDir::new(from).into_iter().flatten() {
        if !entry.file_type().is_file() {
            continue;
        }
        let Ok(rel) = entry.path().strip_prefix(from) else {
            continue;
        };
        let target = to.join(rel);
        if target.exists() {
            continue;
        }
        if let Some(parent) = target.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        if std::fs::hard_link(entry.path(), &target).is_ok() {
            *linked += 1;
        }
    }
}

#[tauri::command]
#[specta::specta]
pub async fn legacy_import(
    app: AppHandle,
    state: State<'_, AppState>,
    request: LegacyImportRequest,
) -> CmdResult<LegacyImportReport> {
    let root = legacy_root().ok_or_else(|| {
        CmdError::new(
            "ESKI-YOK",
            pick(
                "Eski Projects Launcher verisi bulunamadı.",
                "No data from the old Projects Launcher was found.",
            ),
            "no %APPDATA%\\.projects",
        )
    })?;
    // Game data goes into the Projects instance like another launcher's: one import at a time,
    // and never while a game runs (it writes its settings and server list when it closes).
    let _one = if request.game_data {
        let Ok(one) = RUNNING.try_lock() else {
            return Err(already_running());
        };
        if state.games.lock().any() || state.launch_cancel.lock().is_some() {
            return Err(CmdError::new(
                "AKTAR-OYUN",
                pick(
                    "Oyun açıkken aktarılamaz. Oyunu kapatıp tekrar deneyin.",
                    "Close the game first, then try again.",
                ),
                "a game is running or being prepared",
            ));
        }
        Some(one)
    } else {
        None
    };
    let mut report = LegacyImportReport::default();

    // Premium session (DPAPI-encrypted on Windows), from the folder the scan found. Never in an
    // end-to-end test run: it is a real Microsoft account.
    #[cfg(windows)]
    if request.premium && root.join("premium.dat").is_file() {
        match crate::commands::accounts::refuse_microsoft_in_tests() {
            Err(refused) => report.notes.push(refused.message),
            Ok(()) => match state
                .auth
                .import_legacy_premium_from(&root.join("premium.dat"))
                .await
            {
                Ok(pl_auth::LegacyImport::Imported { .. }) => report.premium_imported = true,
                Ok(_) => report.notes.push(
                    pick("Premium oturum okunamadı. Ayarlar > Hesaplar'dan tekrar giriş yapabilirsiniz.", "Couldn't read the premium session. You can sign in again in Settings > Accounts.")
                        .into(),
                ),
                Err(error) => {
                    tracing::warn!(%error, "legacy premium import failed");
                    report.notes.push(
                        pick("Premium oturum aktarılamadı. Microsoft ile yeniden giriş yapın.", "Couldn't bring over the premium session. Sign in with Microsoft again.").into(),
                    );
                }
            },
        }
    }

    // Offline nickname.
    if request.nickname
        && let Some(name) = legacy_nickname()
    {
        let exists = state
            .auth
            .accounts()
            .iter()
            .any(|a| a.username.eq_ignore_ascii_case(&name));
        if !exists && state.auth.add_offline(&name).await.is_ok() {
            report.nickname = Some(name);
        }
    }

    // AFK accounts (login commands move into the OS keychain) and the installed client.
    if request.afk {
        if let Ok(json) = std::fs::read_to_string(root.join("afk").join("accounts.json"))
            && let Ok(list) = pl_afk::legacy::parse_accounts(&json)
        {
            let store = state.afk.store();
            for legacy in list {
                // Whatever does not come over is said in the summary, never dropped silently.
                let nickname = legacy.account.nickname.clone();
                let mut created = match store.add_account(&nickname) {
                    Ok(created) => created,
                    // Imported before, or added by hand: it is there already.
                    Err(pl_afk::AfkError::DuplicateNickname) => continue,
                    Err(error) => {
                        tracing::warn!(%error, "legacy AFK account not imported");
                        report.notes.push(pick(
                            format!("{nickname} AFK hesabı aktarılamadı."),
                            format!("The AFK account {nickname} couldn't be brought over."),
                        ));
                        continue;
                    }
                };
                let id = created.id.clone();
                created = pl_afk::AfkAccount {
                    id: id.clone(),
                    nickname: created.nickname,
                    ..legacy.account
                };
                if let Err(error) = store.update_account(created) {
                    tracing::warn!(%error, "legacy AFK account settings not imported");
                    report.notes.push(pick(
                        format!(
                            "{nickname} AFK hesabının ayarları aktarılamadı. AFK sayfasından kontrol edin."
                        ),
                        format!(
                            "The settings of the AFK account {nickname} couldn't be brought over. Check them on the AFK page."
                        ),
                    ));
                }
                if !legacy.login_commands.is_empty()
                    && let Err(error) = store.set_login_commands(&id, &legacy.login_commands)
                {
                    tracing::warn!(%error, "legacy AFK login commands not imported");
                    report.notes.push(pick(
                        format!(
                            "{nickname} AFK hesabının giriş komutları aktarılamadı. AFK ayarlarından yeniden girin."
                        ),
                        format!(
                            "The login commands of the AFK account {nickname} couldn't be brought over. Enter them again in its AFK settings."
                        ),
                    ));
                }
                report.afk_accounts += 1;
            }
        }
        let bin = root.join("afk").join("bin");
        // A v1 client without a version file gets the label pl-afk's bridge counts as old (no
        // nonce): the same constant, so the two never drift apart (AFK-NONCE).
        let version = std::fs::read_to_string(bin.join("version.txt"))
            .map(|v| v.trim().to_owned())
            .ok()
            .filter(|v| !v.is_empty())
            .unwrap_or_else(|| pl_afk::bridge::LEGACY_CLIENT_VERSION.to_owned());
        let runtime = state.afk.runtime().clone();
        let adopted =
            tauri::async_runtime::spawn_blocking(move || runtime.adopt_folder(&version, &bin))
                .await
                .map_err(CmdError::internal)?;
        report.afk_client = adopted.is_ok();
    }

    // Game data into the Projects instance.
    if request.game_data {
        let instance = projects_target(&state).await?;
        let _guard = instance_lock(&app, &instance.id).lock_owned().await;
        let game_dir = state
            .instances
            .game_dir(&instance.id)
            .map_err(CmdError::from)?;
        let official = OfficialTarget {
            id: instance.id.clone(),
            name: instance.name.clone(),
            minecraft: instance.mc_version.clone(),
            official_pack: instance.managed_pack.is_some(),
        };
        let store = state.instances.clone();
        let data_root = state.root.clone();
        let copy_worlds = request.worlds;
        let (copied, linked, skipped_worlds, settings, servers) =
            tauri::async_runtime::spawn_blocking(move || {
                let mut copied = 0u32;
                let mut linked = 0u32;
                for item in ["resourcepacks", "shaderpacks", "screenshots"] {
                    let _ = copy_tree(&root.join(item), &game_dir.join(item), &mut copied);
                }
                // The game settings after the shader packs: the shader choice needs its pack.
                // OptiFine's own settings (`optionsof.txt`) stay: no instance here runs OptiFine.
                let settings = pl_import::bring_folder_settings(&store, &official, &root);
                let servers = pl_import::merge_folder_servers(&store, &official, &root);
                let saves_bytes = tree_size(&root.join("saves"));
                let free = fs4::available_space(&game_dir).unwrap_or(0);
                let skipped =
                    copy_worlds && saves_bytes > free.saturating_sub(2 * 1024 * 1024 * 1024);
                if copy_worlds && !skipped {
                    let _ = copy_tree(&root.join("saves"), &game_dir.join("saves"), &mut copied);
                }
                // Shared files: link instead of downloading again.
                link_tree(&root.join("assets"), &data_root.join("assets"), &mut linked);
                link_tree(
                    &root.join("libraries"),
                    &data_root.join("libraries"),
                    &mut linked,
                );
                (copied, linked, skipped, settings, servers)
            })
            .await
            .map_err(CmdError::internal)?;
        report.copied_files = copied;
        report.linked_files = linked;
        match settings {
            Ok(change) => report.settings = change,
            Err(error) => {
                tracing::warn!(%error, "v1 game settings not imported");
                report.notes.push(
                    pick(
                        "Oyun ayarlarınız aktarılamadı.",
                        "Couldn't bring over your game settings.",
                    )
                    .into(),
                );
            }
        }
        match servers {
            Ok(_) => {}
            Err(error) => {
                tracing::warn!(%error, "v1 server list not imported");
                report.notes.push(
                    pick(
                        "Sunucu listeniz aktarılamadı.",
                        "Couldn't bring over your server list.",
                    )
                    .into(),
                );
            }
        }
        // The merged list starts with the Projects server; an instance that had none gets it.
        let mut instance = instance;
        crate::commands::instances::seed_default_server_once(&state, &mut instance).await;
        report.instance_id = Some(instance.id);
        if skipped_worlds {
            report.notes.push(
                pick("Dünyalar diskte yeterli yer olmadığı için kopyalanmadı. Eski launcher'daki dünyalarınız yerinde duruyor.", "The worlds weren't copied because the disk is too full. Your worlds are still in the old launcher.").into(),
            );
        }
    }

    Ok(report)
}
