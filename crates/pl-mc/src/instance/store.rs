//! Instances on disk: `instances/<id>/instance.json` plus `instances/<id>/minecraft/` (the game
//! directory). Writes are atomic and flushed to disk; broken entries are skipped when listing.

use std::path::{Path, PathBuf};
use std::time::Duration;

use crate::error::{Error, Result};
use crate::gamefiles::{LauncherTrash, TrashEntry, TrashKind};
use crate::instance::memory::{recommended_memory, system_memory_mb};
use crate::instance::model::{Instance, NewInstance};
use crate::paths::{DataDirs, safe_name, write_durable};

pub const INSTANCE_FILE: &str = "instance.json";
/// Game directory inside an instance folder.
pub const GAME_DIR_NAME: &str = "minecraft";
const MAX_SLUG_LEN: usize = 40;

/// Held while this process writes an instance's file: a read-modify-write ([`InstanceStore::modify`])
/// has no other write of it in between.
static WRITES: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

#[derive(Debug, Clone)]
pub struct InstanceStore {
    root: PathBuf,
    use_trash: bool,
}

impl InstanceStore {
    /// Store at `dirs.instances()`; deleted instances go to the OS trash.
    pub fn new(dirs: &DataDirs) -> Self {
        Self::with_root(dirs.instances())
    }

    pub fn with_root(root: impl Into<PathBuf>) -> Self {
        Self {
            root: root.into(),
            use_trash: true,
        }
    }

    /// Delete permanently instead of moving to the trash (tests, headless systems).
    pub fn without_trash(mut self) -> Self {
        self.use_trash = false;
        self
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    pub fn instance_dir(&self, id: &str) -> Result<PathBuf> {
        Ok(self.root.join(safe_name(id)?))
    }

    /// The game directory (`${game_directory}`).
    pub fn game_dir(&self, id: &str) -> Result<PathBuf> {
        Ok(self.instance_dir(id)?.join(GAME_DIR_NAME))
    }

    fn file(&self, id: &str) -> Result<PathBuf> {
        Ok(self.instance_dir(id)?.join(INSTANCE_FILE))
    }

    /// Every readable instance, sorted by name. Broken folders are skipped with a warning.
    pub async fn list(&self) -> Result<Vec<Instance>> {
        let mut entries = match tokio::fs::read_dir(&self.root).await {
            Ok(entries) => entries,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
            Err(e) => return Err(Error::io(&self.root, e)),
        };
        let mut out = Vec::new();
        while let Some(entry) = entries
            .next_entry()
            .await
            .map_err(|e| Error::io(&self.root, e))?
        {
            let Ok(kind) = entry.file_type().await else {
                continue;
            };
            if !kind.is_dir() {
                continue;
            }
            let id = entry.file_name().to_string_lossy().into_owned();
            match self.get(&id).await {
                Ok(instance) => out.push(instance),
                Err(error) => {
                    tracing::warn!(%id, %error, "skipping unreadable instance");
                }
            }
        }
        out.sort_by(|a, b| {
            a.name
                .to_lowercase()
                .cmp(&b.name.to_lowercase())
                .then_with(|| a.id.cmp(&b.id))
        });
        Ok(out)
    }

    pub async fn get(&self, id: &str) -> Result<Instance> {
        let path = self.file(id)?;
        let bytes = match tokio::fs::read(&path).await {
            Ok(bytes) => bytes,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                return Err(Error::NotFound(format!("instance {id}")));
            }
            Err(e) => return Err(Error::io(&path, e)),
        };
        let mut instance: Instance = serde_json::from_slice(&bytes)
            .map_err(|e| Error::json(path.display().to_string(), e))?;
        // The folder name is authoritative (folders may have been renamed or copied by hand).
        if instance.id != id {
            instance.id = id.to_owned();
        }
        Ok(instance)
    }

