package gg.projects.overlay.gametest;

import java.util.List;
import java.util.Optional;
import java.util.concurrent.CopyOnWriteArrayList;
import net.minecraft.nbt.CompoundTag;
import net.minecraft.nbt.Tag;

/**
 * The custom clicks the test world's server received (DIALOG-WHEEL's test, through {@code ServerClicksMixin}): each
 * click's {@code p} entry, in the order they came. The server's thread writes, the test's reads.
 */
public final class ServerClicks {
    private static final List<String> RECEIVED = new CopyOnWriteArrayList<>();

    private ServerClicks() {
    }

    /** A click the server received: its payload's {@code p}, or "" without one. */
    public static void record(Optional<Tag> payload) {
        RECEIVED.add(payload.filter(CompoundTag.class::isInstance)
            .map(tag -> ((CompoundTag) tag).getStringOr("p", ""))
            .orElse(""));
    }

    /** The clicks so far, oldest first. */
    public static List<String> received() {
        return List.copyOf(RECEIVED);
    }

    public static void clear() {
        RECEIVED.clear();
    }
}
