package gg.projects.overlay.packs;

import com.google.common.hash.HashCode;
import java.lang.reflect.Constructor;
import java.lang.reflect.Field;
import java.net.URL;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.List;
import java.util.UUID;
import net.minecraft.client.resources.server.PackLoadFeedback;
import net.minecraft.client.resources.server.ServerPackManager;
import org.slf4j.Logger;
import org.slf4j.LoggerFactory;

/**
 * The game's private server pack state ({@code ServerPackManager} and its {@code ServerPackData}), read and changed
 * through reflection: the game keeps it private. Looked up once, at the first use. Null when the game's classes are
 * not the shape this mod knows, or after a read or write failed: every caller then leaves the packs to the game
 * ({@link SamePack}, {@link Preload}). Render thread only, as the game's pack list is.
 */
final class PackAccess {
    private static final Logger LOG = LoggerFactory.getLogger("Projects Overlay");

    private static PackAccess shared;
    private static boolean lookedUp;

    private final Field packs;
    private final Field feedback;
    private final Field prompt;
    private final Field update;
    private final Constructor<?> create;
    private final Field id;
    private final Field hash;
    private final Field path;
    private final Field removal;
    private final Field download;
    private final Field activation;
    private final Field accepted;
    private final Object serverRemoved;
    private final Object done;
    private final Object inactive;
    private final Object pending;
    private final Object active;

    private PackAccess(Class<?> manager, Class<?> data) throws ReflectiveOperationException {
        packs = open(manager, "packs");
        feedback = open(manager, "packLoadFeedback");
        prompt = open(manager, "packPromptStatus");
        update = open(manager, "updateRequest");
        create = data.getDeclaredConstructor(UUID.class, URL.class, HashCode.class);
        create.setAccessible(true);
        id = open(data, "id");
        hash = open(data, "hash");
        path = open(data, "path");
        removal = open(data, "removalReason");
        download = open(data, "downloadStatus");
        activation = open(data, "activationStatus");
        accepted = open(data, "promptAccepted");
        serverRemoved = constant(removal, "SERVER_REMOVED");
        done = constant(download, "DONE");
        inactive = constant(activation, "INACTIVE");
        pending = constant(activation, "PENDING");
        active = constant(activation, "ACTIVE");
    }

    /** The game's pack state, looked up at the first call; null when it is not the shape this mod knows. */
    static synchronized PackAccess get() {
        if (!lookedUp) {
            lookedUp = true;
            shared = lookUp();
        }
        return shared;
    }

    /** A read or write failed after the lookup: the game's packs are left to it from now on. */
    static synchronized void broken(Exception e) {
        if (shared != null) {
            LOG.warn("A server's pack list could not be read; its packs load as usual.", e);
        }
        shared = null;
        lookedUp = true;
    }

    private static PackAccess lookUp() {
        try {
            Class<?> manager = ServerPackManager.class;
            Class<?> data = Class.forName(manager.getName() + "$ServerPackData", false, manager.getClassLoader());
            return new PackAccess(manager, data);
        } catch (ReflectiveOperationException | RuntimeException e) {
            LOG.warn("The game's server pack list is not the one this mod knows; a server's packs load as usual.", e);
            return null;
        }
    }

    private static Field open(Class<?> owner, String name) throws NoSuchFieldException {
        Field field = owner.getDeclaredField(name);
        field.setAccessible(true);
        return field;
    }

    @SuppressWarnings({"unchecked", "rawtypes"})
    private static Object constant(Field field, String name) {
        return Enum.valueOf((Class) field.getType(), name);
    }

    /** Whether the game takes the server's packs without asking (the player said yes, or the server list does). */
    boolean allowed(ServerPackManager manager) throws IllegalAccessException {
        return prompt.get(manager) == ServerPackManager.PackPromptStatus.ALLOWED;
    }

    /** What the game tells the server about its packs. */
    PackLoadFeedback feedback(ServerPackManager manager) throws IllegalAccessException {
        return (PackLoadFeedback) feedback.get(manager);
    }

    /** The game's own list of the server's packs, in the order they were pushed: changing it changes the game's. */
    @SuppressWarnings("unchecked")
    List<Object> list(ServerPackManager manager) throws IllegalAccessException {
        return (List<Object>) packs.get(manager);
    }

    /** Every pack the game holds for the server, as {@link SamePack} reads it. */
    List<SamePack.Held> held(ServerPackManager manager) throws IllegalAccessException {
        List<SamePack.Held> held = new ArrayList<>();
        for (Object pack : list(manager)) {
            held.add(new SamePack.Held(id(pack), hash(pack), removed(pack), accepted(pack), downloaded(pack), active(pack)));
        }
        return held;
    }

    /**
     * A pack as the game holds one the server pushed, the player accepted and the game downloaded to {@code file}, its
     * reload pending: not in the game's list yet.
     */
    Object ready(UUID packId, HashCode sha1, Path file) throws ReflectiveOperationException {
        Object pack;
        try {
            pack = create.newInstance(packId, file.toUri().toURL(), sha1);
        } catch (java.net.MalformedURLException e) {
            throw new IllegalArgumentException("No address for " + file, e);
        }
        path.set(pack, file);
        download.set(pack, done);
        accepted.setBoolean(pack, true);
        activation.set(pack, pending);
        return pack;
    }

    UUID id(Object pack) throws IllegalAccessException {
        return (UUID) id.get(pack);
    }

    HashCode hash(Object pack) throws IllegalAccessException {
        return (HashCode) hash.get(pack);
    }

    Path path(Object pack) throws IllegalAccessException {
        return (Path) path.get(pack);
    }

    boolean removed(Object pack) throws IllegalAccessException {
        return removal.get(pack) != null;
    }

    boolean accepted(Object pack) throws IllegalAccessException {
        return accepted.getBoolean(pack);
    }

    boolean downloaded(Object pack) throws IllegalAccessException {
        return download.get(pack) == done;
    }

    boolean pending(Object pack) throws IllegalAccessException {
        return activation.get(pack) == pending;
    }

    boolean active(Object pack) throws IllegalAccessException {
        return activation.get(pack) == active;
    }

    /** A pending pack's reload applied it. */
    void activate(Object pack) throws IllegalAccessException {
        if (pending(pack)) {
            activation.set(pack, active);
        }
    }

    /** A pending pack's reload ended without it; {@code drop}: it goes, with nothing said to a server. */
    void deactivate(Object pack, boolean drop) throws IllegalAccessException {
        if (pending(pack)) {
            activation.set(pack, inactive);
        }
        if (drop) {
            remove(pack);
        }
    }

    /** The pack goes at the game's next look at its list, as a server's pop takes it: nothing is said to the server. */
    void remove(Object pack) throws IllegalAccessException {
        if (removal.get(pack) == null) {
            removal.set(pack, serverRemoved);
        }
    }

    /** The game looks at its list again, on the render thread, and reloads if what it shows has to change. */
    void update(ServerPackManager manager) throws IllegalAccessException {
        ((Runnable) update.get(manager)).run();
    }
}