    /// Create an instance with a unique slug id derived from its name.
    pub async fn create(&self, new: NewInstance) -> Result<Instance> {
        let name = new.name.trim().to_owned();
        if name.is_empty() {
            return Err(Error::Invalid("instance name is empty".into()));
        }
        if new.mc_version.trim().is_empty() {
            return Err(Error::Invalid("instance version is empty".into()));
        }
        let id = self.claim_id(&slugify(&name)).await?;
        let mut instance = Instance::new(&id, name, new.mc_version.trim());
        instance.loader = new.loader;
        if let Some(icon) = new.icon {
            instance.icon = icon;
        }
        instance.group = new.group.filter(|g| !g.trim().is_empty());
        // Without explicit values the instance is "Otomatik"; the recommendation is kept as the
        // starting point for manual values.
        instance.memory_auto = new.memory.is_none();
        instance.memory = new
            .memory
            .unwrap_or_else(|| recommended_memory(system_memory_mb(), instance.is_modded()));
        instance.managed_pack = new.managed_pack;
        let game_dir = self.game_dir(&id)?;
        if let Err(error) = async {
            tokio::fs::create_dir_all(&game_dir)
                .await
                .map_err(|e| Error::io(&game_dir, e))?;
            self.write(&instance).await
        }
        .await
        {
            let _ = tokio::fs::remove_dir_all(self.instance_dir(&id)?).await;
            return Err(error);
        }
        Ok(instance)
    }

    /// Save changes to an existing instance (atomic). The whole of `instance` is written: a caller
    /// that read it a while ago (a launch, its downloads done) changes its own fields with
    /// [`Self::modify`] instead, so what the player changed meanwhile stays.
    pub async fn update(&self, instance: &Instance) -> Result<()> {
        let _writing = WRITES.lock().await;
        if !self.file(&instance.id)?.is_file() {
            return Err(Error::NotFound(format!("instance {}", instance.id)));
        }
        self.write(instance).await
    }

    /// Changes one saved instance as it is on disk now: reads it, lets `change` edit it and writes it
    /// back, with no other write of this process in between (VER-MISS: a launch's repaired version
    /// names no longer carried its older copy over a rename or a memory change made meanwhile).
    /// Returns the instance as saved.
    pub async fn modify(&self, id: &str, change: impl FnOnce(&mut Instance)) -> Result<Instance> {
        let _writing = WRITES.lock().await;
        let mut instance = self.get(id).await?;
        change(&mut instance);
        self.write(&instance).await?;
        Ok(instance)
    }

    async fn write(&self, instance: &Instance) -> Result<()> {
        let bytes = serde_json::to_vec_pretty(instance)
            .map_err(|e| Error::json(format!("instance {}", instance.id), e))?;
        write_durable(&self.file(&instance.id)?, &bytes).await
    }

    /// Remove an instance: into the OS trash when possible, deleted otherwise.
    pub async fn delete(&self, id: &str) -> Result<()> {
        let dir = self.instance_dir(id)?;
        if !dir.is_dir() {
            return Err(Error::NotFound(format!("instance {id}")));
        }
        let use_trash = self.use_trash;
        let dir_for_error = dir.clone();
        tokio::task::spawn_blocking(move || -> Result<()> {
            if use_trash {
                match trash::delete(&dir) {
                    Ok(()) => return Ok(()),
                    Err(error) => {
                        tracing::warn!(%error, path = %dir.display(), "moving to trash failed, deleting");
                    }
                }
            }
            std::fs::remove_dir_all(&dir).map_err(|e| Error::io(&dir, e))
        })
        .await
        .map_err(|e| Error::io(dir_for_error, std::io::Error::other(e.to_string())))?
    }

