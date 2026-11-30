//! What helps a disk too full for the game (DISK-ROOM, 30 November 2026). A launch or an install
//! that cannot fit stops with `DISK-DOLU`, and its toast offered only "Yer Aç" (the cleanup),
//! which frees nothing on a fresh install: a new player whose system disk was full never reached
//! the game. Now the toast offers what can help, in this order:
//!
//! 1. the cleanup, when it frees at least what is missing;
//! 2. moving the data folder to another disk of this computer that holds the folder and the
//!    download ([`other_disks`]: fixed, internal, NTFS or ReFS; the place as
//!    [`relocate::suggested_target`] picks it);
//! 3. else how much has to be freed outside the launcher (the cleanup when it still frees a fair
//!    part of it).
//!
//! [`advise`] is the decision and reads nothing but the target folders' state; the launcher
//! gathers the free space, the cleanup's estimate and the disks.
//!
//! [`relocate::suggested_target`]: crate::relocate::suggested_target

use std::path::{Component, Path, PathBuf, Prefix};

use crate::relocate::{SPACE_MARGIN, suggested_target};

const MB: u64 = 1024 * 1024;
const GB: u64 = 1024 * MB;

/// The room a download needs when the disk filled up part-way through it (how much more was
/// coming is not known): a first install of a game, its Java and a pack takes about this much
/// with the launch's margin.
pub const NEED_GUESS: u64 = 2 * GB;

/// Below this the cleanup is not worth a visit when it cannot free what is missing anyway.
pub const CLEANUP_WORTH: u64 = 256 * MB;

/// Debug builds: stands in for the other disks (`D:\=500000000000;E:\=1000`, root and free
/// bytes), so an end-to-end run reaches "Veri Klasörünü Taşı" without a second disk. Ignored in
/// release builds.
pub const OTHER_DISKS_ENV: &str = "PROJECTS_E2E_OTHER_DISKS";

/// A disk the data folder could move to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Disk {
    /// Its root (`D:\`).
    pub root: PathBuf,
    pub free: u64,
}

impl Disk {
    /// "D:" for a disk root, else the root as it is.
    pub fn label(&self) -> String {
        let text = self.root.to_string_lossy();
        text.trim_end_matches(['\\', '/']).to_owned()
    }
}

/// The data folder's disk after a download did not fit.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Situation {
    /// Room the download needs there, with the launch's margin; `None` when the disk filled up
    /// part-way through a download.
    pub needed: Option<u64>,
    /// Free space there now.
    pub free: u64,
    /// What the launcher's cleanup can free there.
    pub reclaimable: u64,
}

impl Situation {
    /// The need, or [`NEED_GUESS`] when it is not known.
    pub fn need(&self) -> u64 {
        self.needed.unwrap_or(NEED_GUESS)
    }

    /// What is missing on the disk.
    pub fn short(&self) -> u64 {
        self.need().saturating_sub(self.free)
    }
}

/// What the toast offers.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Advice {
    /// "Yer Aç": the cleanup frees at least what is missing (or the download fits now: room was
    /// made meanwhile, or the disk that was short is not the data folder's).
    Cleanup,
    /// "Veri Klasörünü Taşı" with `target` (a `ProjectsLauncher` folder on `disk`) picked: that
    /// disk holds the data folder and the download.
    Move { target: PathBuf, disk: Disk },
    /// Nothing the launcher does is enough: `short` more has to be freed on the data folder's
    /// disk (`None` when the need is not known); `cleanup` when the cleanup still frees a fair
    /// part of it.
    FreeUp { short: Option<u64>, cleanup: bool },
}

