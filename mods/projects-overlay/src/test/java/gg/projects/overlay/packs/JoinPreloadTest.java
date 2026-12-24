package gg.projects.overlay.packs;

import static gg.projects.overlay.packs.PackGame.NEWER;
import static gg.projects.overlay.packs.PackGame.OTHER;
import static gg.projects.overlay.packs.PackGame.PACK;
import static gg.projects.overlay.packs.PackGame.SHA1;
import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertNotNull;
import static org.junit.jupiter.api.Assertions.assertNull;
import static org.junit.jupiter.api.Assertions.assertTrue;

import com.google.common.hash.HashCode;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.List;
import java.util.UUID;
import org.junit.jupiter.api.AfterEach;
import org.junit.jupiter.api.BeforeEach;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;

/**
 * PACK-2220: a server's kept packs load as the game joins it from the menus, against the game's own pack manager
 * ({@link PackGame}). The reload the join starts is played by the test: it succeeds or fails.
 */
class JoinPreloadTest {
    private static final String HOST = "play.projects.gg:25565";
    private static final String ELSEWHERE = "other.example:25565";
    private static final String GAME = "26.3";
    private static final long NOW = 1_798_000_000_000L;
    private static final PackMemory.Pack KEPT = new PackMemory.Pack(PACK, SHA1);
    private static final PackMemory.Pack SECOND = new PackMemory.Pack(OTHER, NEWER);

    @TempDir
    Path dir;

    private PackGame game;
    private PackMemory memory;
    private Preload preload;
    private final Object connection = new Object();

    @BeforeEach
    void start() {
        game = new PackGame();
        memory = PackMemory.read(dir.resolve(PackMemory.FILE_NAME), NOW);
        preload = new Preload(game.manager, PackAccess.get(), memory, GAME);
        Preload.use(preload);
    }

    @AfterEach
    void stop() {
        Preload.use(null);
    }

    private static Path cached(PackMemory.Pack pack) {
        return Path.of("downloads", pack.id().toString(), pack.sha1().toString());
    }

    private static Preload.JoinLoad load(PackMemory.Pack... packs) {
        return new Preload.JoinLoad(HOST, List.of(packs), List.of(packs).stream().map(JoinPreloadTest::cached).toList());
    }

    /** The game logs in to the server, which lets it in, and the load of its kept packs starts; that load. */
    private Preload.StartupReload joining(PackMemory.Pack... packs) throws Exception {
        memory.remember(HOST, GAME, List.of(packs), NOW - 1000);
        assertEquals(List.of(packs), preload.keptForJoin(HOST, true, NOW));
        preload.joinReady(load(packs));
        // The login may still be refused: nothing loads yet.
        assertNull(preload.takeWaiting(true));
        preload.configuring(connection, HOST);
        Preload.StartupReload reload = preload.takeWaiting(true);
        assertNotNull(reload);
        return reload;
    }

    private void loaded(Preload.StartupReload reload) {
        reload.onSuccess();
        preload.recordApplied(NOW);
        game.manager.tick();
    }

    @Test
    void aPushWhileItsPackLoadsTakesThatLoad() throws Exception {
        Preload.StartupReload reload = joining(KEPT);
        preload.configuring(connection, HOST);
        game.push(PACK, SHA1);
        // The server hears what it would for a pack in the game's cache, and no more until the pack is there.
        assertEquals(List.of("pack ACCEPTED", "pack DOWNLOADED"), game.said);
        loaded(reload);
        assertEquals(List.of("pack ACCEPTED", "pack DOWNLOADED", "pack APPLIED"), game.said);
        assertEquals(Preload.Stage.DONE, preload.stage());
        assertTrue(game.asked.isEmpty());
        assertTrue(game.reloads.isEmpty());

        // Its configuration ends after the answer; what it applied is kept, as of now.
        preload.configurationFinished(NOW + 5);
        game.manager.tick();
        assertTrue(game.reloads.isEmpty());
        assertEquals(NOW + 5, memory.find(HOST, GAME, NOW + 5).orElseThrow().seen());
    }

    @Test
    void aPushAfterTheLoadIsAnsweredAtOnce() throws Exception {
        loaded(joining(KEPT));
        assertEquals(Preload.Stage.CLAIMED, preload.stage());
        game.push(PACK, SHA1);
        assertEquals(List.of("pack ACCEPTED", "pack DOWNLOADED", "pack APPLIED"), game.said);
        assertTrue(game.asked.isEmpty());
        assertTrue(game.reloads.isEmpty());
    }

