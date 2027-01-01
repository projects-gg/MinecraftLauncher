//! What the overlay mod saw while a game stood still (FREEZE; the mod's `freeze` package in
//! `mods/projects-overlay`). A game Windows closes because it no longer answers leaves no crash
//! report and no last line in its log. The mod's watch leaves `.launcher/freeze.txt` in the game's
//! folder instead: what the render thread was doing 5, 10 and 20 seconds into the standstill. A long
//! load writes one too, so a report counts only when it is of this very run and the game never moved
//! again (or only just before it ended: the player closed it as it came back), and it says something
//! only about a run that ended as a hung one.

use std::fs::File;
use std::io::Read;
use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

/// The report's folder and name, in the game's folder.
const FOLDER: &str = ".launcher";
const FILE: &str = "freeze.txt";
/// Its first line: the one format there is (the mod's `FreezeReport`; the two change together).
const FIRST_LINE: &str = "Projects freeze report 1";
/// The mod keeps its report below this; nothing past it is read.
const MAX_BYTES: u64 = 64 * 1024;
/// A report of a game that moved again still counts when it was written this shortly before the
/// game ended: the player closed the frozen window as the game came back.
const RECENT_MS: u128 = 30_000;

/// A freeze the game never came back from, as of its last sample.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Freeze {
    pub pid: u32,
    /// When the report was written (milliseconds since 1970), `blocked_ms` into the freeze.
    pub time_ms: u64,
    /// How long the game had stood still by then; it did so until it ended.
    pub blocked_ms: u64,
    /// A world or a server was open.
    pub in_world: bool,
    pub heap_used_mb: u64,
    pub heap_max_mb: u64,
    /// How long the garbage collectors held the game during the freeze.
    pub gc_ms: u64,
    /// How much of the freeze the watch itself was held with the game, beside the collectors: the
    /// whole game stood, not its render thread alone.
    pub held_ms: u64,
    /// The game moved again, only just before it ended ([`RECENT_MS`]).
    pub recovered: bool,
    /// How far into the freeze the stack was taken.
    pub sample_ms: u64,
    /// The render thread's Java state: `RUNNABLE` when it was working or inside a native call,
    /// `BLOCKED`, `WAITING` or `TIMED_WAITING` when it waited.
    pub state: String,
    /// The render thread's frames, the innermost first, one per line as a crash report prints them
    /// (`\tat knot//net.minecraft…`).
    pub stack: String,
    /// The frames of the thread that held the lock it waited for, printed the same way; empty when it
    /// waited for no such lock.
    pub owner: String,
}

impl Freeze {
    /// The heap was nearly full and the collectors held the game for most of the freeze: it ran
    /// out of memory without ever saying so.
    pub fn out_of_memory(&self) -> bool {
        self.heap_max_mb > 0
            && self.heap_used_mb * 10 >= self.heap_max_mb * 9
            && self.gc_ms * 2 >= self.blocked_ms
            && self.gc_ms > 0
    }

    /// The whole game stood with its render thread for most of the freeze: the computer, not the
    /// game, was stuck (out of memory, it was moving memory to the disk).
    pub fn stalled(&self) -> bool {
        self.held_ms > 0 && self.held_ms * 2 >= self.blocked_ms
    }
}

/// The freeze that the game `pid` in `game_dir`, started at `since`, never came back from (read
/// as it ends). `None` when the mod left no report, when the report is another process's (a `pid`
/// of `None` takes any), is older than the run, or says that the game moved again before
/// [`RECENT_MS`].
pub fn read_freeze(game_dir: &Path, pid: Option<u32>, since: SystemTime) -> Option<Freeze> {
    read_freeze_at(game_dir, pid, since, SystemTime::now())
}

/// [`read_freeze`] for a game that ended at `ended`.
fn read_freeze_at(
    game_dir: &Path,
    pid: Option<u32>,
    since: SystemTime,
    ended: SystemTime,
) -> Option<Freeze> {
    let mut bytes = Vec::new();
    File::open(game_dir.join(FOLDER).join(FILE))
        .ok()?
        .take(MAX_BYTES)
        .read_to_end(&mut bytes)
        .ok()?;
    let freeze = parse(&String::from_utf8_lossy(&bytes))?;
    let ms = |time: SystemTime| time.duration_since(UNIX_EPOCH).map_or(0, |t| t.as_millis());
    let written = u128::from(freeze.time_ms);
    let this_run = pid.is_none_or(|pid| pid == freeze.pid) && written >= ms(since);
    let unanswered = !freeze.recovered || written + RECENT_MS >= ms(ended);
    (this_run && unanswered).then_some(freeze)
}

/// The overlay mod writes this run's freezes itself: its report of the game `pid`, started at
/// `since`, is there, whatever it says.
pub(super) fn watched(game_dir: &Path, pid: u32, since: SystemTime) -> bool {
    std::fs::read(game_dir.join(FOLDER).join(FILE))
        .ok()
        .and_then(|bytes| parse(&String::from_utf8_lossy(&bytes)))
        .is_some_and(|freeze| {
            let since = since
                .duration_since(UNIX_EPOCH)
                .map_or(0, |t| t.as_millis());
            freeze.pid == pid && u128::from(freeze.time_ms) >= since
        })
}

