package gg.projects.overlay.freeze;

import gg.projects.overlay.bridge.BridgeConfig;
import gg.projects.overlay.connect.WorldResume;
import gg.projects.overlay.tweaks.ClientTweaks;
import java.io.IOException;
import java.lang.management.GarbageCollectorMXBean;
import java.lang.management.ManagementFactory;
import java.lang.management.ThreadInfo;
import java.nio.charset.StandardCharsets;
import java.nio.file.AtomicMoveNotSupportedException;
import java.nio.file.Files;
import java.nio.file.Path;
import java.nio.file.StandardCopyOption;
import java.util.ArrayList;
import java.util.List;
import java.util.Map;
import java.util.function.BooleanSupplier;
import java.util.function.LongSupplier;
import net.fabricmc.fabric.api.client.event.lifecycle.v1.ClientTickEvents;
import net.fabricmc.loader.api.FabricLoader;
import net.minecraft.client.Minecraft;
import org.slf4j.Logger;
import org.slf4j.LoggerFactory;

/**
 * Says what a frozen game was doing (FREEZE). When Windows closes a game that no longer answers, the game leaves nothing
 * behind: no crash report, no last line in its log. This daemon thread looks once a second whether the render thread still
 * gets anywhere (the frames and ticks it began), and once it has stood still for 5, 10 and 20 seconds writes what it is
 * doing into {@code .launcher/freeze.txt} in the game's folder ({@link FreezeReport}). A game that moves again marks the
 * file as recovered: a long load, a reload and a world opening hold the render thread too, and only a freeze the game
 * never came back from is one to explain. The launcher reads the file when the game ended that way.
 *
 * <p>It runs in games Projects Launcher started, whatever of the overlay is on, from the client's start (a freeze while the
 * game loads counts as well). The render thread only adds to two counters; looking, reading stacks and writing happen
 * here. Whatever fails here ends the watch and nothing else.
 */
public final class FreezeWatch implements Runnable {
    static final String FOLDER = ".launcher";
    static final String FILE = "freeze.txt";
    private static final Logger LOG = LoggerFactory.getLogger("Projects Overlay");
    private static final long LOOK_EVERY_MS = 1_000;
    /** A report that cannot be written (a virus scanner holds the file) gets this many looks. */
    static final int WRITE_TRIES = 5;
    private static final StackTraceElement[] NO_FRAMES = {};

    /** Ticks the game began, counted on the render thread: frames alone would miss a game version that moved their hook. */
    private static volatile long ticks;

    private final Thread game;
    private final LongSupplier progress;
    private final BooleanSupplier inWorld;
    private final Path file;
    private final Standstill standstill = new Standstill();
    private final List<FreezeReport.Sample> samples = new ArrayList<>();
    private List<GarbageCollectorMXBean> collectors;
    /** The report still to be written, or null. */
    private String unwritten;
    private int failed;

    /** Watches {@code game}, which works while {@code progress} grows, for the game of {@code gameDir}. */
    FreezeWatch(Thread game, LongSupplier progress, BooleanSupplier inWorld, Path gameDir) {
        this.game = game;
        this.progress = progress;
        this.inWorld = inWorld;
        this.file = gameDir.resolve(FOLDER).resolve(FILE);
    }

    /**
     * Starts the watch over the calling thread, the game's render thread, in a game Projects Launcher started. Never
     * throws: without the watch the game goes on, only a freeze stays unexplained.
     */
    public static void start() {
        try {
            if (System.getProperty(BridgeConfig.PORT_PROPERTY) == null
                && System.getProperty(ClientTweaks.PROPERTY) == null) {
                return;
            }
            ClientTickEvents.START_CLIENT_TICK.register(mc -> ticks++);
            Thread watch = new Thread(new FreezeWatch(Thread.currentThread(), () -> WorldResume.frames() + ticks,
                FreezeWatch::worldOpen, FabricLoader.getInstance().getGameDir()), "Projects freeze watch");
            watch.setDaemon(true);
            watch.start();
        } catch (Throwable problem) {
            LOG.warn("The freeze watch did not start; the game goes on without it", problem);
        }
    }

