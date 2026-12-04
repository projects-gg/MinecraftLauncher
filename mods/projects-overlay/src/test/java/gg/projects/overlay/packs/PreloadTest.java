package gg.projects.overlay.packs;

import static gg.projects.overlay.packs.PackGame.NEWER;
import static gg.projects.overlay.packs.PackGame.OTHER;
import static gg.projects.overlay.packs.PackGame.PACK;
import static gg.projects.overlay.packs.PackGame.SHA1;
import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertNotNull;
import static org.junit.jupiter.api.Assertions.assertTrue;

import com.google.common.hash.HashCode;
import java.nio.file.Path;
import java.util.Arrays;
import java.util.List;
import java.util.UUID;
import net.minecraft.client.resources.server.PackReloadConfig;
import org.junit.jupiter.api.AfterEach;
import org.junit.jupiter.api.BeforeEach;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;

/**
 * PACK-MEMORY: the packs the game loads with its start for the server it starts into, against the game's own pack
 * manager ({@link PackGame}). The game's first load is played by the test: the start's reload succeeds or fails.
 */
class PreloadTest {
    private static final String HOST = "play.projects.gg:25565";
    private static final String GAME = "26.1.2";
    private static final long NOW = 1_764_800_000_000L;

    @TempDir
    Path dir;

    private PackGame game;
    private PackMemory memory;
    private Preload preload;
    private final Object connection = new Object();

    @BeforeEach
    void start() {
        game = new PackGame();
        memory = PackMemory.read(file(), NOW);
        preload = new Preload(game.manager, PackAccess.get(), memory, GAME);
        Preload.use(preload);
    }

    @AfterEach
    void stop() {
        Preload.use(null);
    }

    private Path file() {
        return dir.resolve(PackMemory.FILE_NAME);
    }

    private static PackMemory.Pack pack(UUID id, HashCode sha1) {
        return new PackMemory.Pack(id, sha1);
    }

    /** Where the game's download cache keeps a pack, the file the start loads. */
    private static Path cached(PackMemory.Pack pack) {
        return Path.of("downloads", pack.id().toString(), pack.sha1().toString());
    }

    /** The packs go into the game's pack list for its first load; returns that load's reload. */
    private Preload.StartupReload startWith(PackMemory.Pack... packs) throws Exception {
        List<Path> files = Arrays.stream(packs).map(PreloadTest::cached).toList();
        Preload.StartupReload reload = preload.install(HOST, List.of(packs), files);
        assertNotNull(reload);
        return reload;
    }

    /** The first load applied them and the game is joining their server. */
    private void joining(PackMemory.Pack... packs) throws Exception {
        startWith(packs).onSuccess();
        assertEquals(Preload.Stage.PROVISIONAL, preload.stage());
        preload.configuring(connection, HOST);
    }

    private static final List<String> APPLIED = List.of("pack ACCEPTED", "pack DOWNLOADED", "pack APPLIED");

    @Test
    void theStartsPacksAreAppliedWithoutAReloadWhenTheServerPushesThem() throws Exception {
        Preload.StartupReload first = startWith(pack(PACK, SHA1));
        assertEquals(
            List.of(new PackReloadConfig.IdAndPath(PACK, cached(pack(PACK, SHA1)))), first.packsToLoad());
        // While the first load runs, the game starts no reload of its own for them.
        game.manager.tick();
        assertTrue(game.reloads.isEmpty());
        first.onSuccess();
        game.manager.tick();
        assertTrue(game.reloads.isEmpty());

        preload.configuring(connection, HOST);
        game.push(PACK, SHA1);
        assertEquals(APPLIED, game.said);
        assertTrue(game.asked.isEmpty());
        assertTrue(game.reloads.isEmpty());
        assertEquals(Preload.Stage.DONE, preload.stage());

        // The configuration ends: what it applied is kept, as of now.
        preload.configurationFinished(NOW + 5);
        game.manager.tick();
        assertTrue(game.reloads.isEmpty());
        assertEquals(NOW + 5, memory.find(HOST, GAME, NOW + 5).orElseThrow().seen());

        // Another of the network's servers pushes it again: kept, as any pack applied for this connection.
        game.said.clear();
        game.push(PACK, SHA1);
        assertEquals(APPLIED, game.said);
        assertTrue(game.reloads.isEmpty());
    }

