package gg.projects.overlay.gametest;

import java.io.IOException;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.concurrent.locks.LockSupport;
import java.util.regex.Matcher;
import java.util.regex.Pattern;
import net.fabricmc.fabric.api.client.gametest.v1.FabricClientGameTest;
import net.fabricmc.fabric.api.client.gametest.v1.context.ClientGameTestContext;
import net.fabricmc.loader.api.FabricLoader;
import net.minecraft.client.gui.screens.TitleScreen;

/**
 * FREEZE in a real game, on the jar players get: the test holds the game's render thread, as a mod stuck in a loop would,
 * until the watch has written its report (after eight seconds), and lets it go again. While the game stands still the
 * report shows where it is held; once it moves the report says so.
 */
@SuppressWarnings("UnstableApiUsage")
public final class FreezeTest implements FabricClientGameTest {
    /** The render thread is held at most this long, far past the watch's eight seconds. */
    private static final long HOLD_MS = 30_000;
    /** The watch looks once a second: by then it has seen the game move. */
    private static final long MOVED_MS = 10_000;

    @Override
    public void runTest(ClientGameTestContext context) {
        context.waitForScreen(TitleScreen.class);
        Path file = FabricLoader.getInstance().getGameDir().resolve(".launcher").resolve("freeze.txt");
        String held = context.computeOnClient(mc -> holdTheGame(file));
        check(held.startsWith("Projects freeze report 1\npid: " + ProcessHandle.current().pid() + "\n"),
            "a report of this game", held);
        check(held.contains("\nrecovered: false\ninWorld: false\n"), "a game that has not moved again", held);
        Matcher first = Pattern.compile("\nSample 1 at (\\d+) ms:\n").matcher(held);
        check(first.find() && Long.parseLong(first.group(1)) >= 8_000, "a sample after eight seconds", held);
        check(held.contains("\tat knot//net.minecraft.client.Minecraft."), "the game's own frames", held);

        long until = System.nanoTime() + MOVED_MS * 1_000_000;
        String after = held;
        while (!after.contains("\nrecovered: true\n") && System.nanoTime() < until) {
            context.waitTicks(2);
            after = read(file);
        }
        check(after.contains("\nrecovered: true\n"), "the report marked once the game moved", after);
        check(after.contains(FreezeTest.class.getName() + ".holdTheGame("), "what held it, still", after);
    }

    /** Blocks the calling thread until the report names this method, for {@link #HOLD_MS} at most; the report's text. */
    private static String holdTheGame(Path file) {
        long until = System.nanoTime() + HOLD_MS * 1_000_000;
        String text = "";
        while (System.nanoTime() < until && !text.contains(FreezeTest.class.getName() + ".holdTheGame(")) {
            LockSupport.parkNanos(100_000_000);
            text = read(file);
        }
        return text;
    }

    private static String read(Path file) {
        try {
            return Files.readString(file);
        } catch (IOException notThere) {
            return "";
        }
    }

    private static void check(boolean holds, String what, String report) {
        if (!holds) {
            throw new AssertionError("FREEZE: expected " + what + " in: " + report);
        }
    }
}