    private static boolean worldOpen() {
        Minecraft mc = Minecraft.getInstance();
        return mc != null && mc.level != null;
    }

    @Override
    public void run() {
        try {
            forget();
            while (true) {
                look(System.nanoTime() / 1_000_000);
                Thread.sleep(LOOK_EVERY_MS);
            }
        } catch (InterruptedException ended) {
            // Asked to stop.
        } catch (Throwable problem) {
            LOG.warn("The freeze watch stopped; the game goes on without it", problem);
        }
    }

    /** Removes an earlier game's report. One that stays (held by another program) names that game and is never believed. */
    private void forget() {
        try {
            Files.deleteIfExists(file);
        } catch (IOException ignored) {
            // The next report replaces it.
        }
    }

    /** One look at {@code now} (milliseconds, any origin). Throws once a report could not be written in all its tries. */
    void look(long now) throws IOException {
        switch (standstill.look(now, progress.getAsLong(), pausesMs())) {
            case SAMPLE -> {
                samples.add(sample());
                unwritten = report(false);
            }
            case MOVED -> {
                unwritten = report(true);
                samples.clear();
            }
            case NONE -> {
            }
        }
        if (unwritten == null) {
            return;
        }
        try {
            write(unwritten);
            unwritten = null;
            failed = 0;
        } catch (IOException problem) {
            if (++failed >= WRITE_TRIES) {
                throw problem;
            }
        }
    }

    /**
     * How long the garbage collectors have held the game so far. The collectors named "Cycles" (ZGC, Shenandoah) count the
     * work they do beside it and are left out.
     */
    private long pausesMs() {
        if (collectors == null) {
            collectors = ManagementFactory.getGarbageCollectorMXBeans().stream()
                .filter(collector -> !collector.getName().endsWith("Cycles")).toList();
        }
        long total = 0;
        for (GarbageCollectorMXBean collector : collectors) {
            total += Math.max(0, collector.getCollectionTime());
        }
        return total;
    }

    private FreezeReport.Sample sample() {
        Thread.State state = game.getState();
        StackTraceElement[] stack = game.getStackTrace();
        return new FreezeReport.Sample(standstill.blockedMs(), state, stack,
            state == Thread.State.RUNNABLE ? NO_FRAMES : owner());
    }

    /** What the thread that holds the lock the game waits for is doing; nothing when no thread holds it. */
    private StackTraceElement[] owner() {
        ThreadInfo waiting = ManagementFactory.getThreadMXBean().getThreadInfo(game.threadId());
        long owner = waiting == null ? -1 : waiting.getLockOwnerId();
        if (owner == -1) {
            return NO_FRAMES;
        }
        for (Map.Entry<Thread, StackTraceElement[]> thread : Thread.getAllStackTraces().entrySet()) {
            if (thread.getKey().threadId() == owner) {
                return thread.getValue();
            }
        }
        return NO_FRAMES;
    }

    private String report(boolean recovered) {
        Runtime memory = Runtime.getRuntime();
        return FreezeReport.text(new FreezeReport.Facts(ProcessHandle.current().pid(), System.currentTimeMillis(),
            standstill.blockedMs(), recovered, inWorld.getAsBoolean(),
            megabytes(memory.totalMemory() - memory.freeMemory()), megabytes(memory.maxMemory()), standstill.gcMs(),
            standstill.heldMs()),
            samples);
    }

    private static long megabytes(long bytes) {
        return bytes / (1024 * 1024);
    }

    private void write(String text) throws IOException {
        Files.createDirectories(file.getParent());
        Path tmp = file.resolveSibling(FILE + ".tmp");
        // Not writeString: a name cut or written in half a character must not cost the report.
        Files.write(tmp, text.getBytes(StandardCharsets.UTF_8));
        try {
            Files.move(tmp, file, StandardCopyOption.REPLACE_EXISTING, StandardCopyOption.ATOMIC_MOVE);
        } catch (AtomicMoveNotSupportedException e) {
            Files.move(tmp, file, StandardCopyOption.REPLACE_EXISTING);
        }
    }
}
