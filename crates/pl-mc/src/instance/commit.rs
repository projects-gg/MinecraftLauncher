//! How much memory Windows can still promise (MEM-COMMIT).
//!
//! Windows backs every page a program asks for with RAM or the page file. With the page file off
//! (a common "gaming" tweak), fixed at a small size, or on a full drive, that limit is reached
//! while RAM still looks free: the JVM asks for more heap in the middle of a game, gets nothing
//! and ends with "insufficient memory". "Otomatik" memory stays under what can be promised.

use super::model::MemorySettings;

/// What a modded game asks for beside its heap: the JVM, its compiled code, native buffers and
/// the graphics driver's share.
const OVERHEAD_MB: u64 = 2048;
/// "Otomatik" never goes below this for that reason: less heap only moves the failure.
const FLOOR_MB: u32 = 3072;
/// Left free on the page file's drive.
#[cfg(any(windows, test))]
const DRIVE_MARGIN_MB: u64 = 1024;

/// How far the page files can still grow, in MB. `files`: the registry's `PagingFiles`
/// (`?:\pagefile.sys`: Windows looks after it; `C:\pagefile.sys 0 0`: the same on that drive;
/// `C:\pagefile.sys 1024 4096`: its smallest and largest size; none: no page file), `size_mb`:
/// their size now, `free_mb`: the free space of a drive (`None`: the system's).
#[cfg(any(windows, test))]
fn growth_mb(
    files: &[String],
    size_mb: u64,
    ram_mb: u64,
    free_mb: impl Fn(Option<char>) -> u64,
) -> u64 {
    let mut largest = 0;
    let mut free = 0;
    for file in files.iter().filter(|file| !file.trim().is_empty()) {
        let mut parts = file.split_whitespace().rev();
        let max: Option<u64> = parts.next().and_then(|word| word.parse().ok());
        let drive = file.trim().chars().next().filter(char::is_ascii_alphabetic);
        let room = free_mb(drive).saturating_sub(DRIVE_MARGIN_MB);
        largest += match max {
            Some(max) if max > 0 => max,
            // Windows' own limit for a page file it looks after.
            _ => (ram_mb * 3).max(4096),
        };
        free += room;
    }
    largest.saturating_sub(size_mb).min(free)
}

/// `memory` lowered so the game fits in the `room_mb` Windows can still promise.
fn fit(memory: MemorySettings, room_mb: u64) -> MemorySettings {
    let spare = u32::try_from(room_mb.saturating_sub(OVERHEAD_MB)).unwrap_or(u32::MAX);
    if spare >= memory.max_mb {
        return memory;
    }
    let max_mb = (spare / 512 * 512).max(FLOOR_MB).min(memory.max_mb);
    MemorySettings {
        min_mb: memory.min_mb.min(max_mb),
        max_mb,
    }
}

/// "Otomatik" memory for a game that starts now: never more than Windows can promise. Other
/// systems promise more than they have, so it stays as it is there.
pub fn fit_to_commit(memory: MemorySettings) -> MemorySettings {
    match room_mb() {
        Some(room) => {
            let fitted = fit(memory, room);
            if fitted != memory {
                tracing::info!(
                    room_mb = room,
                    from_mb = memory.max_mb,
                    to_mb = fitted.max_mb,
                    "automatic memory lowered to what the system can promise"
                );
            }
            fitted
        }
        None => memory,
    }
}

#[cfg(not(windows))]
fn room_mb() -> Option<u64> {
    None
}

#[cfg(windows)]
fn room_mb() -> Option<u64> {
    use windows_sys::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX};

    const MB: u64 = 1024 * 1024;
    let mut status = MEMORYSTATUSEX {
        dwLength: u32::try_from(size_of::<MEMORYSTATUSEX>()).ok()?,
        ..Default::default()
    };
    // SAFETY: `status` is a valid structure of the size it names.
    if unsafe { GlobalMemoryStatusEx(&raw mut status) } == 0 {
        return None;
    }
    let files = paging_files()?;
    let size = status.ullTotalPageFile.saturating_sub(status.ullTotalPhys) / MB;
    let system = std::env::var("SystemDrive").unwrap_or_else(|_| "C:".to_owned());
    let free = |drive: Option<char>| {
        let drive = drive.map_or_else(|| system.clone(), |letter| format!("{letter}:"));
        fs4::available_space(format!("{drive}\\")).map_or(0, |bytes| bytes / MB)
    };
    let growth = growth_mb(&files, size, status.ullTotalPhys / MB, free);
    Some(status.ullAvailPageFile / MB + growth)
}

