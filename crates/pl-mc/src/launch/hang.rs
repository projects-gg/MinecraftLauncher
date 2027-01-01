//! The launcher's own look at a game that stands still (TELEM-2224). The overlay mod watches from the
//! inside ([`super::freeze`]), but many sets have no overlay, and a game Windows closes because it no
//! longer answers leaves nothing behind: most freezes told usage data nothing but that they happened.
//! While the game is on screen its window is asked whether Windows holds it for hung (nothing is sent
//! to it); when it stays so, the Java the game runs on prints what its threads are doing once
//! (`jstack`, beside `java` in the runtimes Mojang ships), and the render thread's stack is read as the
//! mod's report is. A game that moves again, as after a long load, makes it worthless.

use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use tokio::task::JoinHandle;

use super::freeze::{self, Freeze};

/// How often the window is asked.
pub(super) const LOOK: Duration = Duration::from_secs(5);
/// Windows holds a window for hung once it has not looked at its messages for this long.
const WINDOWS_WAITS: Duration = Duration::from_secs(5);
/// Hung in this many looks in a row, the game's threads are printed: a shorter standstill is a load.
const LOOKS: u32 = 2;
/// At most this often in one run (a game that loads in long steps).
const DUMPS: u32 = 3;
/// A print that takes longer is given up: the JVM itself stands still.
const DUMP_LIMIT: Duration = Duration::from_secs(20);
/// A game that moved again this shortly before it ended was closed as it came back.
const RECENT: Duration = Duration::from_secs(30);
/// The threads the game draws from, by name: 1.14 and later, 1.13 and older, and the one it starts on.
const RENDER_THREADS: [&str; 3] = ["Render thread", "Client thread", "main"];

/// The watch over one run.
pub(super) struct Watch {
    pid: u32,
    jstack: PathBuf,
    game_dir: PathBuf,
    started_at: SystemTime,
    standstill: Standstill,
    dump: Option<JoinHandle<Option<Freeze>>>,
}

impl Watch {
    /// `None` when the Java at `java` has no `jstack` beside it (Java 8's runtime, a player's JRE).
    pub(super) fn new(
        pid: u32,
        java: &Path,
        game_dir: &Path,
        started_at: SystemTime,
    ) -> Option<Self> {
        let jstack = java.with_file_name(if cfg!(windows) {
            "jstack.exe"
        } else {
            "jstack"
        });
        jstack.is_file().then(|| Self {
            pid,
            jstack,
            game_dir: game_dir.to_owned(),
            started_at,
            standstill: Standstill::default(),
            dump: None,
        })
    }

    /// One look: whether the game's window is hung now.
    pub(super) fn look(&mut self, hung: bool) {
        if !self.standstill.look(hung, Instant::now())
            // The overlay mod watches this run itself, from closer.
            || freeze::watched(&self.game_dir, self.pid, self.started_at)
        {
            return;
        }
        if let Some(earlier) = self.dump.take() {
            earlier.abort();
        }
        tracing::info!(
            pid = self.pid,
            "the game stands still, looking at its threads"
        );
        let (jstack, pid) = (self.jstack.clone(), self.pid);
        self.dump = Some(tokio::spawn(async move {
            let dump = print_threads(&jstack, pid).await?;
            read_dump(&dump, pid, SystemTime::now())
        }));
    }

    /// What the game was doing in the standstill it ended in.
    pub(super) async fn finish(mut self) -> Option<Freeze> {
        let now = Instant::now();
        let (blocked, recovered) = self.standstill.ended_in(now)?;
        let dump = self.dump.take()?;
        // The print ends with the game it is of.
        let freeze = tokio::time::timeout(Duration::from_secs(2), dump);
        let mut freeze = freeze.await.ok()?.ok()??;
        freeze.blocked_ms = u64::try_from(blocked.as_millis()).unwrap_or(u64::MAX);
        freeze.recovered = recovered;
        Some(freeze)
    }
}

impl Drop for Watch {
    fn drop(&mut self) {
        if let Some(dump) = &self.dump {
            dump.abort();
        }
    }
}

/// When the game stood still, as its looks tell it.
#[derive(Debug, Default)]
struct Standstill {
    /// The first look of the last standstill, and how many found it so.
    since: Option<Instant>,
    looks: u32,
    /// The look that found the game moving after it.
    moved: Option<Instant>,
    dumps: u32,
    /// The last standstill's threads were printed.
    printed: bool,
}

