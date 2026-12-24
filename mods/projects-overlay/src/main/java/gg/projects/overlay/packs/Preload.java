package gg.projects.overlay.packs;

import com.google.common.hash.HashCode;
import com.google.common.hash.Hashing;
import com.google.common.io.MoreFiles;
import gg.projects.overlay.compat.Compat;
import java.io.IOException;
import java.lang.reflect.Field;
import java.lang.reflect.Method;
import java.nio.file.Files;
import java.nio.file.Path;
import java.nio.file.attribute.FileTime;
import java.util.ArrayList;
import java.util.List;
import java.util.UUID;
import java.util.concurrent.CompletableFuture;
import java.util.function.Predicate;
import net.fabricmc.fabric.api.client.event.lifecycle.v1.ClientTickEvents;
import net.fabricmc.fabric.api.client.networking.v1.ClientLoginConnectionEvents;
import net.minecraft.SharedConstants;
import net.minecraft.client.Minecraft;
import net.minecraft.client.Options;
import net.minecraft.client.gui.screens.ConnectScreen;
import net.minecraft.client.main.GameConfig;
import net.minecraft.client.multiplayer.ClientHandshakePacketListenerImpl;
import net.minecraft.client.multiplayer.CommonListenerCookie;
import net.minecraft.client.multiplayer.ServerData;
import net.minecraft.client.multiplayer.ServerList;
import net.minecraft.client.resources.server.DownloadedPackSource;
import net.minecraft.client.resources.server.PackLoadFeedback;
import net.minecraft.client.resources.server.PackReloadConfig;
import net.minecraft.client.resources.server.ServerPackManager;
import net.minecraft.network.Connection;
import org.slf4j.Logger;
import org.slf4j.LoggerFactory;

/**
 * "Sunucuların Kaynak Paketleri Hatırlansın" (PACK-MEMORY), under "Hızlı Kaynak Paketi Yükleme". A game the launcher
 * starts straight into a server (quick play) loads that server's packs with its own first load: the packs the server
 * had the game apply when the player last joined it, in the last 7 days ({@link PackMemory}). When the server then
 * pushes the same packs, unchanged and in the same order, each is answered applied at once, as {@link SamePack} answers
 * a pack pushed again: joining costs no second resource reload. Everything else stays the game's own. A pack the server
 * no longer sends goes once its pushes are over (at the end of the configuration; pushes after the join, a plugin's,
 * after a quiet moment), a changed one loads as usual (one reload, as without the memory), and the packs never stay
 * where the player did not go: not on the title screen, not after a failed or cancelled join, not on another server. A
 * configuration without pushes keeps them, as a network's lobby does: a network that moves the player between its
 * servers takes no pack away (Velocity), so they stay as the packs of a server the player came from would. Leaving the
 * server takes them away as the game takes any server's packs.
 *
 * <p>A player who joins from the menus gets the same without a longer start (PACK-2220): once the game has reached a
 * server whose packs are kept, their files are checked beside the login, and their reload starts as soon as the server
 * let the player in, while its configuration and a network's lobby still run, not when the server gets to push them. A
 * push that comes while they load takes the pack that is loading: accepted and downloaded at once, applied (or failed)
 * when the reload ends, as the game answers a pack it had in its cache. Nothing is loaded for a server that does not
 * answer or refuses the login, and the title screen never gets a server's packs: one that turns the player away later
 * lets them go, and its next join waits for the push; a player who cancels lets them go too.
 *
 * <p>The game's first load is what applies them at the start. The packs go into the game's pack list as packs the
 * server pushed, the player accepted and the game downloaded, with the first load pending as a reload of the game's
 * own kind ({@link StartupReload}). Should it fail, the game recovers without them as it drops a server pack that failed,
 * the memory forgets them, and the player's own packs, which the game's recovery deselects, come back after it.
 *
 * <p>What is remembered: for each connection to a server, the packs applied by its first pushes, once they are over
 * and applied (on a network, the first server the player went to from the lobby; with the launcher's auto-join, that
 * server). That is what the next join is likeliest to push first. A transfer goes on with the connection it left: the
 * game keeps the first server's address and packs through it. Packs the server did not push again are never kept, and a
 * whole visit without a push forgets the server's.
 *
 * <p>On only while the launcher passes {@code -Dprojects.overlay.packmemory=on} (its switch and the fast-pack one on)
 * and {@link SamePack} is on; {@code off} deletes what was kept. The game keeps its pack state private: it is read
 * through reflection ({@link PackAccess}), and should it change in a later version the game simply loads as usual.
 */
public final class Preload {
    /** The JVM argument's system property: {@code on} while the launcher's switch is on, {@code off} to forget. */
    public static final String PROPERTY = "projects.overlay.packmemory";

    /** Client ticks without a push after which pushes after the join are over (2 seconds). */
    static final int SETTLE_TICKS = 40;
    /** Past this, after the server's configuration ended, packs do not start to load for its join any more. */
    static final long LATE_MS = 3000;

    private static final Logger LOG = LoggerFactory.getLogger("Projects Overlay");

    /** Where the packs loaded ahead (with the game's start, or as it joins their server) stand. */
    enum Stage {
        /** In the game's pack list for their load, which has not ended. */
        LOADING,
        /** Applied; the game has not reached their server yet. */
        PROVISIONAL,
        /** The game is joining their server: its pushes are matched against them. */
        CLAIMED,
        /** Nothing to watch: none were applied, or they were taken, dropped or left with the server. */
        DONE
    }