    @Test
    void aChangedPackLoadsOnceAndTheStartsOneGoes() throws Exception {
        joining(pack(PACK, SHA1));
        game.push(PACK, NEWER);
        assertEquals(List.of("pack ACCEPTED"), game.said);
        assertEquals(1, game.asked.size());
        game.downloaded();
        // One reload, with the server's new pack only.
        assertEquals(List.of(PackGame.downloadedFile(PACK)), game.loading());
        game.reloaded();
        assertEquals(List.of("pack ACCEPTED", "pack DOWNLOADED", "pack APPLIED"), game.said);
    }

    @Test
    void twoPacksPushedAgainInTheirOrderAreBothKept() throws Exception {
        joining(pack(PACK, SHA1), pack(OTHER, NEWER));
        game.push(PACK, SHA1);
        game.push(OTHER, NEWER);
        assertEquals(
            List.of("pack ACCEPTED", "pack DOWNLOADED", "pack APPLIED", "other ACCEPTED", "other DOWNLOADED", "other APPLIED"),
            game.said);
        assertTrue(game.asked.isEmpty());
        assertTrue(game.reloads.isEmpty());
    }

    @Test
    void anotherOrderLoadsAsUsual() throws Exception {
        joining(pack(PACK, SHA1), pack(OTHER, NEWER));
        // The second first: the game would stack them the other way round.
        game.push(OTHER, NEWER);
        assertEquals(List.of("other ACCEPTED"), game.said);
        game.downloaded();
        assertEquals(List.of(PackGame.downloadedFile(OTHER)), game.loading());
    }

    @Test
    void aPackTheServerNoLongerSendsGoesAtTheEndOfItsConfiguration() throws Exception {
        PackMemory.Pack first = pack(PACK, SHA1);
        joining(first, pack(OTHER, NEWER));
        game.push(PACK, SHA1);
        assertEquals(APPLIED, game.said);
        preload.configurationFinished(NOW);
        game.manager.tick();
        // One reload without the pack the server did not push.
        assertEquals(List.of(cached(first)), game.loading());
        game.said.clear();
        game.reloaded();
        // The game says the kept pack applied again, as after any reload that keeps a server's pack.
        assertEquals(List.of("pack APPLIED"), game.said);
    }

    @Test
    void aConfigurationWithoutPacksKeepsThemForTheNext() throws Exception {
        // A network's lobby: it pushes nothing, the player goes on to the server the packs are from.
        joining(pack(PACK, SHA1));
        preload.configurationFinished(NOW);
        game.manager.tick();
        assertTrue(game.reloads.isEmpty());
        assertEquals(Preload.Stage.CLAIMED, preload.stage());

        preload.configuring(connection, HOST);
        game.push(PACK, SHA1);
        assertEquals(APPLIED, game.said);
        assertTrue(game.reloads.isEmpty());
    }

    @Test
    void theyGoWhenTheGameIsNotJoiningTheirServer() throws Exception {
        startWith(pack(PACK, SHA1)).onSuccess();
        // Still loading, or joining: kept.
        preload.idle(false, true, false);
        preload.idle(true, false, false);
        preload.idle(true, true, true);
        assertEquals(Preload.Stage.PROVISIONAL, preload.stage());
        // The title screen, a failed or cancelled join: they go, with nothing said to any server.
        preload.idle(true, true, false);
        assertEquals(Preload.Stage.DONE, preload.stage());
        game.manager.tick();
        assertEquals(List.of(), game.loading());
        assertTrue(game.said.isEmpty());
    }

    @Test
    void theyGoWhenTheGameJoinsAnotherServerOrAWorld() throws Exception {
        startWith(pack(PACK, SHA1)).onSuccess();
        preload.configuring(connection, "mc.example.org:25565");
        preload.idle(true, false, true);
        assertEquals(Preload.Stage.DONE, preload.stage());
        game.manager.tick();
        assertEquals(List.of(), game.loading());

        PackGame world = new PackGame();
        Preload local = new Preload(world.manager, PackAccess.get(), memory, GAME);
        local.install(HOST, List.of(pack(PACK, SHA1)), List.of(cached(pack(PACK, SHA1)))).onSuccess();
        local.configuring(new Object(), null);
        local.idle(true, false, true);
        assertEquals(Preload.Stage.DONE, local.stage());
    }