    /// Copy an instance (settings and game directory) under a new name. What a pack sync that broke
    /// off left waiting (`minecraft/.projects/incoming`, pl-content `apply_sync`) stays behind: the
    /// copy's own sync fetches what it needs.
    pub async fn duplicate(&self, id: &str, new_name: &str) -> Result<Instance> {
        let source = self.get(id).await?;
        let name = match new_name.trim() {
            "" => format!("{} (kopya)", source.name),
            name => name.to_owned(),
        };
        let new_id = self.claim_id(&slugify(&name)).await?;
        let from = self.instance_dir(id)?;
        let to = self.instance_dir(&new_id)?;
        let copy_to = to.clone();
        let copied = tokio::task::spawn_blocking(move || copy_tree(&from, &copy_to))
            .await
            .map_err(|e| Error::io(&to, std::io::Error::other(e.to_string())))
            .and_then(|r| r);
        let result = match copied {
            Ok(()) => {
                let mut copy = source;
                copy.id = new_id.clone();
                copy.name = name;
                copy.created_at = jiff::Timestamp::now();
                copy.last_played_at = None;
                copy.play_time_secs = 0;
                self.write(&copy).await.map(|()| copy)
            }
            Err(error) => Err(error),
        };
        if result.is_err() {
            let _ = tokio::fs::remove_dir_all(&to).await;
        }
        result
    }

    /// Move an instance into the launcher trash (kept like other deleted items, so it can be put
    /// back). The entry carries the instance's id and display name.
    pub async fn move_to_trash(&self, id: &str, trash: &LauncherTrash) -> Result<TrashEntry> {
        let instance = self.get(id).await?;
        let dir = self.instance_dir(id)?;
        trash
            .put(&dir, TrashKind::Instance, id, &instance.name)
            .await
    }

    /// Put a deleted instance back from the launcher trash. It keeps its old id when that is
    /// still free (a newer instance may have taken it: then it gets the next free one, `id-2`), and
    /// a name another instance has meanwhile gets a number (`Adrenaline (2)`).
    pub async fn restore_from_trash(
        &self,
        trash: &LauncherTrash,
        entry_id: &str,
    ) -> Result<Instance> {
        let entry = trash.get(entry_id).await?;
        if entry.kind != TrashKind::Instance {
            return Err(Error::Invalid(format!(
                "trash item {entry_id} is not an instance"
            )));
        }
        let base = safe_name(&entry.instance_id)
            .map(str::to_owned)
            .unwrap_or_else(|_| slugify(&entry.name));
        let id = self.claim_id(&base).await?;
        let dir = self.instance_dir(&id)?;
        if let Err(error) = trash.restore_to(entry_id, &dir).await {
            let _ = tokio::fs::remove_dir(&dir).await;
            return Err(error);
        }
        // The folder name is the id (`get` follows it); the name must not repeat another's.
        let mut instance = self.get(&id).await?;
        let taken: Vec<String> = self
            .list()
            .await?
            .into_iter()
            .filter(|other| other.id != id)
            .map(|other| other.name)
            .collect();
        instance.name = free_name(&instance.name, &taken);
        self.write(&instance).await?;
        Ok(instance)
    }

    /// Add a finished session to the play time and set "last played".
    pub async fn record_session(&self, id: &str, played: Duration) -> Result<Instance> {
        self.record_session_ended(id, played, jiff::Timestamp::now())
            .await
    }

    /// [`Self::record_session`] for a session that ended at `ended` (a game that ended while no
    /// launcher followed it, `launch::detached`). "Last played" never goes back in time.
    pub async fn record_session_ended(
        &self,
        id: &str,
        played: Duration,
        ended: jiff::Timestamp,
    ) -> Result<Instance> {
        self.modify(id, |instance| {
            instance.play_time_secs = instance.play_time_secs.saturating_add(played.as_secs());
            instance.last_played_at = Some(match instance.last_played_at {
                Some(last) if last > ended => last,
                _ => ended,
            });
        })
        .await
    }