    @Test
    void twoPacksPushedAcrossTheEndOfTheLoadAreBothTaken() throws Exception {
        Preload.StartupReload reload = joining(KEPT, SECOND);
        preload.configuring(connection, HOST);
        game.push(PACK, SHA1);
        loaded(reload);
        assertEquals(Preload.Stage.CLAIMED, preload.stage());
        game.push(OTHER, NEWER);
        assertEquals(
            List.of("pack ACCEPTED", "pack DOWNLOADED", "pack APPLIED", "other ACCEPTED", "other DOWNLOADED", "other APPLIED"),
            game.said);
        assertTrue(game.asked.isEmpty());
        assertTrue(game.reloads.isEmpty());
    }

    @Test
    void aChangedPackLoadsWhenTheOneAheadIsDone() throws Exception {
        Preload.StartupReload reload = joining(KEPT);
        preload.configuring(connection, HOST);
        game.push(PACK, NEWER);
        assertEquals(List.of("pack ACCEPTED"), game.said);
        game.downloaded();
        // The game runs one reload at a time: the server's own waits, and nothing is called applied yet.
        assertTrue(game.reloads.isEmpty());
        assertFalse(game.said.contains("pack APPLIED"));
        loaded(reload);
        assertFalse(game.said.contains("pack APPLIED"));
        assertEquals(List.of(PackGame.downloadedFile(PACK)), game.loading());
        preload.configurationFinished(NOW);
        game.reloaded();
        assertEquals(List.of("pack ACCEPTED", "pack DOWNLOADED", "pack APPLIED"), game.said);
        preload.recordApplied(NOW);
        assertEquals(List.of(new PackMemory.Pack(PACK, NEWER)), memory.find(HOST, GAME, NOW).orElseThrow().packs());

        // Two connections, two packs: the next join waits for its push, and the one after counts on it again.
        preload.disconnected();
        assertEquals(List.of(), preload.keptForJoin(HOST, true, NOW));
        memory.remember(HOST, GAME, List.of(new PackMemory.Pack(PACK, NEWER)), NOW);
        assertEquals(1, preload.keptForJoin(HOST, true, NOW).size());
    }

    @Test
    void aFailedLoadIsToldAndForgotten() throws Exception {
        Preload.StartupReload reload = joining(KEPT);
        preload.configuring(connection, HOST);
        game.push(PACK, SHA1);
        reload.onFailure(false);
        assertEquals(List.of("pack ACCEPTED", "pack DOWNLOADED", "pack ACTIVATION_FAILED"), game.said);
        assertTrue(memory.servers().isEmpty());
        assertEquals(List.of(), reload.packsToLoad());
    }

    @Test
    void theLastServersPacksGoFirst() throws Exception {
        game.applied(OTHER, NEWER);
        memory.remember(HOST, GAME, List.of(KEPT), NOW);
        game.left();
        preload.disconnected();
        preload.joinReady(load(KEPT));
        preload.configuring(connection, HOST);
        // The reload that takes them out runs: the game's list still has them.
        assertNull(preload.takeWaiting(true));
        game.reloaded();
        assertNotNull(preload.takeWaiting(true));
        assertNull(preload.takeWaiting(true));
    }

    @Test
    void aJoinGivenUpLeavesNothing() throws Exception {
        memory.remember(HOST, GAME, List.of(KEPT), NOW);
        preload.joinReady(load(KEPT));
        // Refused at the login, or cancelled: the load never starts, not at another join either.
        assertNull(preload.takeWaiting(false));
        preload.configuring(connection, HOST);
        assertNull(preload.takeWaiting(true));
        assertTrue(game.reloads.isEmpty());
        assertEquals(Preload.Stage.DONE, preload.stage());
    }

    @Test
    void aServerThatTurnsTheGameAwayIsWaitedForNextTime() throws Exception {
        Preload.StartupReload reload = joining(KEPT);
        // Let in, then turned away before the world: the game takes every pack away.
        preload.disconnected();
        game.left();
        loaded(reload);
        assertEquals(List.of(), game.loading());
        assertEquals(List.of(), preload.keptForJoin(HOST, true, NOW));

        // Joined at last, its packs load ahead again.
        preload.configuring(new Object(), HOST);
        preload.configurationFinished(NOW);
        preload.disconnected();
        assertEquals(List.of(KEPT), preload.keptForJoin(HOST, true, NOW));
        assertTrue(game.said.isEmpty());
    }