/// The decision. `data_bytes` (the data folder's size: it walks the folder) is asked only when a
/// disk has room for the download at all. The roomiest disk that holds the folder, the download
/// and the move's margin is offered.
pub fn advise(
    situation: Situation,
    disks: &[Disk],
    current: &Path,
    data_bytes: impl FnOnce() -> u64,
) -> Advice {
    let short = situation.short();
    if short == 0 || situation.reclaimable >= short {
        return Advice::Cleanup;
    }
    let need = situation.need().saturating_add(SPACE_MARGIN);
    let mut roomy: Vec<&Disk> = disks.iter().filter(|disk| disk.free >= need).collect();
    roomy.sort_by(|a, b| b.free.cmp(&a.free).then_with(|| a.root.cmp(&b.root)));
    if !roomy.is_empty() {
        let wanted = need.saturating_add(data_bytes());
        for disk in roomy.into_iter().take_while(|disk| disk.free >= wanted) {
            if let Some(target) = suggested_target(&disk.root, current) {
                return Advice::Move {
                    target,
                    disk: disk.clone(),
                };
            }
        }
    }
    Advice::FreeUp {
        short: situation.needed.map(|_| short),
        cleanup: situation.reclaimable >= CLEANUP_WORTH,
    }
}

/// The room a "not enough room" text names, `(needed, free)`: the details a launch's or an
/// install's shortfall wrote (`not enough room: <n> bytes needed for ..., <m> bytes free`, see
/// `pl_mc::install::space::Shortfall`), so the toast weighs the same figures. `None` for any other
/// text (a disk that filled up part-way through a download names neither).
pub fn room_in_details(details: &str) -> Option<(u64, u64)> {
    const START: &str = "not enough room: ";
    const NEEDED: &str = " bytes needed";
    const FREE: &str = " bytes free";
    let rest = &details[details.find(START)? + START.len()..];
    let needed = rest[..rest.find(NEEDED)?].trim().parse().ok()?;
    let line = rest.lines().next().unwrap_or(rest);
    let before_free = &line[..line.rfind(FREE)?];
    let free = before_free
        .rsplit(|c: char| !c.is_ascii_digit())
        .next()?
        .parse()
        .ok()?;
    Some((needed, free))
}

/// The drive letter a path lives on (through links: the folder's real place), upper case.
pub fn drive_letter(path: &Path) -> Option<char> {
    let resolved = std::fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
    match resolved.components().next()? {
        Component::Prefix(prefix) => match prefix.kind() {
            Prefix::Disk(letter) | Prefix::VerbatimDisk(letter) => {
                Some(char::from(letter).to_ascii_uppercase())
            }
            _ => None,
        },
        _ => None,
    }
}

/// The other disks of this computer the data folder may move to, with their free space: only disks
/// that prove they are built in ([`built_in`]: unplugged, the data would be gone; a network disk
/// is not this computer's), NTFS or ReFS (the move makes the folder's links again there). The disk
/// of `current` is left out. Empty on other systems (a second disk is a mount point there, not
/// offered).
pub fn other_disks(current: &Path) -> Vec<Disk> {
    if let Some(disks) = disks_override() {
        let here = drive_letter(current);
        return disks
            .into_iter()
            .filter(|disk| here.is_none() || drive_letter(&disk.root) != here)
            .collect();
    }
    #[cfg(windows)]
    {
        windows_disks::list(drive_letter(current))
    }
    #[cfg(not(windows))]
    {
        let _ = current;
        Vec::new()
    }
}

/// The disks to weigh for a move: [`other_disks`], or none when the data folder cannot move (a
/// folder `PROJECTS_LAUNCHER_DATA_DIR` pins). A pinned folder then gets the advice of a computer
/// with no other disk: the cleanup, or how much to free with the system's storage settings.
pub fn move_candidates(current: &Path, movable: bool) -> Vec<Disk> {
    if movable {
        other_disks(current)
    } else {
        Vec::new()
    }
}

/// Debug builds' stand-in for the other disks ([`OTHER_DISKS_ENV`]).
fn disks_override() -> Option<Vec<Disk>> {
    #[cfg(debug_assertions)]
    {
        parse_disks(&std::env::var(OTHER_DISKS_ENV).ok()?)
    }
    #[cfg(not(debug_assertions))]
    {
        None
    }
}