/// The registry's `PagingFiles`; empty without a page file, `None` when it cannot be read.
#[cfg(windows)]
fn paging_files() -> Option<Vec<String>> {
    use windows_sys::Win32::Foundation::ERROR_SUCCESS;
    use windows_sys::Win32::System::Registry::{
        HKEY_LOCAL_MACHINE, RRF_RT_REG_MULTI_SZ, RegGetValueW,
    };

    let wide = |text: &str| -> Vec<u16> { text.encode_utf16().chain([0]).collect() };
    let key = wide(r"SYSTEM\CurrentControlSet\Control\Session Manager\Memory Management");
    let name = wide("PagingFiles");
    let mut buffer = [0_u16; 1024];
    let mut bytes = u32::try_from(size_of_val(&buffer)).ok()?;
    // SAFETY: the strings end with a zero and `buffer` is as long as `bytes` says.
    let status = unsafe {
        RegGetValueW(
            HKEY_LOCAL_MACHINE,
            key.as_ptr(),
            name.as_ptr(),
            RRF_RT_REG_MULTI_SZ,
            std::ptr::null_mut(),
            buffer.as_mut_ptr().cast(),
            &raw mut bytes,
        )
    };
    if status != ERROR_SUCCESS {
        return None;
    }
    let length = (bytes as usize / 2).min(buffer.len());
    Some(
        String::from_utf16_lossy(&buffer[..length])
            .split('\0')
            .filter(|file| !file.is_empty())
            .map(str::to_owned)
            .collect(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn heap(max_mb: u32) -> MemorySettings {
        MemorySettings {
            min_mb: 1024,
            max_mb,
        }
    }

    fn grows(files: &[&str], size_mb: u64, free_mb: u64) -> u64 {
        let files: Vec<String> = files.iter().map(|&file| file.to_owned()).collect();
        growth_mb(&files, size_mb, 16 * 1024, |_| free_mb)
    }

    #[test]
    fn page_files_grow_as_far_as_their_setting_and_the_drive_allow() {
        // Looked after by Windows: up to three times the RAM, or what the drive has.
        assert_eq!(
            grows(&[r"?:\pagefile.sys"], 4096, 500_000),
            3 * 16 * 1024 - 4096
        );
        assert_eq!(grows(&[r"C:\pagefile.sys 0 0"], 4096, 6000), 6000 - 1024);
        assert_eq!(grows(&[r"?:\pagefile.sys"], 4096, 500), 0);
        // A fixed one, and none.
        assert_eq!(grows(&[r"C:\pagefile.sys 2048 2048"], 2048, 500_000), 0);
        assert_eq!(grows(&[r"D:\pagefile.sys 1024 4096"], 1024, 500_000), 3072);
        assert_eq!(grows(&[], 0, 500_000), 0);
        assert_eq!(grows(&[""], 0, 500_000), 0);
        // The free space asked for is the named drive's.
        let files = [r"D:\pagefile.sys 0 0".to_owned()];
        assert_eq!(
            growth_mb(&files, 0, 8192, |drive| if drive == Some('D') {
                3000
            } else {
                0
            }),
            1976
        );
    }

    #[test]
    fn automatic_memory_stays_under_what_can_be_promised() {
        // 16 GB without a page file, a browser and Discord open: 7 GB left to promise.
        assert_eq!(fit(heap(8192), 7 * 1024).max_mb, 5120);
        // Room enough: as it was.
        assert_eq!(fit(heap(8192), 10 * 1024), heap(8192));
        assert_eq!(fit(heap(8192), 40 * 1024), heap(8192));
        // Never so little that the game cannot run, and never more than asked for.
        assert_eq!(fit(heap(4096), 2000).max_mb, 3072);
        assert_eq!(fit(heap(2048), 1000), heap(2048));
        let fitted = fit(
            MemorySettings {
                min_mb: 4096,
                max_mb: 8192,
            },
            6000,
        );
        assert!(fitted.min_mb <= fitted.max_mb);
    }

    #[cfg(windows)]
    #[test]
    fn this_computer_answers() {
        assert!(paging_files().is_some());
        assert!(room_mb().is_some_and(|room| room > 0));
    }
}