    /** The game's own, made at its start while the memory is on; null otherwise. */
    private static volatile Preload game;

    private final ServerPackManager manager;
    private final PackAccess access;
    private final PackMemory memory;
    private final String version;

    private Stage stage = Stage.DONE;
    /** The server the packs were applied for (as {@link PackMemory#host} writes it). */
    private String host;
    /** Their entries in the game's pack list, in push order. */
    private List<Object> entries = List.of();
    /** How many of them the server pushed again, in order. */
    private int confirmed;
    /** They load as the game joins their server, not with its first load. */
    private boolean atJoin;
    /** The packs to load as the game joins: the server has not let it in, or its list is not empty, yet; null: none. */
    private JoinLoad waiting;
    /** The server that turned the game away after it let it in: its next join waits for the push; null: none. */
    private String refused;
    /** The last login the game began (render thread). */
    private ClientHandshakePacketListenerImpl login;
    private StartupReload reload;
    /** A configuration began before the render thread judged it: for whom (null: no server, a world). */
    private boolean claimPending;
    private String claimHost;

    /** The connection whose packs are remembered (its identity), and its server. */
    private Object connection;
    private String current;
    /** Pushes came that are not over yet: the configuration's, or those after the join. */
    private boolean pushed;
    /** The connection's server pushed a pack. */
    private boolean pushSeen;
    /** The connection's first pushes are over and what they applied is kept. */
    private boolean frozen;
    private boolean freezeOnReload;
    /** A configuration with the server is under way. */
    private boolean configuringNow;
    /** When the connection's last configuration ended (epoch ms); 0: none did, the server has not let the player in. */
    private long configuredAt;
    /** Client ticks left before pushes after the join are over; 0: none under way. */
    private int quiet;

    /** The player's packs from before the game's recovery dropped them, after a first load that failed. */
    private Selection restore;

    Preload(ServerPackManager manager, PackAccess access, PackMemory memory, String version) {
        this.manager = manager;
        this.access = access;
        this.memory = memory;
        this.version = version;
    }

    /** The player's resource packs as the options hold them. */
    private record Selection(List<String> packs, List<String> incompatible) {
    }

    /** The packs kept for the server at {@code key} and their files, checked. */
    record JoinLoad(String key, List<PackMemory.Pack> packs, List<Path> files) {
    }

    /** The property as the launcher passes it: off only for {@code off}. */
    static boolean switchedOff(String property) {
        return property != null && property.strip().equalsIgnoreCase("off");
    }

    /** Tests: the game's one. */
    static void use(Preload preload) {
        game = preload;
    }

    // The game's hooks (mixins and the client tick).

    /**
     * Minecraft's constructor, before its pack repository first looks for packs: with the memory on and the game
     * starting straight into a server whose packs are kept, those packs go in, so the first load applies them.
     */
    public static void atStartup(Minecraft minecraft, GameConfig config) {
        Path file = minecraft.gameDirectory.toPath().resolve(PackMemory.FILE_NAME);
        String property = System.getProperty(PROPERTY);
        if (switchedOff(property)) {
            PackMemory.erase(file);
            return;
        }
        if (!SamePack.switchedOn(property) || !SamePack.enabled()) {
            return;
        }
        PackAccess access = PackAccess.get();
        Source source = Source.get();
        if (access == null || source == null) {
            return;
        }
        DownloadedPackSource packSource = minecraft.getDownloadedPackSource();
        long now = System.currentTimeMillis();
        try {
            Preload preload = new Preload(
                source.manager(packSource), access, PackMemory.read(file, now), SharedConstants.getCurrentVersion().id());
            game = preload;
            ClientTickEvents.END_CLIENT_TICK.register(Preload::tick);
            // Fired once the game has reached a server and begins to log in (its connector thread).
            ClientLoginConnectionEvents.INIT.register(
                (handler, client) -> client.execute(() -> loggingIn(client, handler)));
            String address = address(config.quickPlay);
            if (address != null) {
                preload.start(minecraft, source, packSource, address, now);
            }
        } catch (ReflectiveOperationException | RuntimeException e) {
            LOG.warn("The remembered server packs could not be loaded ahead; the server's packs load as usual.", e);
        }
    }

    /** The server address the game starts straight into, or null. */
    private static String address(GameConfig.QuickPlayData quickPlay) {
        if (quickPlay != null && quickPlay.variant() instanceof GameConfig.QuickPlayMultiplayerData multiplayer
            && multiplayer.isEnabled()) {
            return multiplayer.serverAddress();
        }
        return null;
    }