#[cfg(any(debug_assertions, test))]
fn parse_disks(value: &str) -> Option<Vec<Disk>> {
    let disks: Vec<Disk> = value
        .split(';')
        .filter(|part| !part.trim().is_empty())
        .filter_map(|part| {
            let (root, free) = part.rsplit_once('=')?;
            Some(Disk {
                root: PathBuf::from(root.trim()),
                free: free.trim().parse().ok()?,
            })
        })
        .collect();
    Some(disks)
}

/// What a disk says about itself: Windows' answers for the physical disk behind a drive letter.
#[cfg(any(windows, test))]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct DeviceFacts {
    /// The device descriptor's `STORAGE_BUS_TYPE`.
    bus: i32,
    /// The device descriptor's removable media.
    removable_media: bool,
    /// Hot-plug info: removable media, media swapped while running, a device pulled out while
    /// running (USB and eSATA disks, Thunderbolt and USB4 enclosures, which report an NVMe bus).
    media_removable: bool,
    media_hotplug: bool,
    device_hotplug: bool,
}

/// Buses of disks built into a computer: SCSI, ATA, RAID, SAS, SATA, Storage Spaces, NVMe,
/// storage class memory, UFS. Not unknown (0), ATAPI, 1394, SSA, Fibre Channel, USB, iSCSI, SD,
/// MMC, virtual or file-backed virtual disks, nor NVMe over fabrics.
#[cfg(any(windows, test))]
const BUILT_IN_BUSES: [i32; 9] = [1, 3, 8, 10, 11, 16, 17, 18, 19];

/// Only a disk that proves it is built in is offered: every answer came back, its bus is a built-in
/// one, its media is not removable and neither it nor its media can be pulled out while running.
#[cfg(any(windows, test))]
fn built_in(facts: Option<DeviceFacts>) -> bool {
    facts.is_some_and(|facts| {
        BUILT_IN_BUSES.contains(&facts.bus)
            && !facts.removable_media
            && !facts.media_removable
            && !facts.media_hotplug
            && !facts.device_hotplug
    })
}

#[cfg(windows)]
mod windows_disks {
    use std::path::PathBuf;

    use windows::Win32::Foundation::{CloseHandle, HANDLE};
    use windows::Win32::Storage::FileSystem::{
        CreateFileW, FILE_FLAGS_AND_ATTRIBUTES, FILE_SHARE_READ, FILE_SHARE_WRITE, GetDriveTypeW,
        GetLogicalDrives, GetVolumeInformationW, OPEN_EXISTING,
    };
    use windows::Win32::System::IO::DeviceIoControl;
    use windows::Win32::System::Ioctl::{
        IOCTL_STORAGE_GET_DEVICE_NUMBER, IOCTL_STORAGE_GET_HOTPLUG_INFO,
        IOCTL_STORAGE_QUERY_PROPERTY, PropertyStandardQuery, STORAGE_DEVICE_DESCRIPTOR,
        STORAGE_DEVICE_NUMBER, STORAGE_HOTPLUG_INFO, STORAGE_PROPERTY_QUERY, StorageDeviceProperty,
    };
    use windows::core::HSTRING;

    use super::{DeviceFacts, Disk, built_in};

    /// `GetDriveTypeW`'s answer for a fixed disk.
    const DRIVE_FIXED: u32 = 3;
    /// `STORAGE_DEVICE_NUMBER::DeviceType` of a disk (`FILE_DEVICE_DISK`).
    const FILE_DEVICE_DISK: u32 = 7;

    pub(super) fn list(here: Option<char>) -> Vec<Disk> {
        // SAFETY: no arguments; a bit mask of the drive letters in use.
        let mask = unsafe { GetLogicalDrives() };
        (0..26u8)
            .filter(|index| mask & (1 << index) != 0)
            .map(|index| char::from(b'A' + index))
            .filter(|letter| Some(*letter) != here)
            .filter_map(|letter| {
                let root = format!("{letter}:\\");
                let wide = HSTRING::from(root.as_str());
                // SAFETY: a valid, nul-terminated root path.
                if unsafe { GetDriveTypeW(&wide) } != DRIVE_FIXED
                    || !keeps_links(&wide)
                    || !built_in(device_facts(letter))
                {
                    return None;
                }
                let root = PathBuf::from(root);
                let free = crate::usage::free_space(&root)?;
                Some(Disk { root, free })
            })
            .collect()
    }