    @Test
    void leavingWhileTheyLoadTakesThemAway() throws Exception {
        Preload.StartupReload reload = joining(KEPT);
        preload.configuring(connection, HOST);
        game.push(PACK, SHA1);
        game.said.clear();
        preload.disconnected();
        game.left();
        loaded(reload);
        assertTrue(game.said.isEmpty());
        assertEquals(List.of(), game.loading());
        assertEquals(Preload.Stage.DONE, preload.stage());
    }

    @Test
    void anotherServersPushDoesNotTakeThem() throws Exception {
        Preload.StartupReload reload = joining(KEPT);
        preload.configuring(connection, ELSEWHERE);
        game.push(PACK, SHA1);
        assertEquals(List.of("pack ACCEPTED"), game.said);
        assertEquals(1, game.asked.size());
        game.downloaded();
        loaded(reload);
        assertEquals(List.of(PackGame.downloadedFile(PACK)), game.loading());
    }

    @Test
    void aPushThatCameFirstLoadsAsUsual() throws Exception {
        memory.remember(HOST, GAME, List.of(KEPT), NOW);
        preload.configuring(connection, HOST);
        game.push(PACK, SHA1);
        // The files were still being checked.
        preload.joinReady(load(KEPT));
        assertNull(preload.takeWaiting(true));
        game.downloaded();
        assertEquals(1, game.reloads.size());
    }

    @Test
    void aPopBeforeThePushLeavesTheLoadRunning() throws Exception {
        Preload.StartupReload reload = joining(KEPT);
        preload.configuring(connection, HOST);
        // A plugin takes every pack away and pushes its own right after.
        game.pop(null);
        game.push(PACK, SHA1);
        assertEquals(List.of("pack ACCEPTED", "pack DOWNLOADED"), game.said);
        game.ticks(60);
        loaded(reload);
        assertEquals(List.of("pack ACCEPTED", "pack DOWNLOADED", "pack APPLIED"), game.said);
        assertTrue(game.reloads.isEmpty());
    }

    @Test
    void aServerThatTakesThemAwayIsWaitedForNextTime() throws Exception {
        Preload.StartupReload reload = joining(KEPT);
        preload.configuring(connection, HOST);
        // A lobby that takes every pack away and pushes none.
        game.pop(null);
        game.ticks(60);
        loaded(reload);
        assertEquals(List.of(), game.loading());
        game.reloaded();
        preload.disconnected();
        assertEquals(List.of(), preload.keptForJoin(HOST, true, NOW));

        // Also after its packs were kept again, and in the next game; the game's start still loads them.
        memory.remember(HOST, GAME, List.of(KEPT), NOW);
        memory.write();
        PackMemory read = PackMemory.read(dir.resolve(PackMemory.FILE_NAME), NOW);
        assertFalse(read.find(HOST, GAME, NOW).orElseThrow().steady());
        assertEquals(List.of(KEPT), read.find(HOST, GAME, NOW).orElseThrow().packs());
    }

    @Test
    void onlyAServerWhosePacksAreTakenWithoutAskingLoadsThem() throws Exception {
        memory.remember(HOST, GAME, List.of(KEPT), NOW);
        assertEquals(List.of(), preload.keptForJoin(HOST, false, NOW));
        assertEquals(List.of(), preload.keptForJoin(ELSEWHERE, true, NOW));
        assertEquals(List.of(KEPT), preload.keptForJoin(HOST, true, NOW));
        // A transfer goes on with the connection it came from: the game has not left it.
        preload.configuring(connection, HOST);
        assertEquals(List.of(), preload.keptForJoin(HOST, true, NOW));
    }

    @Test
    void aFileFromAnOlderJarCountsAsSteady() throws Exception {
        Path file = dir.resolve(PackMemory.FILE_NAME);
        Files.writeString(file, "{\"version\":1,\"servers\":[{\"host\":\"" + HOST + "\",\"game\":\"" + GAME + "\",\"seen\":" + NOW
            + ",\"packs\":[{\"id\":\"" + PACK + "\",\"sha1\":\"" + SHA1 + "\"}]}]}");
        assertTrue(PackMemory.read(file, NOW).find(HOST, GAME, NOW).orElseThrow().steady());
    }
}
