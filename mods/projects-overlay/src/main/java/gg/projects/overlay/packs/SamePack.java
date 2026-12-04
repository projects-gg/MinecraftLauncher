package gg.projects.overlay.packs;

import com.google.common.hash.HashCode;
import java.util.List;
import java.util.UUID;
import java.util.function.Predicate;
import net.fabricmc.loader.api.FabricLoader;
import net.minecraft.client.Minecraft;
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
 * <p>On only while the launcher passes {@code -Dprojects.overlay.fastpacks=on} (its switch and the signed config's
 * {@code features.fastPacks} on, an official pack install) and no mod of the player's keeps server packs itself
 * ({@link #RIVALS}). The game keeps its pack list private: it is read through reflection ({@link PackAccess}), and
 * should it change in a later version the game simply reloads, as without the mod. Render thread only: the game pushes
 * packs there.
 */
public final class SamePack {
    /** The JVM argument's system property: {@code on} while the launcher's switch is on. */
    public static final String PROPERTY = "projects.overlay.fastpacks";

    /** Mods that keep server packs themselves (ResourcePackCached, Server Resourcepack Checker): they decide alone. */
    static final List<String> RIVALS = List.of("rpc", "resourcepackchecker");

    private static final Logger LOG = LoggerFactory.getLogger("Projects Overlay");

    private static Boolean enabled;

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
            return true;
        }
        PackAccess fields = PackAccess.get();
        if (fields == null || hash == null) {
            return false;
        }
        PackLoadFeedback feedback;
        try {
            if (!alreadyApplied(id, hash, fields.allowed(manager), fields.held(manager)) || !selected.test(id)) {
                return false;
            }
            feedback = fields.feedback(manager);
        } catch (ReflectiveOperationException | RuntimeException e) {
            PackAccess.broken(e);
            return false;
        }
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
}