    @Test
    void aPushBeforeTheirServerWasReachedDropsThem() throws Exception {
        startWith(pack(PACK, SHA1)).onSuccess();
        game.push(PACK, SHA1);
        assertEquals(List.of("pack ACCEPTED"), game.said);
        assertEquals(1, game.asked.size());
    }

    @Test
    void aFailedFirstLoadDropsAndForgetsThem() throws Exception {
        memory.remember(HOST, GAME, List.of(pack(PACK, SHA1)), NOW);
        Preload.StartupReload first = startWith(pack(PACK, SHA1));
        // The game's recovery (DownloadedPackSource.onRecovery): it reloads without them.
        first.onFailure(false);
        assertTrue(first.packsToLoad().isEmpty());
        assertEquals(Preload.Stage.DONE, preload.stage());
        assertTrue(memory.find(HOST, GAME, NOW).isEmpty());
        assertTrue(PackMemory.read(file(), NOW).find(HOST, GAME, NOW).isEmpty());
        game.manager.tick();
        assertTrue(game.said.isEmpty());
        assertTrue(game.reloads.isEmpty());
        // The recovery ends well: nothing of theirs comes back.
        first.onSuccess();
        game.manager.tick();
        assertTrue(game.reloads.isEmpty());
        // Joining loads the server's pack as usual.
        preload.configuring(connection, HOST);
        game.push(PACK, SHA1);
        assertEquals(1, game.asked.size());
    }

    @Test
    void leavingTakesThemAway() throws Exception {
        joining(pack(PACK, SHA1));
        game.push(PACK, SHA1);
        preload.disconnected();
        game.left();
        assertEquals(List.of(), game.loading());
    }

    @Test
    void theFirstConfigurationWithPacksOfAConnectionIsRemembered() throws Exception {
        // A network's lobby: nothing pushed, nothing kept.
        preload.configuring(connection, HOST);
        preload.configurationFinished(NOW);
        assertTrue(memory.find(HOST, GAME, NOW).isEmpty());

        // The first server with packs: what it applied is kept.
        preload.configuring(connection, HOST);
        game.push(PACK, SHA1);
        game.downloaded();
        game.reloaded();
        preload.recordApplied(NOW);
        preload.configurationFinished(NOW);
        assertEquals(List.of(pack(PACK, SHA1)), memory.find(HOST, GAME, NOW).orElseThrow().packs());

        // Later servers on the same connection change nothing kept.
        preload.configuring(connection, HOST);
        game.push(PACK, NEWER);
        game.downloaded();
        game.reloaded();
        preload.recordApplied(NOW + 1_000);
        preload.configurationFinished(NOW + 1_000);
        assertEquals(List.of(pack(PACK, SHA1)), memory.find(HOST, GAME, NOW).orElseThrow().packs());

        // The next connection's first server is kept, on disk too.
        preload.disconnected();
        game.left();
        game.reloaded();
        game.manager.allowServerPacks();
        preload.configuring(new Object(), HOST);
        game.push(PACK, NEWER);
        game.downloaded();
        game.reloaded();
        preload.recordApplied(NOW + 2_000);
        preload.configurationFinished(NOW + 2_000);
        assertEquals(List.of(pack(PACK, NEWER)), memory.find(HOST, GAME, NOW).orElseThrow().packs());
        assertEquals(
            List.of(pack(PACK, NEWER)),
            PackMemory.read(file(), NOW + 2_000).find(HOST, GAME, NOW + 2_000).orElseThrow().packs());
    }

    @Test
    void aWorldOrAPackWithoutAHashKeepsNothing() throws Exception {
        // A world (no server): nothing to remember.
        preload.configuring(connection, null);
        game.push(PACK, SHA1);
        game.downloaded();
        game.reloaded();
        preload.recordApplied(NOW);
        assertTrue(memory.servers().isEmpty());

        // A server whose pack has no SHA-1 cannot be checked at the next start.
        memory.remember(HOST, GAME, List.of(pack(OTHER, NEWER)), NOW);
        PackGame unhashed = new PackGame();
        Preload recorder = new Preload(unhashed.manager, PackAccess.get(), memory, GAME);
        Preload.use(recorder);
        recorder.configuring(new Object(), HOST);
        unhashed.push(PACK, null);
        unhashed.downloaded();
        unhashed.reloaded();
        recorder.configurationFinished(NOW);
        assertTrue(memory.find(HOST, GAME, NOW).isEmpty());
    }

