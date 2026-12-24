package gg.projects.overlay.mods;

import static org.junit.jupiter.api.Assertions.assertDoesNotThrow;
import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertInstanceOf;
import static org.junit.jupiter.api.Assertions.assertNull;
import static org.junit.jupiter.api.Assertions.assertTimeoutPreemptively;

import java.io.InputStream;
import java.net.URL;
import java.net.URLClassLoader;
import java.time.Duration;
import java.util.List;
import java.util.concurrent.CountDownLatch;
import java.util.concurrent.TimeUnit;
import org.junit.jupiter.api.BeforeEach;
import org.junit.jupiter.api.Test;

/**
 * The race of a straight join with ReplayMod, made certain: stand-ins with ReplayMod's class names and the same start
 * order (test sources, {@code com.replaymod.replaystudio}), whose loader thread is held back until the test lets it go.
 */
public class ReplayTablesTest {
    private static final String STUDIO = "com.replaymod.replaystudio.";
    private static final long LONG_WAIT = 20_000;

    @BeforeEach
    void fresh() {
        Loaders.hold = new CountDownLatch(1);
        Loaders.reading = new CountDownLatch(1);
        Loaders.fail = false;
        Loaders.atEnd = () -> { };
    }

    @Test
    void withoutTheWaitALateLoaderBreaksTheRegistryForGood() throws Exception {
        ClassLoader game = game();
        Throwable broken = join(game);
        assertInstanceOf(ExceptionInInitializerError.class, broken);
        assertEquals("Packet PlayerPositionRotation unexpectedly removed in 1.13", broken.getCause().getMessage());
        // The next joins of the same game fail too, however long the loaders have been done.
        Loaders.hold.countDown();
        assertInstanceOf(NoClassDefFoundError.class, join(game));
    }

    @Test
    void theRegistryWaitsForALateLoader() throws Exception {
        ClassLoader game = game();
        Loaders.atEnd = () -> ReplayTables.settle(game, LONG_WAIT);
        letGoSoon();
        assertNull(join(game));
    }

    @Test
    void aLoaderEndingWithItsOwnErrorIsDoneToo() throws Exception {
        ClassLoader game = game();
        Loaders.fail = true;
        Loaders.atEnd = () -> ReplayTables.settle(game, LONG_WAIT);
        letGoSoon();
        assertNull(join(game));
    }

    @Test
    void aLoaderThatNeverEndsHoldsTheGameOnlySoLong() throws Exception {
        ClassLoader game = game();
        Loaders.atEnd = () -> ReplayTables.settle(game, 50);
        assertTimeoutPreemptively(Duration.ofSeconds(10),
                () -> assertInstanceOf(ExceptionInInitializerError.class, join(game)));
        Loaders.hold.countDown();
    }

    @Test
    void withoutReplayModOrWithAnotherOneNothingHappens() {
        ClassLoader none = new URLClassLoader(new URL[0], ClassLoader.getPlatformClassLoader());
        assertDoesNotThrow(() -> ReplayTables.settle(none, LONG_WAIT));
        // These stand-ins were never started: their manager is null.
        assertDoesNotThrow(() -> ReplayTables.settle());
        assertEquals(List.of(), OtherMods.mixins(none));
    }

    @Test
    void theFixIsNamedOnlyForAReplayModWhoseLoadersRegisterPackets() {
        ClassLoader here = getClass().getClassLoader();
        assertEquals(List.of("ReplayViaManagerMixin"), OtherMods.mixins(here));
        // The same name over a class without such a loader (2.6.26), and over something that is no class at all.
        assertEquals(List.of(), OtherMods.mixins(answering(here, "java/lang/Object.class")));
        assertEquals(List.of(), OtherMods.mixins(answering(here, "projects-overlay.mods.mixins.json")));
    }

    /** A game whose every class file reads as {@code other}. */
    private static ClassLoader answering(ClassLoader game, String other) {
        return new ClassLoader(null) {
            @Override
            public InputStream getResourceAsStream(String name) {
                return game.getResourceAsStream(other);
            }
        };
    }

    /** What ReplayMod's recorder does first on a join, on its own thread; the error it met. */
    private static Throwable join(ClassLoader game) throws InterruptedException {
        Throwable[] met = new Throwable[1];
        Thread recorder = new Thread(() -> {
            try {
                Class.forName(STUDIO + "protocol.PacketTypeRegistry", true, game);
            } catch (Throwable problem) {
                met[0] = problem;
            }
        }, "recorder");
        recorder.start();
        recorder.join();
        return met[0];
    }

    /** Lets the loader go a moment after the recorder has started it. */
    private static void letGoSoon() {
        Thread.ofPlatform().daemon().start(() -> {
            try {
                Loaders.reading.await(10, TimeUnit.SECONDS);
                Thread.sleep(200);
            } catch (InterruptedException stopped) {
                Thread.currentThread().interrupt();
            }
            Loaders.hold.countDown();
        });
    }

    /** One start of the game: the stand-ins' static blocks run anew in it. */
    private static ClassLoader game() {
        URL here = ReplayTablesTest.class.getProtectionDomain().getCodeSource().getLocation();
        return new URLClassLoader(new URL[] {here}, ReplayTablesTest.class.getClassLoader()) {
            @Override
            protected Class<?> loadClass(String name, boolean resolve) throws ClassNotFoundException {
                if (!name.startsWith(STUDIO)) {
                    return super.loadClass(name, resolve);
                }
                synchronized (getClassLoadingLock(name)) {
                    Class<?> known = findLoadedClass(name);
                    return known != null ? known : findClass(name);
                }
            }
        };
    }

    /** What the test decides about the stand-ins' loader thread. */
    public static final class Loaders {
        public static volatile CountDownLatch hold;
        public static volatile CountDownLatch reading;
        public static volatile boolean fail;
        /** Runs where the overlay's mixin runs: at the end of the manager's static block. */
        public static volatile Runnable atEnd;

        private Loaders() {
        }
    }
}
