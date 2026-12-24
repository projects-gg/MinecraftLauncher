package gg.projects.overlay.packs;

import com.google.common.hash.HashCode;
import java.util.ArrayList;
import java.util.List;
import java.util.UUID;
import java.util.function.Predicate;
import net.fabricmc.fabric.api.client.event.lifecycle.v1.ClientTickEvents;
import net.fabricmc.loader.api.FabricLoader;
import net.minecraft.client.Minecraft;
import net.minecraft.client.resources.server.DownloadedPackSource;
import net.minecraft.client.resources.server.PackLoadFeedback;
import net.minecraft.client.resources.server.ServerPackManager;
import org.slf4j.Logger;
import org.slf4j.LoggerFactory;

/**
 * "Hızlı kaynak paketi yükleme" within one connection (FASTPACK-LEAVE). A server that pushes again the pack the game
 * already applied for this connection, unchanged (the same id and SHA-1: a network moving the player to another of its
 * servers, a transfer to a server with the same pack), is answered "applied" at once; the game would otherwise reload
 * every resource for the same bytes. Only when the game's own handling would end the same: the pack is the topmost of
 * the server's packs (the game moves a pushed pack to the top) and the game's resources have it selected now.
 * Everything else stays the game's own: a server's packs go when the player leaves (the reason the launcher no longer
 * installs ResourcePackCached), a changed pack, one without a hash or one under another loads as usual, declined packs
 * stay declined, and joining again loads the pack from the game's download cache. The packs the game loaded with its
 * start for the server it starts into ({@link Preload}) are answered first.
 *
 * <p>A server that replaces its packs takes them all away and pushes them again at once (Paper's
 * {@code Player#setResourcePack}, a pack request that replaces): the game would unload the pack and load it again, for
 * nothing. A pack the server's pop takes while applied is held a moment instead ({@link #popped}): pushed again,
 * unchanged and where it was, it stays and is answered applied; a push of anything else, or {@link #HOLD_TICKS}
 * without one, lets it go as the pop asked. The game's own pop, when the player leaves, is not held.
 *
 * <p>On only while the launcher passes {@code -Dprojects.overlay.fastpacks=on} (its switch and the signed config's
 * {@code features.fastPacks} on, an official pack install) and no mod of the player's keeps server packs itself
 * ({@link #RIVALS}). The game keeps its pack list private: it is read through reflection ({@link PackAccess}), and
 * should it change in a later version the game simply reloads, as without the mod. Render thread only: the game pushes
 * and pops packs there.
 */
public final class SamePack {
    /** The JVM argument's system property: {@code on} while the launcher's switch is on. */
    public static final String PROPERTY = "projects.overlay.fastpacks";

    /** Mods that keep server packs themselves (ResourcePackCached, Server Resourcepack Checker): they decide alone. */
    static final List<String> RIVALS = List.of("rpc", "resourcepackchecker");

    /** Client ticks a pack a server's pop took is held for a push that takes it again (2 seconds). */
    static final int HOLD_TICKS = 40;

    private static final Logger LOG = LoggerFactory.getLogger("Projects Overlay");

    private static Boolean enabled;

    /** The packs a server's pop took while applied, held a moment; the access and the pack manager that hold them. */
    private static final List<Object> popped = new ArrayList<>();
    private static PackAccess poppedWith;
    private static ServerPackManager poppedAt;
    /** Client ticks left before the held packs go. */
    private static int poppedTicks;
    private static boolean ticking;

    private SamePack() {
    }

    /** Whether the launcher switched it on and no rival mod is loaded; decided at the first call. */
    public static boolean enabled() {
        if (enabled == null) {
            enabled = switchedOn(System.getProperty(PROPERTY))
                && RIVALS.stream().noneMatch(FabricLoader.getInstance()::isModLoaded);
        }
        return enabled;
    }

    /** The property as the launcher passes it: on only for {@code on}. */
    static boolean switchedOn(String property) {
        return property != null && property.strip().equalsIgnoreCase("on");
    }

    /**
     * A server pushes pack {@code id} with {@code hash} (null: none, or not a SHA-1) to {@code manager}. When the game
     * holds that very pack applied for this connection, on top, the push is answered accepted, downloaded and applied,
     * and true says the caller drops it. False, with nothing said to the server, in every other case.
     */
    public static boolean answer(ServerPackManager manager, UUID id, HashCode hash) {
        return answer(manager, id, hash, SamePack::selected);
    }

