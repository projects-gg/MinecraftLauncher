package gg.projects.overlay.mods;

import java.util.ArrayList;
import java.util.Collection;
import java.util.List;
import java.util.concurrent.CompletableFuture;
import java.util.concurrent.TimeUnit;
import org.slf4j.Logger;
import org.slf4j.LoggerFactory;

/**
 * ReplayMod's packet tables, complete before anything reads them (REPLAY-JOIN).
 *
 * <p>ReplayMod records through its own copy of ViaVersion. In 2.6.28 (26.2, 26.3) that copy's start, the static block of
 * {@code CustomViaManager}, hands each protocol with mapping data to loader threads, which also register the protocol's
 * packets, and does not wait for them. The static block of {@code PacketTypeRegistry}, the next thing to run, walks those
 * same protocols. When a loader is late (a busy or slow computer, a join straight from the start), it reads a table that
 * is still empty and throws "Packet … unexpectedly removed in 1.13": the join ends on the error screen with
 * {@code ExceptionInInitializerError}, and the class stays broken until the game is started again.
 *
 * <p>{@link #settle()} runs at the end of {@code CustomViaManager}'s static block and waits for the loaders there. Every
 * reader has to pass that block, on whatever thread, so none can come too early; nothing is loaded that ReplayMod would
 * not load at that moment anyway.
 */
public final class ReplayTables {
    private static final Logger LOG = LoggerFactory.getLogger("Projects Overlay");
    /** ReplayMod's own copy of ViaVersion's interface. */
    private static final String VIA = "com.replaymod.replaystudio.lib.viaversion.api.";
    /** The loaders need about a second on a busy computer; past this the game goes on as it would have without us. */
    private static final long LONGEST_WAIT_MS = 20_000;

    private ReplayTables() {
    }

    /** Waits until ReplayMod's protocols are registered. Never throws: whatever is missing or fails, nothing happens. */
    public static void settle() {
        settle(ReplayTables.class.getClassLoader(), LONGEST_WAIT_MS);
    }

    static void settle(ClassLoader game, long longestMs) {
        try {
            long from = System.nanoTime();
            List<CompletableFuture<?>> loading = loading(game);
            // One loader always ends with an error of ReplayMod's own, after its packets are registered: done is enough.
            CompletableFuture.allOf(loading.toArray(CompletableFuture[]::new)).handle((done, failed) -> null)
                    .get(longestMs, TimeUnit.MILLISECONDS);
            LOG.debug("ReplayMod's packet tables are complete: {} loaders, waited {} ms", loading.size(),
                    (System.nanoTime() - from) / 1_000_000);
        } catch (InterruptedException stopped) {
            Thread.currentThread().interrupt();
        } catch (VirtualMachineError fatal) {
            throw fatal;
        } catch (Throwable problem) {
            LOG.debug("ReplayMod's packet tables were left alone", problem);
        }
    }

    /** The work ReplayMod's ViaVersion still has, or had, on its loader threads. */
    private static List<CompletableFuture<?>> loading(ClassLoader game) throws ReflectiveOperationException {
        Object manager = Class.forName(VIA + "Via", true, game).getMethod("getManager").invoke(null);
        Object protocols = Class.forName(VIA + "ViaManager", true, game).getMethod("getProtocolManager").invoke(manager);
        Class<?> type = Class.forName(VIA + "protocol.ProtocolManager", true, game);
        List<CompletableFuture<?>> loading = new ArrayList<>();
        for (Object protocol : (Collection<?>) type.getMethod("getProtocols").invoke(protocols)) {
            Object work = type.getMethod("getMappingLoaderFuture", Class.class).invoke(protocols, protocol.getClass());
            if (work instanceof CompletableFuture<?> future) {
                loading.add(future);
            }
        }
        return loading;
    }
}