    /**
     * Puts the kept packs of the server at {@code address} into the game's pack list when they may load ahead: the
     * game's server list takes that server's packs without asking, and each pack's file is in the game's download
     * cache, whole. True when they went in.
     */
    private boolean start(Minecraft minecraft, Source source, DownloadedPackSource packSource, String address, long now)
        throws ReflectiveOperationException {
        String key = PackMemory.host(address);
        PackMemory.Server kept = memory.find(key, version, now).orElse(null);
        if (kept == null) {
            return false;
        }
        ServerList list = new ServerList(minecraft);
        list.load();
        ServerData listed = list.get(address);
        if (listed == null || listed.getResourcePackStatus() != ServerData.ServerPackStatus.ENABLED) {
            LOG.info("The server's packs are not loaded ahead: the server list does not take them without asking.");
            return false;
        }
        Path downloads = minecraft.gameDirectory.toPath().resolve("downloads");
        List<Path> files = new ArrayList<>();
        for (PackMemory.Pack pack : kept.packs()) {
            Path file = downloads.resolve(pack.id().toString()).resolve(pack.sha1().toString());
            if (!whole(file, pack.sha1())) {
                LOG.info("A remembered server pack is no longer in the game's download cache; it loads as usual.");
                memory.forget(key, version);
                save();
                return false;
            }
            files.add(file);
        }
        for (Path file : files) {
            touch(file, now);
        }
        StartupReload pending = install(key, kept.packs(), files);
        if (pending == null) {
            return false;
        }
        try {
            List<?> loaded = source.load(packSource, pending.packsToLoad());
            if (loaded == null) {
                // The game could not read a pack's description: as for a server's pack, none load.
                undo();
                memory.forget(key, version);
                save();
                return false;
            }
            source.prepare(packSource, loaded, pending);
        } catch (ReflectiveOperationException | RuntimeException e) {
            // Out of the game's list again: a pack left pending there would hold back every server pack reload.
            undo();
            throw e;
        }
        LOG.info("{} remembered server pack(s) load with the game's start.", files.size());
        return true;
    }

    /**
     * Marks a cached pack used now, as the game marks one a download finds in its cache: the cache keeps its newest
     * files, and a pack the start uses again and again would otherwise age out of it.
     */
    private static void touch(Path file, long now) {
        try {
            Files.setLastModifiedTime(file, FileTime.fromMillis(now));
        } catch (IOException e) {
            // Only its place in the cache: a pack that ages out downloads again as usual.
        }
    }

    /**
     * The game has reached a server and begins to log in (render thread). When that server's packs are kept and may load
     * ahead, on the same terms as {@link #start} (the player takes its packs without asking, each file is in the game's
     * cache, whole), their files are checked beside the login; they load once the server lets the player in.
     */
    private static void loggingIn(Minecraft minecraft, ClientHandshakePacketListenerImpl login) {
        Preload preload = game;
        if (preload == null) {
            return;
        }
        preload.login = login;
        ServerData data = Login.server(login);
        if (data == null || Source.get() == null) {
            return;
        }
        String key = PackMemory.host(data.ip);
        boolean taken = data.getResourcePackStatus() == ServerData.ServerPackStatus.ENABLED;
        List<PackMemory.Pack> packs = preload.keptForJoin(key, taken, System.currentTimeMillis());
        if (packs.isEmpty()) {
            return;
        }
        Path downloads = minecraft.gameDirectory.toPath().resolve("downloads");
        CompletableFuture.supplyAsync(() -> cached(downloads, packs))
            .thenAcceptAsync(files -> {
                if (preload.login == login) {
                    preload.joinReady(new JoinLoad(key, packs, files));
                }
                preload.loadForJoin(minecraft);
            }, minecraft);
    }

    /** The packs kept for the server at {@code key} that may load as the game joins it now; empty: none. */
    synchronized List<PackMemory.Pack> keptForJoin(String key, boolean takenWithoutAsking, long now) {
        // A connection the game has not left goes on in a transfer: its packs stay as the server it came from had them.
        if (!takenWithoutAsking || connection != null || stage != Stage.DONE || key.equals(refused)) {
            return List.of();
        }
        // Packs the server does not push this time cost a whole reload here; with the game's start, next to nothing.
        return memory.find(key, version, now).filter(PackMemory.Server::steady).map(PackMemory.Server::packs)
            .orElse(List.of());
    }

    /** The files of {@code packs} in the game's download cache, each marked used now; empty when one is not whole. */
    private static List<Path> cached(Path downloads, List<PackMemory.Pack> packs) {
        List<Path> files = new ArrayList<>();
        for (PackMemory.Pack pack : packs) {
            Path file = downloads.resolve(pack.id().toString()).resolve(pack.sha1().toString());
            if (!whole(file, pack.sha1())) {
                return List.of();
            }
            files.add(file);
        }
        long now = System.currentTimeMillis();
        files.forEach(file -> touch(file, now));
        return files;
    }

    /** The kept packs' files were checked: they wait for {@link #loadForJoin}, unless the join is past its first push. */
    synchronized void joinReady(JoinLoad load) {
        if (load.files().isEmpty()) {
            LOG.info("A remembered server pack is no longer in the game's download cache; it loads as usual.");
            memory.forget(load.key(), version);
            save();
        } else if (!pushSeen && stage == Stage.DONE && (current == null || current.equals(load.key()))) {
            waiting = load;
        }
    }

    /**
     * Starts the load that waits for the join, once the server's configuration began (a refused login loads nothing) and
     * the game's pack list is empty: the packs of the server the player just left go first, as in the game. A join that
     * ended or a push that came meanwhile leaves the packs to the game.
     */
    private void loadForJoin(Minecraft minecraft) {
        StartupReload pending;
        try {
            pending = takeWaiting(joining(minecraft), System.currentTimeMillis());
        } catch (ReflectiveOperationException | RuntimeException e) {
            PackAccess.broken(e);
            return;
        }
        if (pending == null) {
            return;
        }
        try {
            Source.get().startReload(minecraft.getDownloadedPackSource(), pending);
            LOG.info("{} remembered server pack(s) load as the game joins their server.", entries.size());
        } catch (ReflectiveOperationException | RuntimeException e) {
            LOG.warn("The remembered server packs could not be loaded ahead; the server's packs load as usual.", e);
            try {
                undo();
            } catch (IllegalAccessException undone) {
                PackAccess.broken(undone);
            }
        }
    }