    /** {@link #answer(ServerPackManager, UUID, HashCode)} with what the game's resources have selected told apart. */
    static boolean answer(ServerPackManager manager, UUID id, HashCode hash, Predicate<UUID> selected) {
        if (Preload.answer(manager, id, hash, selected)) {
            taken(id);
            return true;
        }
        PackAccess fields = PackAccess.get();
        if (fields == null || hash == null) {
            letGo();
            return false;
        }
        PackLoadFeedback feedback;
        try {
            if (!alreadyApplied(id, hash, fields.allowed(manager), held(fields, manager, id)) || !selected.test(id)) {
                letGo();
                return false;
            }
            feedback = fields.feedback(manager);
        } catch (ReflectiveOperationException | RuntimeException e) {
            PackAccess.broken(e);
            letGo();
            return false;
        }
        taken(id);
        feedback.reportUpdate(id, PackLoadFeedback.Update.ACCEPTED);
        feedback.reportUpdate(id, PackLoadFeedback.Update.DOWNLOADED);
        feedback.reportFinalResult(id, PackLoadFeedback.FinalResult.APPLIED);
        LOG.info("Server resource pack {} came again unchanged: kept without a reload.", id);
        return true;
    }

    /** One pack the game holds for the server, as {@link #answer} reads it. */
    record Held(UUID id, HashCode hash, boolean removed, boolean accepted, boolean downloaded, boolean active) {
    }

    /**
     * Every pack the game holds for the server, as {@link #answer} reads it: one a server's pop took and that is held
     * counts as gone, but for one of the pushed {@code id} (the push may take it again).
     */
    private static List<Held> held(PackAccess fields, ServerPackManager manager, UUID id) throws IllegalAccessException {
        List<Held> held = new ArrayList<>();
        for (Object pack : fields.list(manager)) {
            UUID packId = fields.id(pack);
            boolean gone = fields.removed(pack) || (isPopped(pack) && !packId.equals(id));
            held.add(new Held(packId, fields.hash(pack), gone, fields.accepted(pack), fields.downloaded(pack),
                fields.active(pack)));
        }
        return held;
    }

    /**
     * Whether a push of {@code id} with {@code hash} asks for a pack the game holds applied for this connection,
     * unchanged and where the push would put it: server packs are allowed, every pack of that id the game still holds is
     * accepted, downloaded, active and of that hash (the game holds one at most: a push replaces the earlier ones), and
     * no pack the game still holds comes after it. A push puts its pack last, and later packs stack above earlier ones,
     * so a pack under another is left to the game, which reloads with it on top.
     */
    static boolean alreadyApplied(UUID id, HashCode hash, boolean allowed, List<Held> held) {
        if (!allowed || hash == null) {
            return false;
        }
        boolean found = false;
        for (Held pack : held) {
            if (pack.removed()) {
                continue;
            }
            if (!pack.id().equals(id)) {
                if (found) {
                    return false;
                }
                continue;
            }
            if (!pack.accepted() || !pack.downloaded() || !pack.active() || !hash.equals(pack.hash())) {
                return false;
            }
            found = true;
        }
        return found;
    }

    /**
     * Whether the game's resources have server pack {@code id} selected now, as the last reload applied it (the game
     * names it {@code server/<serial>/<id>}). After a reload whose recovery failed too, the game still marks its packs
     * active without them: such a pack is loaded again instead.
     */
    static boolean selected(UUID id) {
        String tail = "/" + id;
        for (String pack : Minecraft.getInstance().getResourcePackRepository().getSelectedIds()) {
            if (pack.startsWith("server/") && pack.endsWith(tail)) {
                return true;
            }
        }
        return false;
    }

    // A server's pop: what it takes while applied waits a moment for the same push.

    /**
     * A server's pop is about to run on the game's pack source (render thread): the packs applied now, which the pop
     * may take, or null when none can be held.
     */
    public static List<Object> beforePop(DownloadedPackSource source) {
        ServerPackManager manager = Preload.manager(source);
        return manager == null ? null : beforePop(manager);
    }