    @Test
    void theServerTakingThemAwayAndSendingThemAgainAtOnceKeepsThem() throws Exception {
        // A server that replaces its packs (Paper's setResourcePack): "take all away", then the same pack.
        joining(pack(PACK, SHA1));
        game.pop(null);
        assertTrue(game.reloads.isEmpty());
        game.push(PACK, SHA1);
        assertEquals(APPLIED, game.said);
        assertTrue(game.asked.isEmpty());
        assertTrue(game.reloads.isEmpty());
        assertEquals(Preload.Stage.DONE, preload.stage());
        game.ticks(SamePack.HOLD_TICKS);
        assertTrue(game.reloads.isEmpty());
    }

    @Test
    void pushesAfterTheJoinAreOverAfterAQuietMoment() throws Exception {
        // A plugin pushes after the join, not in the configuration: this time only the first of the two packs.
        joining(pack(PACK, SHA1), pack(OTHER, NEWER));
        preload.configurationFinished(NOW);
        assertEquals(Preload.Stage.CLAIMED, preload.stage());
        game.push(PACK, SHA1);
        assertEquals(APPLIED, game.said);
        for (int i = 1; i < Preload.SETTLE_TICKS; i++) {
            preload.ticked(NOW + 1_000);
        }
        game.manager.tick();
        assertTrue(game.reloads.isEmpty());
        preload.ticked(NOW + 2_000);
        game.manager.tick();
        // The pack it did not push again goes: one reload, with the first only, which is what is kept.
        assertEquals(List.of(cached(pack(PACK, SHA1))), game.loading());
        assertEquals(List.of(pack(PACK, SHA1)), memory.find(HOST, GAME, NOW + 2_000).orElseThrow().packs());
    }

    @Test
    void pushesAfterTheJoinThatTakeThemAllKeepThemWithoutAReloadAndAreRemembered() throws Exception {
        memory.remember(HOST, GAME, List.of(pack(PACK, SHA1)), NOW);
        joining(pack(PACK, SHA1));
        preload.configurationFinished(NOW);
        game.push(PACK, SHA1);
        assertEquals(APPLIED, game.said);
        for (int i = 0; i < Preload.SETTLE_TICKS; i++) {
            preload.ticked(NOW + 60_000);
        }
        game.manager.tick();
        assertTrue(game.reloads.isEmpty());
        assertEquals(NOW + 60_000, memory.find(HOST, GAME, NOW + 60_000).orElseThrow().seen());
    }

    @Test
    void packsTheServerDidNotSendAgainAreNotRememberedAgain() throws Exception {
        // A server that no longer sends its pack keeps it through its configuration, as a lobby would; a later reload
        // (the player's options) does not keep it for another 7 days.
        memory.remember(HOST, GAME, List.of(pack(PACK, SHA1)), NOW);
        joining(pack(PACK, SHA1));
        preload.configurationFinished(NOW + 1_000);
        preload.recordApplied(NOW + 2_000);
        for (int i = 0; i < Preload.SETTLE_TICKS; i++) {
            preload.ticked(NOW + 3_000);
        }
        assertEquals(NOW, memory.find(HOST, GAME, NOW + 3_000).orElseThrow().seen());
    }

    @Test
    void aTransferGoesOnWithTheFirstServersRecord() throws Exception {
        preload.configuring(connection, HOST);
        game.push(PACK, SHA1);
        game.downloaded();
        game.reloaded();
        preload.configurationFinished(NOW);
        assertEquals(List.of(pack(PACK, SHA1)), memory.find(HOST, GAME, NOW).orElseThrow().packs());

        // A transfer: a new connection with nothing taken away; the game keeps the first server's address.
        preload.configuring(new Object(), HOST);
        game.push(OTHER, NEWER);
        game.downloaded();
        game.reloaded();
        preload.configurationFinished(NOW + 1_000);
        assertEquals(List.of(pack(PACK, SHA1)), memory.find(HOST, GAME, NOW + 1_000).orElseThrow().packs());
    }

    @Test
    void onlyTheLaunchersOffForgets() {
        assertTrue(Preload.switchedOff("off"));
        assertTrue(Preload.switchedOff(" OFF "));
        assertFalse(Preload.switchedOff(null));
        assertFalse(Preload.switchedOff("on"));
        assertFalse(Preload.switchedOff(""));
    }
}