    /// Reserve a free folder for `base` (`base`, `base-2`, `base-3`...). Creating the folder is
    /// the reservation, so concurrent creates never collide.
    async fn claim_id(&self, base: &str) -> Result<String> {
        tokio::fs::create_dir_all(&self.root)
            .await
            .map_err(|e| Error::io(&self.root, e))?;
        for n in 1..10_000u32 {
            let candidate = if n == 1 {
                base.to_owned()
            } else {
                format!("{base}-{n}")
            };
            let dir = self.root.join(&candidate);
            match tokio::fs::create_dir(&dir).await {
                Ok(()) => return Ok(candidate),
                Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
                Err(e) => return Err(Error::io(&dir, e)),
            }
        }
        Err(Error::Invalid(format!("no free instance id for {base}")))
    }
}

/// `name` when no other instance has it (any case), else the first free `name (2)`, `name (3)`…
pub fn free_name(name: &str, taken: &[String]) -> String {
    let free = |candidate: &str| {
        !taken
            .iter()
            .any(|other| other.trim().to_lowercase() == candidate.trim().to_lowercase())
    };
    if free(name) {
        return name.to_owned();
    }
    (2..10_000u32)
        .map(|n| format!("{name} ({n})"))
        .find(|candidate| free(candidate))
        .unwrap_or_else(|| name.to_owned())
}

/// Folder-safe id from a display name (Turkish letters transliterated): `"Çılgın Köy"` →
/// `cilgin-koy`.
pub fn slugify(name: &str) -> String {
    let mut slug = String::with_capacity(name.len());
    let mut pending_dash = false;
    for c in name.chars() {
        let mapped = match c {
            'ç' | 'Ç' => Some('c'),
            'ğ' | 'Ğ' => Some('g'),
            'ı' | 'İ' => Some('i'),
            'ö' | 'Ö' => Some('o'),
            'ş' | 'Ş' => Some('s'),
            'ü' | 'Ü' => Some('u'),
            'â' | 'Â' | 'á' | 'à' | 'ä' => Some('a'),
            'é' | 'è' | 'ê' | 'ë' => Some('e'),
            'î' | 'í' | 'ï' => Some('i'),
            'ô' | 'ó' => Some('o'),
            'û' | 'ú' => Some('u'),
            c if c.is_ascii_alphanumeric() => Some(c.to_ascii_lowercase()),
            _ => None,
        };
        match mapped {
            Some(c) => {
                if pending_dash && !slug.is_empty() {
                    slug.push('-');
                }
                pending_dash = false;
                slug.push(c);
            }
            None => pending_dash = true,
        }
        if slug.len() >= MAX_SLUG_LEN {
            break;
        }
    }
    let slug = slug.trim_matches('-').to_owned();
    if slug.is_empty() {
        return "instance".to_owned();
    }
    const RESERVED: [&str; 4] = ["con", "prn", "aux", "nul"];
    let reserved_device = (slug.starts_with("com") || slug.starts_with("lpt"))
        && slug.len() == 4
        && slug.as_bytes()[3].is_ascii_digit();
    if RESERVED.contains(&slug.as_str()) || reserved_device {
        return format!("{slug}-instance");
    }
    slug
}

/// Whether `path` is the folder where a pack sync's files wait for the rest.
fn is_incoming(path: &Path) -> bool {
    path.ends_with(Path::new(".projects").join("incoming"))
}