impl Standstill {
    /// Whether the game's threads are to be printed now.
    fn look(&mut self, hung: bool, now: Instant) -> bool {
        if !hung {
            if self.since.is_some() && self.moved.is_none() {
                self.moved = Some(now);
            }
            return false;
        }
        if self.since.is_none() || self.moved.is_some() {
            (self.since, self.moved) = (Some(now), None);
            (self.looks, self.printed) = (0, false);
        }
        self.looks += 1;
        if self.looks != LOOKS || self.dumps >= DUMPS {
            return false;
        }
        self.dumps += 1;
        self.printed = true;
        true
    }

    /// How long the standstill the game ended in lasted, and whether it had just moved again.
    fn ended_in(&self, now: Instant) -> Option<(Duration, bool)> {
        let since = self.since.filter(|_| self.printed)?;
        let over = self.moved.unwrap_or(now);
        if now.saturating_duration_since(over) > RECENT {
            return None;
        }
        let blocked = over.saturating_duration_since(since) + WINDOWS_WAITS;
        Some((blocked, self.moved.is_some()))
    }
}

/// What `jstack <pid>` prints, unless it fails or takes too long.
async fn print_threads(jstack: &Path, pid: u32) -> Option<String> {
    let mut command = tokio::process::Command::new(jstack);
    command
        .args(["-J-Xmx64m", &pid.to_string()])
        // Options meant for the game would be this small program's too.
        .env_remove("JAVA_TOOL_OPTIONS")
        .env_remove("JDK_JAVA_OPTIONS")
        .env_remove("_JAVA_OPTIONS")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .kill_on_drop(true);
    #[cfg(windows)]
    command.creation_flags(crate::java::detect::CREATE_NO_WINDOW);
    let printed = tokio::time::timeout(DUMP_LIMIT, command.output())
        .await
        .ok()?
        .ok()?;
    printed
        .status
        .success()
        .then(|| String::from_utf8_lossy(&printed.stdout).into_owned())
}

/// One thread of a dump.
#[derive(Default)]
struct Thread<'a> {
    name: &'a str,
    state: &'a str,
    frames: Vec<&'a str>,
    /// The lock it waits for, and the ones it holds (`0x000000070ff1a2b8`).
    waits_for: Option<&'a str>,
    holds: Vec<&'a str>,
}

/// The threads of a dump: a line with the quoted name, the state, then the frames and, between them,
/// the locks.
fn threads(dump: &str) -> Vec<Thread<'_>> {
    let lock = |line: &'_ str| -> Option<(usize, usize)> {
        let from = line.find('<')? + 1;
        Some((from, from + line[from..].find('>')?))
    };
    let mut threads: Vec<Thread<'_>> = Vec::new();
    for line in dump.lines() {
        if let Some(rest) = line.strip_prefix('"') {
            threads.push(Thread {
                // A name may hold quotes of its own; what follows it starts with the thread's number
                // or its kind.
                name: rest.split_once('"').map_or(rest, |(name, _)| name),
                ..Thread::default()
            });
            continue;
        }
        let Some(thread) = threads.last_mut() else {
            continue;
        };
        let said = line.trim();
        if let Some(state) = said.strip_prefix("java.lang.Thread.State: ") {
            thread.state = state.split_whitespace().next().unwrap_or_default();
        } else if said.starts_with("at ") {
            thread.frames.push(line.trim_end());
        } else if said.starts_with("- waiting to lock ") {
            thread.waits_for = lock(line).map(|(from, to)| &line[from..to]);
        } else if said.starts_with("- locked ")
            && let Some((from, to)) = lock(line)
        {
            thread.holds.push(&line[from..to]);
        }
    }
    threads
}