/// One look at the render thread.
struct Sample {
    at_ms: u64,
    state: String,
    stack: Vec<String>,
    owner: Vec<String>,
}

/// The milliseconds of a `Sample <n> at <ms> ms:` line.
fn sample_at(line: &str) -> Option<u64> {
    let (_, at) = line.strip_prefix("Sample ")?.split_once(" at ")?;
    at.trim_end().strip_suffix(" ms:")?.parse().ok()
}

/// Reads a report; `None` for another format and a report without its process, its time or a
/// single stack. One that does not say the game stood still is of a game that moved again. Lines
/// and keys it does not know are passed over.
fn parse(text: &str) -> Option<Freeze> {
    let mut lines = text.lines();
    if lines.next()?.trim_end() != FIRST_LINE {
        return None;
    }
    let mut pid = None;
    let mut time_ms = None;
    let mut recovered = true;
    let mut in_world = false;
    let (mut blocked_ms, mut heap_used_mb, mut heap_max_mb, mut gc_ms, mut held_ms) =
        (0, 0, 0, 0, 0);
    let mut samples: Vec<Sample> = Vec::new();
    let mut in_owner = false;
    for line in lines {
        if let Some(at_ms) = sample_at(line) {
            samples.push(Sample {
                at_ms,
                state: "RUNNABLE".to_owned(),
                stack: Vec::new(),
                owner: Vec::new(),
            });
            in_owner = false;
            continue;
        }
        let Some(sample) = samples.last_mut() else {
            let Some((key, value)) = line.split_once(':') else {
                continue;
            };
            let value = value.trim();
            let number = || value.parse::<u64>().unwrap_or_default();
            match key {
                "pid" => pid = value.parse().ok(),
                "time" => time_ms = value.parse().ok(),
                "recovered" => recovered = value != "false",
                "inWorld" => in_world = value == "true",
                "blockedMs" => blocked_ms = number(),
                "heapUsedMb" => heap_used_mb = number(),
                "heapMaxMb" => heap_max_mb = number(),
                "gcMs" => gc_ms = number(),
                "heldMs" => held_ms = number(),
                _ => {}
            }
            continue;
        };
        if line.trim_start().starts_with("at ") {
            let frames = if in_owner {
                &mut sample.owner
            } else {
                &mut sample.stack
            };
            frames.push(line.to_owned());
        } else if line.trim_end() == "Owner:" {
            in_owner = true;
        } else if let Some(state) = line.strip_prefix("State:") {
            sample.state = state.trim().to_owned();
        }
    }
    let last = samples
        .into_iter()
        .rev()
        .find(|sample| !sample.stack.is_empty())?;
    Some(Freeze {
        pid: pid?,
        time_ms: time_ms?,
        blocked_ms,
        in_world,
        heap_used_mb,
        heap_max_mb,
        gc_ms,
        held_ms,
        recovered,
        sample_ms: last.at_ms,
        state: last.state,
        stack: last.stack.join("\n"),
        owner: last.owner.join("\n"),
    })
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::*;

    /// To the letter what the mod's `FreezeReportTest` expects it to write.
    const REPORT: &str = "\
Projects freeze report 1
pid: 4711
time: 1797530000000
blockedMs: 12004
recovered: false
inWorld: true
heapUsedMb: 1800
heapMaxMb: 4096
gcMs: 35
heldMs: 0
Sample 1 at 5003 ms:
\tat knot//net.minecraft.client.Minecraft.runTick(Minecraft.java:1226)
\tat knot//net.minecraft.client.main.Main.main(Main.java:281)
Sample 2 at 12004 ms:
State: BLOCKED
\tat knot//com.example.slowmod.Sync.take(Sync.java:41)
\tat knot//net.minecraft.client.Minecraft.runTick(Minecraft.java:1226)
Owner:
\tat knot//com.example.slowmod.Sync.read(Native Method)
\tat com.example.Late.run(Unknown Source)
";

    fn at(ms: u64) -> SystemTime {
        UNIX_EPOCH + Duration::from_millis(ms)
    }

    /// A game folder with `report` in it.
    fn game(report: impl AsRef<[u8]>) -> tempfile::TempDir {
        let dir = tempfile::tempdir().unwrap();
        std::fs::create_dir(dir.path().join(FOLDER)).unwrap();
        std::fs::write(dir.path().join(FOLDER).join(FILE), report).unwrap();
        dir
    }

    /// When the report was written.
    const WRITTEN: u64 = 1_797_530_000_000;

    fn read(report: impl AsRef<[u8]>) -> Option<Freeze> {
        read_freeze_at(game(report).path(), None, UNIX_EPOCH, at(WRITTEN + 60_000))
    }

    #[test]
    fn a_freeze_is_read_as_of_its_last_sample() {
        let dir = game(REPORT);
        let freeze =
            read_freeze_at(dir.path(), Some(4711), at(1_797_529_900_000), at(WRITTEN)).unwrap();
        assert_eq!(
            freeze,
            Freeze {
                pid: 4711,
                time_ms: 1_797_530_000_000,
                blocked_ms: 12_004,
                in_world: true,
                heap_used_mb: 1_800,
                heap_max_mb: 4_096,
                gc_ms: 35,
                held_ms: 0,
                recovered: false,
                sample_ms: 12_004,
                state: "BLOCKED".into(),
                stack: "\tat knot//com.example.slowmod.Sync.take(Sync.java:41)\n\
                        \tat knot//net.minecraft.client.Minecraft.runTick(Minecraft.java:1226)"
                    .into(),
                owner: "\tat knot//com.example.slowmod.Sync.read(Native Method)\n\
                        \tat com.example.Late.run(Unknown Source)"
                    .into(),
            }
        );
    }

    #[test]
    fn only_this_run_and_a_game_that_never_moved_again_count() {
        let dir = game(REPORT);
        let written = at(WRITTEN);
        let ended = at(WRITTEN + 60_000);
        assert!(read_freeze_at(dir.path(), None, written, ended).is_some());
        assert_eq!(read_freeze_at(dir.path(), Some(4712), written, ended), None);
        let later = written + Duration::from_millis(1);
        assert_eq!(read_freeze_at(dir.path(), Some(4711), later, ended), None);
        assert_eq!(
            read(REPORT.replace("recovered: false", "recovered: true")),
            None
        );
    }

    #[test]
    fn a_game_closed_as_it_came_back_was_frozen_all_the_same() {
        let moved = game(REPORT.replace("recovered: false", "recovered: true"));
        let read_at = |ended: u64| read_freeze_at(moved.path(), Some(4711), UNIX_EPOCH, at(ended));
        let freeze = read_at(WRITTEN + 20_000).expect("moved just before it ended");
        assert!(freeze.recovered);
        assert_eq!(read_at(WRITTEN + 31_000), None);
    }

    #[test]
    fn a_run_the_mod_writes_about_is_watched() {
        let recovered = game(REPORT.replace("recovered: false", "recovered: true"));
        assert!(watched(recovered.path(), 4711, at(WRITTEN)));
        assert!(!watched(recovered.path(), 4712, at(WRITTEN)));
        assert!(
            !watched(recovered.path(), 4711, at(WRITTEN + 1)),
            "an earlier run's"
        );
        assert!(!watched(
            tempfile::tempdir().unwrap().path(),
            4711,
            UNIX_EPOCH
        ));
    }

    #[test]
    fn a_freeze_the_watch_stood_through_is_the_computers() {
        let held = read(REPORT.replace("heldMs: 0", "heldMs: 7000")).unwrap();
        assert_eq!(held.held_ms, 7_000);
        assert!(held.stalled());
        assert!(!read(REPORT).unwrap().stalled());
        let short = read(REPORT.replace("heldMs: 0", "heldMs: 5000")).unwrap();
        assert!(!short.stalled(), "less than half of the freeze");
    }

    #[test]
    fn a_game_without_a_report_has_no_freeze() {
        let dir = tempfile::tempdir().unwrap();
        assert_eq!(read_freeze(dir.path(), None, UNIX_EPOCH), None);
        // A folder where the report should be.
        std::fs::create_dir_all(dir.path().join(FOLDER).join(FILE)).unwrap();
        assert_eq!(read_freeze(dir.path(), None, UNIX_EPOCH), None);
    }

    #[test]
    fn another_format_or_half_a_report_is_no_freeze() {
        assert_eq!(read(""), None);
        assert_eq!(read(REPORT.replace("report 1", "report 2")), None);
        for line in ["pid: 4711\n", "time: 1797530000000\n", "recovered: false\n"] {
            assert_eq!(read(REPORT.replace(line, "")), None, "without {line}");
        }
        assert_eq!(read(REPORT.replace("pid: 4711", "pid: x")), None);
        let (facts, _) = REPORT.split_once("Sample 1").unwrap();
        assert_eq!(read(facts), None);
    }

    #[test]
    fn what_a_later_mod_adds_is_passed_over() {
        let more = REPORT
            .replace("gcMs: 35\n", "gcMs: 35\nloadedMods: 12\n\nwords\n")
            .replace("State: BLOCKED\n", "State: BLOCKED\nPriority: 5\n")
            .replace('\n', "\r\n");
        assert_eq!(read(more), read(REPORT));
        assert!(read(REPORT).is_some());
    }

    #[test]
    fn a_report_is_read_up_to_the_cap_and_whatever_its_bytes() {
        // The last sample's line is there, its frames are past the cap: the one before it counts.
        let pad = "x".repeat(MAX_BYTES as usize - REPORT.len() - "Sample 3 at 20000 ms:\n\n".len());
        let long = format!("{REPORT}{pad}\nSample 3 at 20000 ms:\n\tat a.B.c(B.java:1)\n");
        assert_eq!(read(&long).unwrap().sample_ms, 12_004);

        let mut odd = REPORT.as_bytes().to_vec();
        odd.extend(b"\tat \xff\xfe.run(Unknown Source)\n");
        assert!(read(&odd).unwrap().owner.ends_with(".run(Unknown Source)"));
    }
}