/// Recursive copy (directories and regular files; symlinks are skipped, and so are files a pack sync
/// has not put in place yet).
fn copy_tree(from: &Path, to: &Path) -> Result<()> {
    let entries = walkdir::WalkDir::new(from)
        .follow_links(false)
        .into_iter()
        .filter_entry(|entry| !is_incoming(entry.path()));
    for entry in entries {
        let entry = entry.map_err(|e| {
            let path = e
                .path()
                .map(Path::to_path_buf)
                .unwrap_or_else(|| from.to_path_buf());
            Error::io(path, std::io::Error::other(e.to_string()))
        })?;
        let relative = entry.path().strip_prefix(from).unwrap_or(entry.path());
        let target = to.join(relative);
        let kind = entry.file_type();
        if kind.is_dir() {
            std::fs::create_dir_all(&target).map_err(|e| Error::io(&target, e))?;
        } else if kind.is_file() {
            std::fs::copy(entry.path(), &target).map_err(|e| Error::io(&target, e))?;
        } else {
            tracing::debug!(path = %entry.path().display(), "skipping symlink while duplicating");
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::instance::model::{InstanceLoader, MemorySettings};
    use crate::loaders::LoaderKind;

    fn store() -> (tempfile::TempDir, InstanceStore) {
        let tmp = tempfile::tempdir().unwrap();
        let store = InstanceStore::with_root(tmp.path().join("instances")).without_trash();
        (tmp, store)
    }

    fn new(name: &str) -> NewInstance {
        NewInstance {
            name: name.into(),
            mc_version: "1.21.1".into(),
            memory: Some(MemorySettings {
                min_mb: 1024,
                max_mb: 4096,
            }),
            ..NewInstance::default()
        }
    }

    #[test]
    fn slugs() {
        assert_eq!(slugify("Çılgın Köy Şövalyeleri"), "cilgin-koy-sovalyeleri");
        assert_eq!(slugify("  Fabric 1.21.1 !! "), "fabric-1-21-1");
        assert_eq!(slugify("İğne"), "igne");
        assert_eq!(slugify("///"), "instance");
        assert_eq!(slugify("CON"), "con-instance");
        assert_eq!(slugify("com1"), "com1-instance");
        assert_eq!(slugify("community"), "community");
        assert!(slugify(&"a".repeat(100)).len() <= MAX_SLUG_LEN);
    }

    #[tokio::test]
    async fn crud_round_trip() {
        let (_tmp, store) = store();
        assert!(store.list().await.unwrap().is_empty());

        let a = store.create(new("Survival")).await.unwrap();
        assert_eq!(a.id, "survival");
        assert!(store.game_dir("survival").unwrap().is_dir());
        let b = store.create(new("Survival")).await.unwrap();
        assert_eq!(b.id, "survival-2");
        let mut fabric = new("Modlu Dünya");
        fabric.loader = InstanceLoader {
            kind: LoaderKind::Fabric,
            version: Some("0.16.5".into()),
        };
        let c = store.create(fabric).await.unwrap();
        assert_eq!(c.id, "modlu-dunya");

        let ids: Vec<String> = store
            .list()
            .await
            .unwrap()
            .into_iter()
            .map(|i| i.id)
            .collect();
        assert_eq!(ids, ["modlu-dunya", "survival", "survival-2"]);

        let mut changed = store.get("survival").await.unwrap();
        changed.notes = "notlar".into();
        changed.jvm_args = "-XX:+UseZGC".into();
        store.update(&changed).await.unwrap();
        assert_eq!(store.get("survival").await.unwrap().notes, "notlar");

        let played = store
            .record_session("survival", Duration::from_secs(125))
            .await
            .unwrap();
        assert_eq!(played.play_time_secs, 125);
        assert!(played.last_played_at.is_some());
        let played = store
            .record_session("survival", Duration::from_secs(5))
            .await
            .unwrap();
        assert_eq!(played.play_time_secs, 130);
        // A session that ended while no launcher followed it: its time adds up, and "last played"
        // never goes back to an older end.
        let last = played.last_played_at.unwrap();
        let earlier = last - jiff::SignedDuration::from_hours(1);
        let played = store
            .record_session_ended("survival", Duration::from_secs(70), earlier)
            .await
            .unwrap();
        assert_eq!(played.play_time_secs, 200);
        assert_eq!(played.last_played_at, Some(last));
        let later = last + jiff::SignedDuration::from_secs(30);
        let played = store
            .record_session_ended("survival", Duration::from_secs(0), later)
            .await
            .unwrap();
        assert_eq!(played.last_played_at, Some(later));

        store.delete("survival-2").await.unwrap();
        assert!(matches!(
            store.get("survival-2").await,
            Err(Error::NotFound(_))
        ));
        assert!(matches!(
            store.delete("survival-2").await,
            Err(Error::NotFound(_))
        ));
        let mut ghost = changed.clone();
        ghost.id = "ghost".into();
        assert!(matches!(
            store.update(&ghost).await,
            Err(Error::NotFound(_))
        ));
        assert!(store.get("../escape").await.is_err());
        assert!(store.create(new("   ")).await.is_err());
    }

    /// VER-MISS review (P3-10): a launch saves its repaired version from the copy it read before
    /// its downloads; the rename and the memory change the player made meanwhile stay, and changes
    /// made at the same time never lose one another.
    #[tokio::test(flavor = "multi_thread", worker_threads = 4)]
    async fn modify_changes_only_its_own_fields() {
        let (_tmp, store) = store();
        let mut imported = new("Fabric 1.21.4");
        imported.mc_version = "Fabric 1.21.4".into();
        let created = store.create(imported).await.unwrap();
        // The launch's copy, then the player's change while it downloads.
        let launch_copy = created.clone();
        let mut renamed = store.get(&created.id).await.unwrap();
        renamed.name = "Hayatta Kalma".into();
        renamed.memory.max_mb = 6144;
        store.update(&renamed).await.unwrap();

        let saved = store
            .modify(&launch_copy.id, |instance| {
                instance.mc_version = "1.21.4".into();
            })
            .await
            .unwrap();
        let on_disk = store.get(&created.id).await.unwrap();
        for instance in [&saved, &on_disk] {
            assert_eq!(instance.mc_version, "1.21.4");
            assert_eq!(instance.name, "Hayatta Kalma");
            assert_eq!(instance.memory.max_mb, 6144);
        }

        let tasks: Vec<_> = (0..16)
            .map(|_| {
                let store = store.clone();
                let id = created.id.clone();
                tokio::spawn(async move {
                    store
                        .modify(&id, |instance| instance.play_time_secs += 1)
                        .await
                        .unwrap();
                })
            })
            .collect();
        for task in tasks {
            task.await.unwrap();
        }
        assert_eq!(store.get(&created.id).await.unwrap().play_time_secs, 16);
        // A gone instance is not made again.
        assert!(matches!(
            store.modify("gone", |_| {}).await,
            Err(Error::NotFound(_))
        ));
        assert!(!store.root().join("gone").exists());
    }

    #[tokio::test]
    async fn duplicate_copies_game_files() {
        let (_tmp, store) = store();
        let original = store.create(new("Ana")).await.unwrap();
        let game = store.game_dir(&original.id).unwrap();
        std::fs::create_dir_all(game.join("saves/World")).unwrap();
        std::fs::write(game.join("saves/World/level.dat"), b"nbt").unwrap();
        std::fs::write(game.join("options.txt"), b"fov:70").unwrap();
        std::fs::create_dir_all(game.join(".projects/incoming/mods")).unwrap();
        std::fs::write(game.join(".projects/incoming/mods/x.jar"), b"half").unwrap();
        std::fs::write(game.join(".projects/pack-state.json"), b"{}").unwrap();
        store
            .record_session(&original.id, Duration::from_secs(60))
            .await
            .unwrap();

        let copy = store.duplicate(&original.id, "").await.unwrap();
        assert_eq!(copy.id, "ana-kopya");
        assert_eq!(copy.name, "Ana (kopya)");
        assert_eq!(copy.play_time_secs, 0);
        let copied = store.game_dir(&copy.id).unwrap();
        assert_eq!(
            std::fs::read(copied.join("saves/World/level.dat")).unwrap(),
            b"nbt"
        );
        assert_eq!(
            std::fs::read(copied.join("options.txt")).unwrap(),
            b"fov:70"
        );
        assert!(copied.join(".projects/pack-state.json").is_file());
        assert!(!copied.join(".projects/incoming").exists());
        assert_eq!(store.get(&copy.id).await.unwrap().name, "Ana (kopya)");
        assert_eq!(store.get(&original.id).await.unwrap().play_time_secs, 60);
    }

    #[tokio::test]
    async fn broken_entries_are_skipped() {
        let (_tmp, store) = store();
        store.create(new("Good")).await.unwrap();
        let broken = store.root().join("broken");
        std::fs::create_dir_all(&broken).unwrap();
        std::fs::write(broken.join(INSTANCE_FILE), b"{not json").unwrap();
        std::fs::create_dir_all(store.root().join("empty")).unwrap();
        std::fs::write(store.root().join("stray.txt"), b"x").unwrap();
        let all = store.list().await.unwrap();
        assert_eq!(all.len(), 1);
        assert_eq!(all[0].id, "good");

        // A copied folder whose JSON still has the old id is reported under its folder name.
        let moved = store.root().join("moved");
        std::fs::create_dir_all(&moved).unwrap();
        std::fs::copy(
            store.root().join("good").join(INSTANCE_FILE),
            moved.join(INSTANCE_FILE),
        )
        .unwrap();
        assert_eq!(store.get("moved").await.unwrap().id, "moved");
    }

    #[tokio::test]
    async fn deleted_instances_come_back_from_the_trash() {
        let (tmp, store) = store();
        let trash = LauncherTrash::new(tmp.path().join("trash"));
        let first = store.create(new("Adrenaline")).await.unwrap();
        let options = |id: &str| store.game_dir(id).unwrap().join("options.txt");
        std::fs::write(options(&first.id), b"lang:tr_tr").unwrap();

        let entry = store.move_to_trash(&first.id, &trash).await.unwrap();
        assert_eq!(entry.kind, TrashKind::Instance);
        assert_eq!(
            (entry.instance_id.as_str(), entry.name.as_str()),
            ("adrenaline", "Adrenaline")
        );
        assert!(store.list().await.unwrap().is_empty());

        // Back under its old id, with its files; the trash slot is gone.
        let back = store.restore_from_trash(&trash, &entry.id).await.unwrap();
        assert_eq!(
            (back.id.as_str(), back.name.as_str()),
            ("adrenaline", "Adrenaline")
        );
        assert!(options(&back.id).is_file());
        assert!(trash.list(None).await.unwrap().is_empty());

        // Meanwhile a newer instance took the id and the name: a free id, a numbered name.
        let entry = store.move_to_trash(&back.id, &trash).await.unwrap();
        let newer = store.create(new("Adrenaline")).await.unwrap();
        assert_eq!(newer.id, "adrenaline");
        let again = store.restore_from_trash(&trash, &entry.id).await.unwrap();
        assert_eq!(again.id, "adrenaline-2");
        assert_eq!(again.name, "Adrenaline (2)");
        assert_eq!(store.get(&again.id).await.unwrap().name, "Adrenaline (2)");
        assert!(options(&again.id).is_file());
        assert!(!options(&newer.id).is_file());
        assert_eq!(store.list().await.unwrap().len(), 2);

        // Only instances: other trash items are refused.
        let world = tmp.path().join("World");
        std::fs::create_dir_all(&world).unwrap();
        let other = trash
            .put(&world, TrashKind::World, "x", "World")
            .await
            .unwrap();
        assert!(store.restore_from_trash(&trash, &other.id).await.is_err());
    }

    #[test]
    fn free_names() {
        let taken = vec!["Adrenaline".to_owned(), "adrenaline (2)".to_owned()];
        assert_eq!(free_name("Projects", &taken), "Projects");
        assert_eq!(free_name("Adrenaline", &taken), "Adrenaline (3)");
    }
}