/// The render thread of a dump as a freeze of the game `pid`. Only what is read from it stays: the
/// dump itself is never kept.
fn read_dump(dump: &str, pid: u32, now: SystemTime) -> Option<Freeze> {
    let threads = threads(dump);
    let render = RENDER_THREADS
        .iter()
        .find_map(|name| threads.iter().find(|thread| thread.name == *name))
        .filter(|thread| !thread.frames.is_empty())?;
    let owner = render.waits_for.and_then(|lock| {
        threads
            .iter()
            .find(|thread| thread.holds.contains(&lock) && thread.name != render.name)
    });
    Some(Freeze {
        pid,
        time_ms: now.duration_since(UNIX_EPOCH).map_or(0, |time| {
            u64::try_from(time.as_millis()).unwrap_or(u64::MAX)
        }),
        blocked_ms: 0,
        in_world: threads.iter().any(|thread| thread.name == "Server thread"),
        heap_used_mb: 0,
        heap_max_mb: 0,
        gc_ms: 0,
        held_ms: 0,
        recovered: false,
        sample_ms: 0,
        state: render.state.to_owned(),
        stack: render.frames.join("\n"),
        owner: owner.map_or_else(String::new, |owner| owner.frames.join("\n")),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// As JDK 25's `jstack` prints one.
    const DUMP: &str = "\
2027-01-01 15:20:11
Full thread dump OpenJDK 64-Bit Server VM (25.0.1+8-LTS mixed mode, sharing):

Threads class SMR info:
_java_thread_list=0x0000020d5c2e5b50, length=4, elements={
0x0000020d1b7c5a10, 0x0000020d5b0f7ad0
}

\"Render thread\" #1 [18228] prio=10 os_prio=2 cpu=40734.38ms elapsed=71.04s tid=0x0000020d1b7c5a10 nid=18228 waiting for monitor entry  [0x00000077a86fe000]
   java.lang.Thread.State: BLOCKED (on object monitor)
\tat com.example.slowmod.Sync.take(Sync.java:41)
\t- waiting to lock <0x000000070ff1a2b8> (a java.lang.Object)
\tat net.minecraft.client.Minecraft.runTick(Minecraft.java:1226)
\t- locked <0x000000070ff1a000> (a java.lang.Object)
\tat net.minecraft.client.main.Main.main(Main.java:281)

\"Reference Handler\" #9 [21944] daemon prio=10 os_prio=2 cpu=0.00ms elapsed=71.02s tid=0x0000020d5b0f7ad0 nid=21944 waiting on condition  [0x00000077a8dff000]
   java.lang.Thread.State: RUNNABLE
\tat java.lang.ref.Reference.waitForReferencePendingList(java.base@25.0.1/Native Method)

\"Slow \"mod\" worker\" #61 [9020] daemon prio=5 os_prio=0 cpu=15.63ms elapsed=60.11s tid=0x0000020d5b0f7ad1 nid=9020 runnable  [0x00000077a9dff000]
   java.lang.Thread.State: RUNNABLE
\tat com.example.slowmod.Sync.read(Native Method)
\t- locked <0x000000070ff1a2b8> (a java.lang.Object)
\tat com.example.slowmod.Late.run(Late.java:12)

\"Server thread\" #55 [9021] prio=8 os_prio=1 cpu=15.63ms elapsed=60.11s tid=0x0000020d5b0f7ad2 nid=9021 waiting on condition  [0x00000077a9eff000]
   java.lang.Thread.State: TIMED_WAITING (parking)
\tat jdk.internal.misc.Unsafe.park(java.base@25.0.1/Native Method)
\t- parking to wait for  <0x000000070ff1b000> (a java.lang.String)

\"VM Thread\" os_prio=2 cpu=15.63ms elapsed=71.03s tid=0x0000020d5b0e1a10 nid=2212 runnable
";

    #[test]
    fn a_dump_is_read_as_the_mods_report_is() {
        let freeze = read_dump(DUMP, 18_228, SystemTime::now()).unwrap();
        assert_eq!(freeze.pid, 18_228);
        assert_eq!(freeze.state, "BLOCKED");
        assert!(freeze.in_world);
        assert_eq!(
            freeze.stack,
            "\tat com.example.slowmod.Sync.take(Sync.java:41)\n\
             \tat net.minecraft.client.Minecraft.runTick(Minecraft.java:1226)\n\
             \tat net.minecraft.client.main.Main.main(Main.java:281)"
        );
        assert_eq!(
            freeze.owner,
            "\tat com.example.slowmod.Sync.read(Native Method)\n\
             \tat com.example.slowmod.Late.run(Late.java:12)"
        );
        assert!(!freeze.stalled() && !freeze.out_of_memory());
    }

    #[test]
    fn a_dump_without_the_games_thread_says_nothing() {
        let other = DUMP.replace("\"Render thread\"", "\"Worker-1\"");
        assert_eq!(read_dump(&other, 1, SystemTime::now()), None);
        assert_eq!(read_dump("", 1, SystemTime::now()), None);
        let old = DUMP.replace("\"Render thread\"", "\"Client thread\"");
        assert!(read_dump(&old, 1, SystemTime::now()).is_some());
        let menu = DUMP.replace("\"Server thread\"", "\"Worker-2\"");
        assert!(!read_dump(&menu, 1, SystemTime::now()).unwrap().in_world);
    }

    #[test]
    fn only_a_standstill_that_lasts_is_looked_into() {
        let start = Instant::now();
        let at = |secs: u64| start + Duration::from_secs(secs);
        let mut game = Standstill::default();
        assert!(!game.look(false, at(0)));
        assert_eq!(game.ended_in(at(1)), None);
        // One look: a short load.
        assert!(!game.look(true, at(5)));
        assert!(!game.look(false, at(10)));
        assert_eq!(game.ended_in(at(11)), None, "nothing was printed");
        // It stays so: printed once.
        assert!(!game.look(true, at(15)));
        assert!(game.look(true, at(20)));
        assert!(!game.look(true, at(25)));
        assert_eq!(
            game.ended_in(at(27)),
            Some((Duration::from_secs(17), false)),
            "the five seconds Windows waited count"
        );
        // It moved again: only an end right after is this standstill's.
        assert!(!game.look(false, at(30)));
        assert!(!game.look(false, at(35)));
        assert_eq!(game.ended_in(at(40)), Some((Duration::from_secs(20), true)));
        assert_eq!(game.ended_in(at(61)), None);
    }

    #[test]
    fn a_game_that_loads_in_long_steps_is_not_printed_over_and_over() {
        let start = Instant::now();
        let mut game = Standstill::default();
        let mut prints = 0;
        for step in 0..30u64 {
            let hung = step % 3 != 2;
            prints += u32::from(game.look(hung, start + LOOK * u32::try_from(step).unwrap()));
        }
        assert_eq!(prints, DUMPS);
    }

    /// By hand: `PROJECTS_TEST_JAVA=<…/bin/java.exe>` of a runtime Mojang ships and
    /// `PROJECTS_TEST_CLASS=<Stand.java>`, whose "Render thread" waits for a lock the thread "holder"
    /// keeps.
    #[tokio::test]
    #[ignore = "needs a Java runtime and a program"]
    async fn a_real_java_that_stands_still_is_read() {
        let java = PathBuf::from(std::env::var("PROJECTS_TEST_JAVA").unwrap());
        let mut game = tokio::process::Command::new(&java)
            .arg(std::env::var("PROJECTS_TEST_CLASS").unwrap())
            .kill_on_drop(true)
            .spawn()
            .unwrap();
        let pid = game.id().unwrap();
        tokio::time::sleep(Duration::from_secs(6)).await;
        let dir = tempfile::tempdir().unwrap();
        let mut watch = Watch::new(pid, &java, dir.path(), SystemTime::now()).unwrap();
        watch.look(true);
        watch.look(true);
        tokio::time::sleep(Duration::from_secs(5)).await;
        game.kill().await.unwrap();
        let freeze = watch.finish().await.expect("the threads were read");
        assert_eq!((freeze.pid, freeze.state.as_str()), (pid, "BLOCKED"));
        assert!(freeze.stack.contains("Stand.main("), "{}", freeze.stack);
        assert!(freeze.owner.contains("Thread.sleep"), "{}", freeze.owner);
    }

    #[tokio::test]
    async fn a_java_without_the_tool_is_not_watched() {
        let dir = tempfile::tempdir().unwrap();
        let java = dir.path().join("javaw.exe");
        assert!(Watch::new(1, &java, dir.path(), SystemTime::now()).is_none());
        let tool = if cfg!(windows) {
            "jstack.exe"
        } else {
            "jstack"
        };
        std::fs::write(dir.path().join(tool), b"").unwrap();
        let watch = Watch::new(1, &java, dir.path(), SystemTime::now()).unwrap();
        assert!(watch.finish().await.is_none());
    }
}