    /** {@link #beforePop(DownloadedPackSource)} on {@code manager}. */
    static List<Object> beforePop(ServerPackManager manager) {
        PackAccess fields = PackAccess.get();
        if (fields == null) {
            return null;
        }
        try {
            List<Object> applied = new ArrayList<>();
            for (Object pack : fields.list(manager)) {
                // One that loads as the game joins (Preload) is held as well: the push that follows the pop takes it.
                if (!fields.removed(pack) && fields.accepted(pack) && fields.downloaded(pack)
                    && (fields.active(pack) || Preload.loads(manager, pack)) && fields.hash(pack) != null) {
                    applied.add(pack);
                }
            }
            return applied;
        } catch (ReflectiveOperationException | RuntimeException e) {
            PackAccess.broken(e);
            return null;
        }
    }

    /** The server's pop ran: the packs of {@code applied} it took are held a moment instead of going. */
    public static void popped(DownloadedPackSource source, List<Object> applied) {
        ServerPackManager manager = Preload.manager(source);
        if (manager != null && popped(manager, applied) && !ticking) {
            ticking = true;
            ClientTickEvents.END_CLIENT_TICK.register(client -> ticked());
        }
    }

    /** {@link #popped(DownloadedPackSource, List)} on {@code manager}; true while packs are held. */
    static boolean popped(ServerPackManager manager, List<Object> applied) {
        PackAccess fields = PackAccess.get();
        if (fields == null || applied == null || applied.isEmpty()) {
            return false;
        }
        if (poppedAt != null && poppedAt != manager) {
            letGo();
        }
        int held = 0;
        try {
            for (Object pack : applied) {
                if (fields.removed(pack)) {
                    if (!isPopped(pack)) {
                        popped.add(pack);
                    }
                    fields.keep(pack);
                    held++;
                }
            }
        } catch (ReflectiveOperationException | RuntimeException e) {
            PackAccess.broken(e);
        }
        if (popped.isEmpty()) {
            return false;
        }
        poppedWith = fields;
        poppedAt = manager;
        poppedTicks = HOLD_TICKS;
        if (held > 0) {
            LOG.info("{} server pack(s) the server took away wait a moment, in case it sends them again.", held);
        }
        return true;
    }

    private static boolean isPopped(Object pack) {
        for (Object held : popped) {
            if (held == pack) {
                return true;
            }
        }
        return false;
    }

    /** A push took pack {@code id} again: held, it stays. */
    private static void taken(UUID id) {
        PackAccess fields = poppedWith;
        if (fields == null) {
            return;
        }
        try {
            for (int i = popped.size() - 1; i >= 0; i--) {
                if (id.equals(fields.id(popped.get(i)))) {
                    popped.remove(i);
                }
            }
        } catch (IllegalAccessException | RuntimeException e) {
            PackAccess.broken(e);
            letGo();
            return;
        }
        if (popped.isEmpty()) {
            poppedWith = null;
            poppedAt = null;
        }
    }

    /** The held packs go now, as the server's pop asked: a push asked for something else, or the moment passed. */
    static void letGo() {
        if (popped.isEmpty()) {
            return;
        }
        PackAccess fields = poppedWith;
        ServerPackManager manager = poppedAt;
        List<Object> going = List.copyOf(popped);
        popped.clear();
        poppedWith = null;
        poppedAt = null;
        try {
            int gone = 0;
            for (Object pack : going) {
                if (!fields.removed(pack)) {
                    fields.remove(pack);
                    gone++;
                }
            }
            if (gone > 0) {
                Preload.wentWithPop(manager, going);
                fields.update(manager);
                LOG.info("{} server pack(s) the server took away went: it did not send them again.", gone);
            }
        } catch (ReflectiveOperationException | RuntimeException e) {
            PackAccess.broken(e);
        }
    }

    /** A client tick (render thread): held packs no push took again go once the moment passed. */
    static void ticked() {
        if (!popped.isEmpty() && --poppedTicks <= 0) {
            letGo();
        }
    }

    /** Tests: nothing held from an earlier game. */
    static void forgetPopped() {
        popped.clear();
        poppedWith = null;
        poppedAt = null;
        poppedTicks = 0;
    }
}