    /// NTFS or ReFS: the move makes the data folder's links (junctions) again on the new disk.
    fn keeps_links(root: &HSTRING) -> bool {
        let mut name = [0u16; 32];
        // SAFETY: the buffer outlives the call; the other outputs are not asked for.
        let read = unsafe { GetVolumeInformationW(root, None, None, None, None, Some(&mut name)) };
        if read.is_err() {
            return false;
        }
        let end = name.iter().position(|&c| c == 0).unwrap_or(name.len());
        let file_system = String::from_utf16_lossy(&name[..end]);
        file_system.eq_ignore_ascii_case("NTFS") || file_system.eq_ignore_ascii_case("ReFS")
    }

    /// A handle closed when dropped.
    struct Handle(HANDLE);

    impl Drop for Handle {
        fn drop(&mut self) {
            // SAFETY: the handle came from CreateFileW and is closed once.
            unsafe {
                let _ = CloseHandle(self.0);
            }
        }
    }

    /// A volume or a disk opened without access rights: only its descriptions are read.
    fn open(path: &str) -> Option<Handle> {
        let path = HSTRING::from(path);
        // SAFETY: a valid, nul-terminated device path; the handle is closed by `Handle`.
        unsafe {
            CreateFileW(
                &path,
                0,
                FILE_SHARE_READ | FILE_SHARE_WRITE,
                None,
                OPEN_EXISTING,
                FILE_FLAGS_AND_ATTRIBUTES(0),
                None,
            )
        }
        .ok()
        .map(Handle)
    }

    /// A fixed-size answer to `code` (no input); `None` unless the device gave all of it.
    fn answer<T: Default>(handle: &Handle, code: u32) -> Option<T> {
        let mut out = T::default();
        let mut returned = 0u32;
        // SAFETY: `out` lives through the call and its size is given.
        unsafe {
            DeviceIoControl(
                handle.0,
                code,
                None,
                0,
                Some(std::ptr::from_mut(&mut out).cast()),
                size_of::<T>() as u32,
                Some(&mut returned),
                None,
            )
        }
        .ok()?;
        (returned as usize >= size_of::<T>()).then_some(out)
    }

    /// The device descriptor's bus and removable media.
    fn descriptor(disk: &Handle) -> Option<(i32, bool)> {
        let query = STORAGE_PROPERTY_QUERY {
            PropertyId: StorageDeviceProperty,
            QueryType: PropertyStandardQuery,
            AdditionalParameters: [0],
        };
        // The descriptor with its strings after it; aligned for the struct read below.
        let mut buffer = [0u64; 128];
        let mut returned = 0u32;
        // SAFETY: both buffers live through the call and their sizes are given.
        unsafe {
            DeviceIoControl(
                disk.0,
                IOCTL_STORAGE_QUERY_PROPERTY,
                Some(std::ptr::from_ref(&query).cast()),
                size_of::<STORAGE_PROPERTY_QUERY>() as u32,
                Some(buffer.as_mut_ptr().cast()),
                size_of_val(&buffer) as u32,
                Some(&mut returned),
                None,
            )
        }
        .ok()?;
        if (returned as usize) < size_of::<STORAGE_DEVICE_DESCRIPTOR>() - 1 {
            return None;
        }
        // SAFETY: the buffer is u64-aligned and holds at least the descriptor's fixed part.
        let descriptor =
            unsafe { std::ptr::read(buffer.as_ptr().cast::<STORAGE_DEVICE_DESCRIPTOR>()) };
        Some((descriptor.BusType.0, descriptor.RemovableMedia))
    }