    /** The packs that wait for the join go into the game's list; their reload, or null when they cannot go in (yet). */
    synchronized StartupReload takeWaiting(boolean connecting, long now) throws ReflectiveOperationException {
        JoinLoad load = waiting;
        if (load == null) {
            return null;
        }
        // Not for a join that ended or went elsewhere, nor for one long over, whose player already plays (a slow disk).
        if (stage != Stage.DONE || (connection == null ? !connecting : !load.key().equals(current))
            || (configuredAt != 0 && now - configuredAt > LATE_MS)) {
            waiting = null;
            return null;
        }
        StartupReload pending = connection == null ? null : install(load.key(), load.packs(), load.files());
        if (pending == null) {
            return null;
        }
        waiting = null;
        atJoin = true;
        // The configuration is judged when they are loaded, or at the server's push.
        claimPending = true;
        claimHost = current;
        return pending;
    }

    /** Whether the game is on its way to a server; another mod's screen may lie over the game's own meanwhile. */
    private boolean joining(Minecraft minecraft) {
        if (Compat.screen(minecraft) instanceof ConnectScreen) {
            return true;
        }
        if (login != null && !login.isAcceptingMessages()) {
            login = null;
        }
        return login != null;
    }

    /** Whether {@code file} is there with SHA-1 {@code sha1}, as the game checks a cached pack before it uses it. */
    @SuppressWarnings("deprecation")
    private static boolean whole(Path file, HashCode sha1) {
        try {
            return Files.isRegularFile(file) && MoreFiles.asByteSource(file).hash(Hashing.sha1()).equals(sha1);
        } catch (IOException e) {
            return false;
        }
    }

    /**
     * The player cancelled the join while the server was still configuring the game (render thread): its connection is
     * closed, and neither its screen nor a world is there to notice. Its packs would stay, on the menus and in the next
     * world, and the next server would count as one this connection moved on to. True once: the caller lets them go.
     */
    synchronized boolean givenUp(boolean connecting, boolean inWorld) {
        if (connecting || inWorld || !(connection instanceof Connection held) || held.isConnected()) {
            return false;
        }
        // The player's doing: the server did not turn the game away.
        configuringNow = false;
        return true;
    }

    /** The client tick, while the memory is on. */
    private static void tick(Minecraft minecraft) {
        Preload preload = game;
        if (preload == null) {
            return;
        }
        preload.confirmFirstLoad(minecraft);
        if (preload.givenUp(preload.joining(minecraft), minecraft.player != null)) {
            // The game itself does not: its cancel button only closes the connection, and nothing tells its packs.
            minecraft.getDownloadedPackSource().cleanupAfterDisconnect();
        }
        preload.idle(minecraft.isGameLoadFinished(), !Compat.overlayShowing(minecraft), preload.joining(minecraft));
        preload.loadForJoin(minecraft);
        preload.ticked(System.currentTimeMillis());
        preload.restoreSelection(minecraft);
    }

    /**
     * A server pushes pack {@code id} with {@code hash} to {@code manager}: true when it is the next of the packs loaded
     * ahead for this server, answered applied (or accepted, while it loads); the caller drops the push.
     */
    static boolean answer(ServerPackManager manager, UUID id, HashCode hash, Predicate<UUID> selected) {
        Preload preload = game;
        if (preload == null || preload.manager != manager) {
            return false;
        }
        if (preload.loadingAtStart()) {
            preload.confirmFirstLoad(Minecraft.getInstance());
        }
        return preload.answerPush(id, hash, selected);
    }

    /** A configuration with a server begins ({@code ClientConfigurationPacketListenerImpl}); any thread. */
    public static void configuring(Connection connection, CommonListenerCookie cookie) {
        Preload preload = game;
        if (preload != null) {
            ServerData data = cookie.serverData();
            preload.configuring(connection, data == null ? null : PackMemory.host(data.ip));
            // The packs that wait for it go in before the server's first push, which the render thread takes after this.
            Minecraft minecraft = Minecraft.getInstance();
            if (minecraft != null) {
                minecraft.execute(() -> preload.loadForJoin(minecraft));
            }
        }
    }

    /** A configuration with a server ends; render thread. */
    public static void configured() {
        Preload preload = game;
        if (preload != null) {
            preload.configurationFinished(System.currentTimeMillis());
        }
    }

    /** A reload of the game's resources ended well ({@code DownloadedPackSource.onReloadSuccess}). */
    public static void reloaded() {
        Preload preload = game;
        if (preload != null) {
            preload.recordApplied(System.currentTimeMillis());
        }
    }

    /** The game takes every server pack away: the player left ({@code DownloadedPackSource.cleanupAfterDisconnect}). */
    public static void left() {
        Preload preload = game;
        if (preload != null) {
            preload.disconnected();
        }
    }

    /**
     * The game's resources failed to load and it is about to deselect the player's packs to recover. When that is
     * its first load, with packs from the start in it, the player's packs come back once the game has recovered.
     */
    public static void loadFailed(Minecraft minecraft) {
        Preload preload = game;
        if (preload != null) {
            preload.keepSelection(minecraft.options);
        }
    }

