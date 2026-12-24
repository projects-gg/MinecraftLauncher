//! Whether a batch of files is in place, told from the folders' own listings (LAUNCH-2220).
//!
//! Every launch checks thousands of asset files by their size. Asking for each file's metadata opens
//! every one of them; a folder's listing carries the names and sizes already, so 256 listings answer
//! for all of them.
//!
//! A listing never says that a file is damaged or missing on its own: a file it does not show with
//! the expected size is asked for by itself, and a batch that is not whole goes to the downloader,
//! which checks every file its own way.

use std::collections::HashMap;
use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

use pl_net::{DownloadItem, VerifyMode};

/// A folder with this many wanted files is listed; for fewer, each file is asked for.
const LIST_FROM: usize = 4;
/// Folders looked at side by side.
const THREADS: usize = 4;

/// The files wanted in one folder, with the size each should have (when known).
type Folder = (PathBuf, Vec<(OsString, Option<u64>)>);

/// True when every file of `items` is there with its size. A check by hash is never answered here,
/// and `false` only means "not all of them, as far as this can tell".
pub(super) async fn all_present(items: &[DownloadItem], verify: VerifyMode) -> bool {
    // An executable file's permission is the downloader's to set.
    if verify == VerifyMode::Full || items.iter().any(|item| item.executable) {
        return false;
    }
    let Some(folders) = by_folder(items, verify) else {
        return false;
    };
    tokio::task::spawn_blocking(move || folders_whole(&folders))
        .await
        .unwrap_or(false)
}

fn by_folder(items: &[DownloadItem], verify: VerifyMode) -> Option<Vec<Folder>> {
    let mut folders: HashMap<&Path, Vec<(OsString, Option<u64>)>> = HashMap::new();
    for item in items {
        let size = item.size.filter(|_| verify != VerifyMode::Exists);
        folders
            .entry(item.dest.parent()?)
            .or_default()
            .push((item.dest.file_name()?.to_owned(), size));
    }
    Some(
        folders
            .into_iter()
            .map(|(dir, files)| (dir.to_path_buf(), files))
            .collect(),
    )
}

fn folders_whole(folders: &[Folder]) -> bool {
    let threads = THREADS.min(folders.len().div_ceil(16));
    if threads <= 1 {
        return folders.iter().all(folder_whole);
    }
    let next = AtomicUsize::new(0);
    let whole = AtomicBool::new(true);
    std::thread::scope(|scope| {
        for _ in 0..threads {
            scope.spawn(|| {
                while whole.load(Ordering::Relaxed)
                    && let Some(folder) = folders.get(next.fetch_add(1, Ordering::Relaxed))
                {
                    if !folder_whole(folder) {
                        whole.store(false, Ordering::Relaxed);
                    }
                }
            });
        }
    });
    whole.into_inner()
}

fn folder_whole((dir, wanted): &Folder) -> bool {
    let listed = if wanted.len() >= LIST_FROM {
        listing(dir)
    } else {
        HashMap::new()
    };
    wanted.iter().all(|(name, size)| {
        listed
            .get(name)
            .is_some_and(|len| size.is_none_or(|size| size == *len))
            || file_there(&dir.join(name), *size)
    })
}

/// The plain files of `dir` with their sizes; nothing when it cannot be listed.
fn listing(dir: &Path) -> HashMap<OsString, u64> {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return HashMap::new();
    };
    entries
        .flatten()
        .filter_map(|entry| {
            let meta = entry.metadata().ok()?;
            meta.is_file().then(|| (entry.file_name(), meta.len()))
        })
        .collect()
}

fn file_there(path: &Path, size: Option<u64>) -> bool {
    std::fs::metadata(path)
        .is_ok_and(|meta| meta.is_file() && size.is_none_or(|size| size == meta.len()))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `count` files of three bytes spread over `dirs` folders, as asset objects are.
    fn batch(root: &Path, dirs: usize, count: usize) -> Vec<DownloadItem> {
        (0..count)
            .map(|i| {
                let dest = root.join(format!("{:02x}", i % dirs)).join(format!("f{i}"));
                std::fs::create_dir_all(dest.parent().unwrap()).unwrap();
                std::fs::write(&dest, b"abc").unwrap();
                DownloadItem::new("https://example.invalid/x", dest).size(Some(3))
            })
            .collect()
    }

    #[tokio::test]
    async fn a_whole_batch_needs_no_downloader() {
        let tmp = tempfile::tempdir().unwrap();
        // Many files per folder (listed) and few (asked for one by one).
        for (dirs, count) in [(40, 400), (5, 7)] {
            let root = tmp.path().join(format!("{dirs}"));
            let items = batch(&root, dirs, count);
            assert!(all_present(&items, VerifyMode::Size).await);
            assert!(all_present(&items, VerifyMode::Exists).await);
            // A hash is never answered from a listing.
            assert!(!all_present(&items, VerifyMode::Full).await);
        }
        assert!(all_present(&[], VerifyMode::Size).await);
    }

    #[tokio::test]
    async fn one_missing_or_cut_file_is_seen() {
        let tmp = tempfile::tempdir().unwrap();
        for (dirs, count) in [(40, 400), (5, 7)] {
            let root = tmp.path().join(format!("{dirs}"));
            let items = batch(&root, dirs, count);
            let last = &items[count - 1].dest;

            std::fs::write(last, b"ab").unwrap();
            assert!(!all_present(&items, VerifyMode::Size).await);
            // Offline only asks whether the files are there.
            assert!(all_present(&items, VerifyMode::Exists).await);

            std::fs::remove_file(last).unwrap();
            assert!(!all_present(&items, VerifyMode::Size).await);
            assert!(!all_present(&items, VerifyMode::Exists).await);

            // A folder in the file's place is no file.
            std::fs::create_dir(last).unwrap();
            assert!(!all_present(&items, VerifyMode::Exists).await);
        }
    }

    #[tokio::test]
    async fn a_file_without_a_known_size_only_has_to_be_there() {
        let tmp = tempfile::tempdir().unwrap();
        let mut items = batch(tmp.path(), 1, 8);
        items[0].size = None;
        std::fs::write(&items[0].dest, b"longer than before").unwrap();
        assert!(all_present(&items, VerifyMode::Size).await);
        items[1].executable = true;
        assert!(!all_present(&items, VerifyMode::Size).await);
    }
}