    /// What the physical disk behind a drive letter says about itself: the volume names its disk
    /// (a volume over several disks names none), the disk its bus and hot-plug info. `None` when
    /// any answer is missing.
    pub(super) fn device_facts(letter: char) -> Option<DeviceFacts> {
        let number = {
            let volume = open(&format!(r"\\.\{letter}:"))?;
            answer::<STORAGE_DEVICE_NUMBER>(&volume, IOCTL_STORAGE_GET_DEVICE_NUMBER)?
        };
        if number.DeviceType != FILE_DEVICE_DISK {
            return None;
        }
        let disk = open(&format!(r"\\.\PhysicalDrive{}", number.DeviceNumber))?;
        let (bus, removable_media) = descriptor(&disk)?;
        let hotplug = answer::<STORAGE_HOTPLUG_INFO>(&disk, IOCTL_STORAGE_GET_HOTPLUG_INFO)?;
        Some(DeviceFacts {
            bus,
            removable_media,
            media_removable: hotplug.MediaRemovable,
            media_hotplug: hotplug.MediaHotplug,
            device_hotplug: hotplug.DeviceHotplug,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const MOVE_NEED: u64 = SPACE_MARGIN;

    fn situation(needed: Option<u64>, free: u64, reclaimable: u64) -> Situation {
        Situation {
            needed,
            free,
            reclaimable,
        }
    }

    fn disk(root: &Path, free: u64) -> Disk {
        Disk {
            root: root.to_path_buf(),
            free,
        }
    }

    #[test]
    fn the_cleanup_when_it_frees_what_is_missing() {
        let place = tempfile::tempdir().unwrap();
        let current = place.path().join("data");
        let other = tempfile::tempdir().unwrap();
        let disks = [disk(other.path(), 500 * GB)];
        let asked = std::cell::Cell::new(false);
        let size = || {
            asked.set(true);
            0
        };
        // 1,2 GB needed, 300 MB free: 900 MB missing, the cleanup frees 1 GB.
        let advice = advise(
            situation(Some(1200 * MB), 300 * MB, GB),
            &disks,
            &current,
            size,
        );
        assert_eq!(advice, Advice::Cleanup);
        assert!(
            !asked.get(),
            "the folder is not walked when the cleanup is enough"
        );
        // It fits now: nothing to move.
        let fits = advise(situation(Some(GB), 2 * GB, 0), &disks, &current, || 0);
        assert_eq!(fits, Advice::Cleanup);
    }

    #[test]
    fn a_fresh_install_moves_to_the_roomiest_disk_that_holds_it() {
        let place = tempfile::tempdir().unwrap();
        let current = place.path().join("data");
        let small = tempfile::tempdir().unwrap();
        let big = tempfile::tempdir().unwrap();
        let disks = [disk(small.path(), 3 * GB), disk(big.path(), 400 * GB)];
        // Nothing to clean on a fresh install; 1,2 GB needed, 300 MB free.
        let advice = advise(
            situation(Some(1200 * MB), 300 * MB, 0),
            &disks,
            &current,
            || 20 * MB,
        );
        let Advice::Move { target, disk } = advice else {
            panic!("expected a move, got {advice:?}");
        };
        assert_eq!(disk.root, big.path());
        assert_eq!(target, big.path().join("ProjectsLauncher"));
    }

    #[test]
    fn a_disk_that_cannot_hold_the_folder_too_is_not_offered() {
        let place = tempfile::tempdir().unwrap();
        let current = place.path().join("data");
        let other = tempfile::tempdir().unwrap();
        // Room for the download and the margin, not for the 40 GB folder as well.
        let disks = [disk(other.path(), 10 * GB)];
        let advice = advise(
            situation(Some(2 * GB), GB, 100 * MB),
            &disks,
            &current,
            || 40 * GB,
        );
        assert_eq!(
            advice,
            Advice::FreeUp {
                short: Some(GB),
                cleanup: false
            }
        );
        // Exactly the folder, the download and the move's margin is enough.
        let exact = [disk(other.path(), 40 * GB + 2 * GB + MOVE_NEED)];
        let fits = advise(situation(Some(2 * GB), GB, 0), &exact, &current, || 40 * GB);
        assert!(matches!(fits, Advice::Move { .. }), "{fits:?}");
    }

    #[test]
    fn a_taken_place_falls_to_the_numbered_one_then_to_the_next_disk() {
        let place = tempfile::tempdir().unwrap();
        let current = place.path().join("data");
        let first = tempfile::tempdir().unwrap();
        let second = tempfile::tempdir().unwrap();
        for name in ["ProjectsLauncher", "ProjectsLauncher2"] {
            std::fs::create_dir_all(first.path().join(name)).unwrap();
            std::fs::write(first.path().join(name).join("keep.txt"), b"x").unwrap();
        }
        let disks = [disk(first.path(), 900 * GB), disk(second.path(), 100 * GB)];
        let advice = advise(situation(Some(GB), 0, 0), &disks, &current, || MB);
        let Advice::Move { target, .. } = advice else {
            panic!("expected a move, got {advice:?}");
        };
        assert_eq!(target, second.path().join("ProjectsLauncher"));

        std::fs::remove_dir_all(first.path().join("ProjectsLauncher2")).unwrap();
        let numbered = advise(situation(Some(GB), 0, 0), &disks, &current, || MB);
        let Advice::Move { target, .. } = numbered else {
            panic!("expected a move, got {numbered:?}");
        };
        assert_eq!(target, first.path().join("ProjectsLauncher2"));
    }

    #[test]
    fn nothing_helps_says_how_much_and_whether_the_cleanup_is_worth_it() {
        let place = tempfile::tempdir().unwrap();
        let current = place.path().join("data");
        let asked = std::cell::Cell::new(false);
        let size = || {
            asked.set(true);
            0
        };
        let none = advise(situation(Some(1200 * MB), 300 * MB, 0), &[], &current, size);
        assert_eq!(
            none,
            Advice::FreeUp {
                short: Some(900 * MB),
                cleanup: false
            }
        );
        assert!(!asked.get(), "no disk has room: the folder is not walked");
        let part = advise(situation(Some(4 * GB), GB, 600 * MB), &[], &current, || 0);
        assert_eq!(
            part,
            Advice::FreeUp {
                short: Some(3 * GB),
                cleanup: true
            }
        );
    }

    #[test]
    fn a_disk_that_filled_up_part_way_uses_the_guess() {
        let place = tempfile::tempdir().unwrap();
        let current = place.path().join("data");
        let other = tempfile::tempdir().unwrap();
        let disks = [disk(other.path(), 50 * GB)];
        let advice = advise(situation(None, 10 * MB, 0), &disks, &current, || 300 * MB);
        assert!(matches!(advice, Advice::Move { .. }), "{advice:?}");
        let alone = advise(situation(None, 10 * MB, 0), &[], &current, || 0);
        assert_eq!(
            alone,
            Advice::FreeUp {
                short: None,
                cleanup: false
            }
        );
        // The cleanup frees more than the guess: it goes first.
        let clean = advise(situation(None, 10 * MB, 3 * GB), &disks, &current, || 0);
        assert_eq!(clean, Advice::Cleanup);
    }

    #[test]
    fn a_pinned_folder_is_never_offered_a_move() {
        let place = tempfile::tempdir().unwrap();
        let current = place.path().join("data");
        let pinned = move_candidates(&current, false);
        assert!(pinned.is_empty());
        // Nothing to clean: how much to free, as on a computer with no other disk.
        let advice = advise(
            situation(Some(1200 * MB), 300 * MB, 0),
            &pinned,
            &current,
            || 0,
        );
        assert_eq!(
            advice,
            Advice::FreeUp {
                short: Some(900 * MB),
                cleanup: false
            }
        );
        // The cleanup still comes first when it frees what is missing.
        let clean = advise(
            situation(Some(1200 * MB), 300 * MB, GB),
            &pinned,
            &current,
            || 0,
        );
        assert_eq!(clean, Advice::Cleanup);
    }

    #[test]
    fn room_is_read_from_both_details_texts() {
        // A launch's room check, with the code line the page keeps first (as the preview's mock
        // writes it, and as launch.rs does).
        let launch = "DISK-DOLU\nnot enough room: 1288490189 bytes needed for 961893990 bytes to download, 314572800 bytes free";
        assert_eq!(room_in_details(launch), Some((1_288_490_189, 314_572_800)));
        let checked = pl_mc::install::space::Shortfall {
            needed: 1_288_490_189,
            free: 314_572_800,
            missing: 961_893_990,
        };
        assert_eq!(
            room_in_details(&format!("DISK-DOLU\n{}", checked.launch_details())),
            Some((1_288_490_189, 314_572_800))
        );
        // An install's (`pl_mc::Error::NoRoom`).
        let short = pl_mc::install::space::Shortfall {
            needed: 2_000,
            free: 1_000,
            missing: 1_500,
        };
        let install = pl_mc::Error::NoRoom(short).to_string();
        assert_eq!(room_in_details(&install), Some((2_000, 1_000)), "{install}");
        // A disk that filled up during a download names no figures.
        let full = "DISK-DOLU\nI/O error at assets/objects/5f/5ff0.part: There is not enough space on the disk. (os error 112)";
        assert_eq!(room_in_details(full), None);
        assert_eq!(room_in_details(""), None);
        assert_eq!(room_in_details("not enough room: many bytes needed"), None);
    }

    #[test]
    fn disks_are_named_by_their_letter() {
        let disk = Disk {
            root: PathBuf::from("D:\\"),
            free: 1,
        };
        assert_eq!(disk.label(), "D:");
        assert_eq!(
            parse_disks("D:\\=500;E:\\=7; ;bad"),
            Some(vec![
                Disk {
                    root: PathBuf::from("D:\\"),
                    free: 500
                },
                Disk {
                    root: PathBuf::from("E:\\"),
                    free: 7
                },
            ])
        );
    }

    fn facts(bus: i32) -> DeviceFacts {
        DeviceFacts {
            bus,
            removable_media: false,
            media_removable: false,
            media_hotplug: false,
            device_hotplug: false,
        }
    }

    #[test]
    fn only_disks_that_prove_they_are_built_in_are_offered() {
        // SCSI, ATA, RAID, SAS, SATA, Storage Spaces, NVMe, storage class memory, UFS.
        for bus in [1, 3, 8, 10, 11, 16, 17, 18, 19] {
            assert!(built_in(Some(facts(bus))), "bus {bus}");
        }
        // Unknown, ATAPI, 1394, SSA, Fibre Channel, USB, iSCSI, SD, MMC, virtual, file-backed
        // virtual, NVMe over fabrics.
        for bus in [0, 2, 4, 5, 6, 7, 9, 12, 13, 14, 15, 20] {
            assert!(!built_in(Some(facts(bus))), "bus {bus}");
        }
        // A Thunderbolt or USB4 enclosure says NVMe but can be pulled out while running.
        let enclosure = DeviceFacts {
            device_hotplug: true,
            ..facts(17)
        };
        assert!(!built_in(Some(enclosure)));
        for removable in [
            DeviceFacts {
                removable_media: true,
                ..facts(11)
            },
            DeviceFacts {
                media_removable: true,
                ..facts(11)
            },
            DeviceFacts {
                media_hotplug: true,
                ..facts(11)
            },
        ] {
            assert!(!built_in(Some(removable)), "{removable:?}");
        }
        // A disk that did not answer is not offered.
        assert!(!built_in(None));
    }

    #[cfg(windows)]
    #[test]
    fn this_computers_other_disks_leave_out_the_data_folders() {
        let here = std::env::temp_dir();
        let letter = drive_letter(&here).expect("the temp folder is on a drive");
        for disk in other_disks(&here) {
            assert_ne!(drive_letter(&disk.root), Some(letter), "{disk:?}");
            assert!(disk.label().ends_with(':'), "{disk:?}");
        }
    }
}