    /** The game's server pack manager in {@code source}; null when the mod cannot read it. */
    static ServerPackManager manager(DownloadedPackSource source) {
        Source fields = Source.get();
        try {
            return fields == null ? null : fields.manager(source);
        } catch (IllegalAccessException | RuntimeException e) {
            return null;
        }
    }

    // What the hooks do, on the game's pack list.

    /**
     * Puts {@code packs} of the server at {@code key} (their files {@code files}) at the end of the game's pack list,
     * ready and pending, and returns the reload that applies them; null when the game holds packs already.
     */
    synchronized StartupReload install(String key, List<PackMemory.Pack> packs, List<Path> files)
        throws ReflectiveOperationException {
        List<Object> list = access.list(manager);
        if (!list.isEmpty()) {
            return null;
        }
        List<Object> made = new ArrayList<>();
        for (int i = 0; i < packs.size(); i++) {
            made.add(access.ready(packs.get(i).id(), packs.get(i).sha1(), files.get(i)));
        }
        list.addAll(made);
        host = key;
        entries = List.copyOf(made);
        confirmed = 0;
        atJoin = false;
        stage = Stage.LOADING;
        reload = new StartupReload();
        return reload;
    }

    /** Takes the packs out of the game's list again before anything loaded them. */
    private synchronized void undo() throws IllegalAccessException {
        access.list(manager).removeIf(pack -> entries.stream().anyMatch(entry -> entry == pack));
        entries = List.of();
        stage = Stage.DONE;
    }

    private synchronized boolean loadingAtStart() {
        return stage == Stage.LOADING && !atJoin;
    }

    /** Whether {@code pack} of {@code manager}'s list loads now as the game joins: a pop holds it as an applied one. */
    static boolean loads(ServerPackManager manager, Object pack) {
        Preload preload = game;
        return preload != null && preload.manager == manager && preload.loadsForJoin(pack);
    }

    private synchronized boolean loadsForJoin(Object pack) {
        return stage == Stage.LOADING && atJoin && entries.stream().anyMatch(entry -> entry == pack);
    }

    /** A server's pop took {@code packs} and it pushed none of them again: they went (see {@link SamePack#letGo}). */
    static void wentWithPop(ServerPackManager manager, List<Object> packs) {
        Preload preload = game;
        if (preload != null && preload.manager == manager) {
            preload.takenAway(packs);
        }
    }

    private synchronized void takenAway(List<Object> packs) {
        if (!atJoin || stage == Stage.DONE || packs.stream().noneMatch(pack -> entries.stream().anyMatch(entry -> entry == pack))) {
            return;
        }
        if (confirmed == 0) {
            memory.waitForPush(host, version);
            save();
        }
        // With one of them gone the others are watched no more: what the server has not pushed goes with it.
        dropFrom(confirmed, "their server took one away");
    }

    synchronized Stage stage() {
        return stage;
    }

    /**
     * The game's first load ended well: the game tells server packs nothing then (it does after every later reload),
     * so the reload pending for the packs, ours, is told here.
     */
    private void confirmFirstLoad(Minecraft minecraft) {
        StartupReload pendingReload;
        synchronized (this) {
            if (stage != Stage.LOADING || atJoin || minecraft == null || !minecraft.isGameLoadFinished()) {
                return;
            }
            pendingReload = reload;
        }
        DownloadedPackSource packSource = minecraft.getDownloadedPackSource();
        Source source = Source.get();
        try {
            if (source != null && source.pending(packSource) == pendingReload) {
                packSource.onReloadSuccess();
                return;
            }
        } catch (ReflectiveOperationException | RuntimeException e) {
            LOG.warn("The game's pack source could not be read.", e);
        }
        // Not ours pending any more, though nothing told us: they go, as the game would drop them.
        synchronized (this) {
            if (stage == Stage.LOADING) {
                try {
                    for (Object entry : entries) {
                        access.activate(entry);
                    }
                } catch (ReflectiveOperationException e) {
                    PackAccess.broken(e);
                }
                dropFrom(0, "the game's first load did not report them");
            }
        }
    }

    /** The render thread looks at the game: packs from the start with no join to their server under way go. */
    synchronized void idle(boolean loaded, boolean noOverlay, boolean connecting) {
        settleClaim();
        if (stage == Stage.PROVISIONAL && loaded && noOverlay && !connecting) {
            dropFrom(0, "the game is not joining their server");
        }
    }

    /**
     * A configuration began: its connection and the server it talks to (null: none, a world). A new connection while
     * the last one was not left (the game took no pack away) is a transfer: it goes on with that connection's record.
     */
    synchronized void configuring(Object connection, String server) {
        if (this.connection != connection) {
            boolean transfer = this.connection != null;
            this.connection = connection;
            if (!transfer) {
                current = server;
                frozen = false;
                freezeOnReload = false;
                pushSeen = false;
                configuredAt = 0;
            }
        }
        configuringNow = true;
        // Pushes after the last join that were not over yet: this configuration's are matched next.
        pushed = false;
        quiet = 0;
        if (stage == Stage.LOADING || stage == Stage.PROVISIONAL) {
            claimPending = true;
            claimHost = server;
        }
    }

    /** On the render thread: a configuration that began while the packs waited is judged. */
    private void settleClaim() {
        if (!claimPending || stage != Stage.PROVISIONAL) {
            return;
        }
        claimPending = false;
        if (host.equals(claimHost)) {
            stage = Stage.CLAIMED;
        } else {
            dropFrom(0, "the game joined another server");
        }
    }

