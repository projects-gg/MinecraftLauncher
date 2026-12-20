package gg.projects.overlay.freeze;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertThrows;
import static org.junit.jupiter.api.Assertions.assertTrue;

import java.io.IOException;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.concurrent.CountDownLatch;
import java.util.concurrent.atomic.AtomicLong;
import org.junit.jupiter.api.AfterEach;
import org.junit.jupiter.api.BeforeEach;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.Timeout;
import org.junit.jupiter.api.io.TempDir;

/** The watch over a real thread that waits for a lock, with the looks' times made up. */
@Timeout(60)
class FreezeWatchTest {
    @TempDir
    Path gameDir;
    private Path file;
    private final AtomicLong frames = new AtomicLong();
    private final CountDownLatch done = new CountDownLatch(1);
    private Thread game;

    @BeforeEach
    void freeze() throws InterruptedException {
        file = gameDir.resolve(".launcher").resolve("freeze.txt");
        Object lock = new Object();
        CountDownLatch held = new CountDownLatch(1);
        Thread owner = new Thread(() -> holdsTheLock(lock, held));
        game = new Thread(() -> waitsForTheLock(lock));
        owner.setDaemon(true);
        game.setDaemon(true);
        owner.start();
        held.await();
        game.start();
        while (game.getState() != Thread.State.BLOCKED) {
            Thread.sleep(5);
        }
    }

    @AfterEach
    void thaw() {
        done.countDown();
    }

    private void holdsTheLock(Object lock, CountDownLatch held) {
        synchronized (lock) {
            held.countDown();
            try {
                done.await();
            } catch (InterruptedException ended) {
                // The test is over.
            }
        }
    }

    private static void waitsForTheLock(Object lock) {
        synchronized (lock) {
            lock.notifyAll();
        }
    }

    private FreezeWatch watch() {
        return new FreezeWatch(game, frames::get, () -> true, gameDir);
    }

    /** Looks once a second from {@code from} to {@code to}. */
    private static void look(FreezeWatch watch, long from, long to) throws IOException {
        for (long now = from; now <= to; now += 1_000) {
            watch.look(now);
        }
    }

    @Test
    void aFrozenGameLeavesWhatItWaitsForAndWhoHoldsIt() throws IOException {
        FreezeWatch watch = watch();
        look(watch, 0, 4_000);
        assertFalse(Files.exists(file), "nothing before five seconds");
        watch.look(5_000);
        String text = Files.readString(file);
        assertTrue(text.startsWith("Projects freeze report 1\npid: " + ProcessHandle.current().pid() + "\ntime: "), text);
        assertTrue(text.contains("\nblockedMs: 5000\nrecovered: false\ninWorld: true\nheapUsedMb: "), text);
        assertTrue(text.contains("\nheldMs: 0\nSample 1 at "), text);
        int sample = text.indexOf("\nSample 1 at 5000 ms:\nState: BLOCKED\n\tat ");
        int owner = text.indexOf("\nOwner:\n\tat ");
        assertTrue(sample > 0 && owner > sample, text);
        assertTrue(text.substring(sample, owner).contains("FreezeWatchTest.waitsForTheLock("), text);
        assertTrue(text.substring(owner).contains("FreezeWatchTest.holdsTheLock("), text);

        look(watch, 6_000, 30_000);
        text = Files.readString(file);
        assertTrue(text.contains("\nblockedMs: 20000\n"), text);
        assertTrue(text.contains("\nSample 2 at 10000 ms:\n") && text.contains("\nSample 3 at 20000 ms:\n"), text);
        assertFalse(Files.exists(file.resolveSibling("freeze.txt.tmp")));
    }

    @Test
    void aGameThatMovesAgainMarksItsReportAndALaterFreezeReplacesIt() throws IOException {
        FreezeWatch watch = watch();
        look(watch, 0, 9_000);
        frames.incrementAndGet();
        watch.look(10_000);
        String text = Files.readString(file);
        assertTrue(text.contains("\nblockedMs: 10000\nrecovered: true\n"), text);
        assertTrue(text.contains("\nSample 1 at 5000 ms:\n"), text);

        look(watch, 11_000, 18_000);
        text = Files.readString(file);
        assertTrue(text.contains("\nblockedMs: 5000\nrecovered: false\n"), text);
        assertFalse(text.contains("\nSample 2 at "), text);
    }

    @Test
    void aReportThatCannotBeWrittenIsTriedAgainAndThenGivenUp() throws IOException {
        Files.writeString(gameDir.resolve(".launcher"), "a file where the folder should be");
        FreezeWatch watch = watch();
        look(watch, 0, 8_000);
        Files.delete(gameDir.resolve(".launcher"));
        watch.look(9_000);
        assertTrue(Files.readString(file).contains("\nblockedMs: 5000\n"), "written by the next look");

        Files.delete(file);
        Files.delete(gameDir.resolve(".launcher"));
        Files.writeString(gameDir.resolve(".launcher"), "");
        FreezeWatch other = watch();
        look(other, 0, 5_000 + (FreezeWatch.WRITE_TRIES - 2) * 1_000);
        assertThrows(IOException.class, () -> other.look(5_000 + (FreezeWatch.WRITE_TRIES - 1) * 1_000));
    }

    @Test
    void theWatchRemovesAnEarlierGamesReportAndAnyFailureEndsIt() throws Exception {
        Files.createDirectories(file.getParent());
        Files.writeString(file, "Projects freeze report 1\n");
        Thread watch = new Thread(watch());
        watch.start();
        while (Files.exists(file)) {
            Thread.sleep(5);
        }
        watch.interrupt();
        watch.join();

        // Nothing it meets reaches the game: run() ends.
        new FreezeWatch(game, () -> {
            throw new NoSuchMethodError("a later version");
        }, () -> true, gameDir).run();
        assertEquals(Thread.State.BLOCKED, game.getState());
    }
}