    /** See {@link #answer(ServerPackManager, UUID, HashCode, Predicate)}. */
    synchronized boolean answerPush(UUID id, HashCode hash, Predicate<UUID> selected) {
        settleClaim();
        pushed = true;
        pushSeen = true;
        waiting = null;
        if (!configuringNow) {
            // After the join (a plugin's push on joining): the pushes are over after a quiet moment.
            quiet = SETTLE_TICKS;
        }
        if (stage == Stage.PROVISIONAL) {
            // A push with no configuration seen for it: the server it comes from is not known to be theirs.
            dropFrom(0, "a server pushed packs before their server was reached");
            return false;
        }
        if (stage == Stage.LOADING && atJoin) {
            return answerLoading(id, hash);
        }
        if (stage != Stage.CLAIMED || confirmed >= entries.size()) {
            return false;
        }
        try {
            Object expected = entries.get(confirmed);
            if (hash != null && id.equals(access.id(expected)) && hash.equals(access.hash(expected))
                && ready(expected) && onlyRestAbove(confirmed) && access.allowed(manager) && selected.test(id)) {
                PackLoadFeedback feedback = access.feedback(manager);
                confirmed++;
                if (confirmed == entries.size()) {
                    stage = Stage.DONE;
                }
                feedback.reportUpdate(id, PackLoadFeedback.Update.ACCEPTED);
                feedback.reportUpdate(id, PackLoadFeedback.Update.DOWNLOADED);
                feedback.reportFinalResult(id, PackLoadFeedback.FinalResult.APPLIED);
                LOG.info("Server resource pack {} was loaded with the game's start: applied without a reload.", id);
                return true;
            }
        } catch (ReflectiveOperationException | RuntimeException e) {
            PackAccess.broken(e);
        }
        // The server asks for something else: what it has not pushed again goes, its push loads as usual.
        dropFrom(confirmed, "the server sent other packs");
        return false;
    }

    /**
     * A push while the packs load for the join: the next of them, unchanged, is the pack the game loads already. It is
     * answered accepted and downloaded, as a pack found in the game's cache, and applied when the reload ends.
     */
    private boolean answerLoading(UUID id, HashCode hash) {
        boolean theirs = claimPending && host.equals(claimHost);
        try {
            if (theirs && confirmed < entries.size()) {
                Object expected = entries.get(confirmed);
                if (hash != null && id.equals(access.id(expected)) && hash.equals(access.hash(expected))
                    && !access.removed(expected) && access.pending(expected) && onlyRestAbove(confirmed)
                    && access.allowed(manager)) {
                    PackLoadFeedback feedback = access.feedback(manager);
                    confirmed++;
                    feedback.reportUpdate(id, PackLoadFeedback.Update.ACCEPTED);
                    feedback.reportUpdate(id, PackLoadFeedback.Update.DOWNLOADED);
                    LOG.info("Server resource pack {} is loading already: the server gets its answer when it is done.", id);
                    return true;
                }
            }
        } catch (ReflectiveOperationException | RuntimeException e) {
            PackAccess.broken(e);
        }
        // They go with the next reload, which starts when this one ends and has what the server asks for in it.
        dropFrom(confirmed, theirs ? "the server sent other packs" : "the game joined another server");
        return false;
    }

    /** What the reload did with the packs the server pushed while they loaded: told to it, as the game would. */
    private void answerAdopted(PackLoadFeedback.FinalResult result) throws IllegalAccessException {
        if (!atJoin) {
            return;
        }
        PackLoadFeedback feedback = access.feedback(manager);
        for (int i = 0; i < confirmed; i++) {
            Object entry = entries.get(i);
            // A pack the server took back meanwhile gets no answer, as in the game.
            if (!access.removed(entry)) {
                feedback.reportFinalResult(access.id(entry), result);
            }
        }
    }

    private boolean ready(Object pack) throws IllegalAccessException {
        return !access.removed(pack) && access.accepted(pack) && access.downloaded(pack) && access.active(pack);
    }

    /** Whether the packs the game still holds after packs[index] are exactly the start's packs after it, in order. */
    private boolean onlyRestAbove(int index) throws IllegalAccessException {
        List<Object> list = access.list(manager);
        int at = -1;
        for (int i = 0; i < list.size(); i++) {
            if (list.get(i) == entries.get(index)) {
                at = i;
                break;
            }
        }
        if (at < 0) {
            return false;
        }
        int next = index + 1;
        for (int i = at + 1; i < list.size(); i++) {
            Object pack = list.get(i);
            if (access.removed(pack)) {
                continue;
            }
            if (next >= entries.size() || pack != entries.get(next)) {
                return false;
            }
            next++;
        }
        return next == entries.size();
    }

    /** A configuration ended: its pushes, if any, are over. One without pushes keeps the packs from the start. */
    synchronized void configurationFinished(long now) {
        settleClaim();
        configuringNow = false;
        configuredAt = now;
        if (current != null && current.equals(refused)) {
            refused = null;
        }
        if (pushed) {
            pushesEnded(now);
        }
    }

    /** A client tick (render thread): pushes after the join are over once a quiet moment passed. */
    synchronized void ticked(long now) {
        if (quiet > 0 && --quiet == 0 && pushed && !configuringNow) {
            pushesEnded(now);
        }
    }

    /**
     * A server's pushes are over: the packs from the start it did not push again go and, as the connection's first
     * pushes, what they applied is kept, now or after the reload they wait for.
     */
    private void pushesEnded(long now) {
        pushed = false;
        quiet = 0;
        if (stage == Stage.CLAIMED || (stage == Stage.LOADING && atJoin)) {
            dropFrom(confirmed, "their server did not send them again");
        }
        if (current != null && !frozen) {
            if (settled()) {
                keepApplied(now);
                frozen = true;
            } else {
                freezeOnReload = true;
            }
        }
    }

    /** A reload ended well: what the connection's first pushes applied is kept once nothing of theirs waits. */
    synchronized void recordApplied(long now) {
        if (current == null || frozen || !freezeOnReload || !settled()) {
            return;
        }
        keepApplied(now);
        frozen = true;
        freezeOnReload = false;
    }

    /** Keeps the packs the game shows for the server now, if any: none keep what was kept. */
    private void keepApplied(long now) {
        try {
            List<PackMemory.Pack> applied = new ArrayList<>();
            for (Object pack : access.list(manager)) {
                if (!ready(pack)) {
                    continue;
                }
                HashCode sha1 = access.hash(pack);
                if (sha1 == null) {
                    // A pack without a SHA-1 cannot be checked at the next start: the server's packs load as usual.
                    memory.forget(current, version);
                    save();
                    return;
                }
                applied.add(new PackMemory.Pack(access.id(pack), sha1));
            }
            if (!applied.isEmpty()) {
                memory.remember(current, version, applied, now);
                save();
            }
        } catch (ReflectiveOperationException | RuntimeException e) {
            PackAccess.broken(e);
        }
    }

    /** Whether no pack the game holds for the server waits for its download or reload. */
    private boolean settled() {
        try {
            for (Object pack : access.list(manager)) {
                if (!access.removed(pack) && access.accepted(pack) && !(access.downloaded(pack) && access.active(pack))) {
                    return false;
                }
            }
            return true;
        } catch (IllegalAccessException e) {
            return false;
        }
    }

    /** The player left: the game takes every server pack away now, the start's ones with them. */
    synchronized void disconnected() {
        settleClaim();
        if (stage == Stage.CLAIMED && confirmed == 0 && !pushSeen && configuredAt != 0) {
            // A whole visit without a push: the server sends no packs any more, or the player only saw the lobby.
            memory.forget(host, version);
            save();
        }
        if (stage == Stage.PROVISIONAL || stage == Stage.CLAIMED || (stage == Stage.LOADING && atJoin)) {
            stage = Stage.DONE;
        }
        if (configuringNow && atJoin && host.equals(current)) {
            refused = current;
        }
        waiting = null;
        pushSeen = false;
        configuredAt = 0;
        connection = null;
        current = null;
        pushed = false;
        configuringNow = false;
        quiet = 0;
        frozen = false;
        freezeOnReload = false;
        claimPending = false;
        claimHost = null;
    }

    /** Marks packs[from..] gone (nothing said to a server); the game reloads without them. Ends the watch. */
    private void dropFrom(int from, String why) {
        stage = Stage.DONE;
        int dropped = 0;
        try {
            for (int i = from; i < entries.size(); i++) {
                if (!access.removed(entries.get(i))) {
                    access.remove(entries.get(i));
                    dropped++;
                }
            }
            if (dropped > 0) {
                access.update(manager);
                LOG.info("{} server pack(s) loaded ahead went: {}.", dropped, why);
            }
        } catch (ReflectiveOperationException | RuntimeException e) {
            PackAccess.broken(e);
        }
    }

    private void keepSelection(Options options) {
        synchronized (this) {
            if (stage != Stage.LOADING || restore != null) {
                return;
            }
            restore = new Selection(List.copyOf(options.resourcePacks), List.copyOf(options.incompatibleResourcePacks));
        }
    }

    /** After the game recovered from a first load that failed: the player's packs are selected again. */
    private void restoreSelection(Minecraft minecraft) {
        Selection selection;
        synchronized (this) {
            selection = restore;
            if (selection == null || !minecraft.isGameLoadFinished() || Compat.overlayShowing(minecraft)) {
                return;
            }
            restore = null;
        }
        Options options = minecraft.options;
        if (options.resourcePacks.equals(selection.packs())
            && options.incompatibleResourcePacks.equals(selection.incompatible())) {
            return;
        }
        options.resourcePacks.clear();
        options.resourcePacks.addAll(selection.packs());
        options.incompatibleResourcePacks.clear();
        options.incompatibleResourcePacks.addAll(selection.incompatible());
        options.loadSelectedResourcePacks(minecraft.getResourcePackRepository());
        options.save();
        minecraft.reloadResourcePacks();
        LOG.info("The player's resource packs are selected again after a load with remembered server packs failed.");
    }

    private void save() {
        try {
            memory.write();
        } catch (IOException e) {
            LOG.warn("The remembered server packs could not be written.", e);
        }
    }

    /**
     * The reload of the packs loaded ahead, in the game's pack list's terms: theirs pending until it ends. With the
     * game's start it is the game's first load: its success comes from {@link #confirmFirstLoad} or, should the game
     * reload again before, from the game. As the game joins it is a reload like any server pack's, and the game reports
     * it. Its failure always comes from the game (DownloadedPackSource.onRecovery, before the game recovers without
     * them).
     */
    final class StartupReload implements PackReloadConfig.Callbacks {
        private boolean failed;

        @Override
        public void onSuccess() {
            synchronized (Preload.this) {
                try {
                    if (!failed) {
                        for (Object entry : entries) {
                            access.activate(entry);
                        }
                        answerAdopted(PackLoadFeedback.FinalResult.APPLIED);
                    }
                    if (stage == Stage.LOADING) {
                        stage = confirmed == 0 ? Stage.PROVISIONAL
                            : confirmed < entries.size() ? Stage.CLAIMED : Stage.DONE;
                        claimPending = claimPending && confirmed == 0;
                        // Before the game looks at its list: packs that go do so in the one reload it may need next.
                        settleClaim();
                    }
                    access.update(manager);
                } catch (ReflectiveOperationException e) {
                    PackAccess.broken(e);
                }
            }
        }

        @Override
        public void onFailure(boolean isRecovery) {
            synchronized (Preload.this) {
                try {
                    if (!isRecovery && !failed) {
                        answerAdopted(PackLoadFeedback.FinalResult.ACTIVATION_FAILED);
                    }
                    for (Object entry : entries) {
                        access.deactivate(entry, !isRecovery);
                    }
                    if (!isRecovery && !failed) {
                        failed = true;
                        stage = Stage.DONE;
                        memory.forget(host, version);
                        save();
                        LOG.warn("A load with remembered server packs in it failed; they are forgotten.");
                    }
                    if (!isRecovery) {
                        access.update(manager);
                    }
                } catch (ReflectiveOperationException e) {
                    PackAccess.broken(e);
                }
            }
        }

        @Override
        public List<PackReloadConfig.IdAndPath> packsToLoad() {
            synchronized (Preload.this) {
                if (failed) {
                    return List.of();
                }
                List<PackReloadConfig.IdAndPath> packs = new ArrayList<>();
                try {
                    for (Object entry : entries) {
                        packs.add(new PackReloadConfig.IdAndPath(access.id(entry), access.path(entry)));
                    }
                } catch (IllegalAccessException e) {
                    PackAccess.broken(e);
                    return List.of();
                }
                return packs;
            }
        }
    }

    /** The private parts of the game's pack source ({@code DownloadedPackSource}) the start needs, looked up once. */
    private static final class Source {
        private static Source shared;
        private static boolean lookedUp;

        private final Field manager;
        private final Field packSource;
        private final Field pendingReload;
        private final Method load;
        private final Method configure;
        private final Method start;

        private Source() throws ReflectiveOperationException {
            Class<?> owner = DownloadedPackSource.class;
            manager = open(owner.getDeclaredField("manager"));
            packSource = open(owner.getDeclaredField("packSource"));
            pendingReload = open(owner.getDeclaredField("pendingReload"));
            load = owner.getDeclaredMethod("loadRequestedPacks", List.class);
            load.setAccessible(true);
            configure = owner.getDeclaredMethod("configureSource", List.class);
            configure.setAccessible(true);
            start = owner.getDeclaredMethod("startReload", PackReloadConfig.Callbacks.class);
            start.setAccessible(true);
        }

        private static Field open(Field field) {
            field.setAccessible(true);
            return field;
        }

        static synchronized Source get() {
            if (!lookedUp) {
                lookedUp = true;
                try {
                    shared = new Source();
                } catch (ReflectiveOperationException | RuntimeException e) {
                    LOG.warn("The game's pack source is not the one this mod knows; server packs load as usual.", e);
                }
            }
            return shared;
        }

        ServerPackManager manager(DownloadedPackSource source) throws IllegalAccessException {
            return (ServerPackManager) manager.get(source);
        }

        Object pending(DownloadedPackSource source) throws IllegalAccessException {
            return pendingReload.get(source);
        }

        /** The game's own reading of the packs' files; null when it could not read a pack's description. */
        List<?> load(DownloadedPackSource source, List<PackReloadConfig.IdAndPath> packs) throws ReflectiveOperationException {
            return (List<?>) load.invoke(source, packs);
        }

        /** The packs become the source's, with {@code reload} as the reload pending for them, as the game's would be. */
        void prepare(DownloadedPackSource source, List<?> packs, PackReloadConfig.Callbacks reload)
            throws ReflectiveOperationException {
            packSource.set(source, configure.invoke(null, packs));
            pendingReload.set(source, reload);
        }

        /** The game's own reload for server packs: it reads their files, shows what it always shows, and reports back. */
        void startReload(DownloadedPackSource source, PackReloadConfig.Callbacks reload) throws ReflectiveOperationException {
            start.invoke(source, reload);
        }
    }

    /** The server a login talks to, which the game keeps private; looked up once. */
    private static final class Login {
        private static Field server;
        private static boolean lookedUp;

        /** Null: the game knows no server for it, or keeps it in a way this mod does not know. */
        static synchronized ServerData server(ClientHandshakePacketListenerImpl login) {
            if (!lookedUp) {
                lookedUp = true;
                try {
                    server = ClientHandshakePacketListenerImpl.class.getDeclaredField("serverData");
                    server.setAccessible(true);
                } catch (ReflectiveOperationException | RuntimeException e) {
                    server = null;
                    LOG.warn("The game's login is not the one this mod knows; packs load ahead only with its start.", e);
                }
            }
            try {
                return server == null ? null : (ServerData) server.get(login);
            } catch (IllegalAccessException | RuntimeException e) {
                return null;
            }
        }
    }
}
