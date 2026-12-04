package gg.projects.overlay.packs;

import static gg.projects.overlay.packs.PackGame.NEWER;
import static gg.projects.overlay.packs.PackGame.OTHER;
import static gg.projects.overlay.packs.PackGame.PACK;
import static gg.projects.overlay.packs.PackGame.SHA1;
import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertTrue;

import java.util.List;
import org.junit.jupiter.api.Test;

/**
 * FASTPACK-LEAVE: a server pack pushed again unchanged within one connection, against the game's own pack manager
 * (its downloads, reloads and answers to the server recorded instead of done, {@link PackGame}).
 */
class SamePackTest {
    @Test
    void theSamePackAgainIsAppliedWithoutAReload() throws Exception {
        PackGame game = new PackGame().applied(PACK, SHA1);
        int downloads = game.asked.size();

        // Another of the network's servers sends it again: answered at once, no download, no reload.
        game.push(PACK, SHA1);
        assertEquals(List.of("pack ACCEPTED", "pack DOWNLOADED", "pack APPLIED"), game.said);
        assertEquals(downloads, game.asked.size());
        assertTrue(game.reloads.isEmpty());
        // And again: still the applied pack.
        game.said.clear();
        game.push(PACK, SHA1);
        assertEquals(List.of("pack ACCEPTED", "pack DOWNLOADED", "pack APPLIED"), game.said);
        assertTrue(game.reloads.isEmpty());
    }

    @Test
    void aChangedPackOrOneWithoutAHashLoadsAsUsual() throws Exception {
        PackGame game = new PackGame().applied(PACK, SHA1);
        game.push(PACK, NEWER);
        assertEquals(2, game.asked.size());
        assertEquals(List.of("pack ACCEPTED"), game.said);
        game.downloaded();
        assertEquals(1, game.reloads.size());
        game.reloaded();

        PackGame unhashed = new PackGame().applied(PACK, SHA1);
        unhashed.push(PACK, null);
        assertEquals(2, unhashed.asked.size());
    }

    @Test
    void anotherPackLoadsAsUsual() throws Exception {
        PackGame game = new PackGame().applied(PACK, SHA1);
        game.push(OTHER, SHA1);
        assertEquals(2, game.asked.size());
        assertEquals(List.of("other ACCEPTED"), game.said);
    }

    @Test
    void aPackStillLoadingIsLeftToTheGame() throws Exception {
        PackGame game = new PackGame();
        game.push(PACK, SHA1);
        // Downloading.
        assertFalse(game.answer(PACK, SHA1));
        game.downloaded();
        // Its reload under way.
        assertFalse(game.answer(PACK, SHA1));
        game.reloaded();
        assertTrue(game.answer(PACK, SHA1));
    }

    @Test
    void aPackUnderAnotherIsLeftToTheGame() throws Exception {
        // Two packs applied: the later one stacks above the first.
        PackGame game = new PackGame().applied(PACK, SHA1);
        game.push(OTHER, NEWER);
        game.downloaded();
        game.reloaded();
        game.said.clear();

        // The first again: the game would put it on top, so it reloads as the game does.
        game.push(PACK, SHA1);
        assertEquals(List.of("pack ACCEPTED"), game.said);
        assertEquals(3, game.asked.size());

        // The topmost again, unchanged: kept.
        PackGame top = new PackGame().applied(PACK, SHA1);
        top.push(OTHER, NEWER);
        top.downloaded();
        top.reloaded();
        top.said.clear();
        top.push(OTHER, NEWER);
        assertEquals(List.of("other ACCEPTED", "other DOWNLOADED", "other APPLIED"), top.said);
        assertTrue(top.reloads.isEmpty());
    }

    @Test
    void aPackTheGameDoesNotShowIsLoadedAgain() throws Exception {
        // A reload and its recovery both failed: the game still marks the pack active, its resources lack it.
        PackGame game = new PackGame().applied(PACK, SHA1);
        game.selected = id -> false;
        game.push(PACK, SHA1);
        assertEquals(List.of("pack ACCEPTED"), game.said);
        assertEquals(2, game.asked.size());
    }

    @Test
    void leavingTakesThePackAwayAndJoiningAgainLoadsIt() throws Exception {
        PackGame game = new PackGame().applied(PACK, SHA1);
        game.left();
        assertFalse(game.answer(PACK, SHA1));
        game.reloaded();
        assertFalse(game.answer(PACK, SHA1));

        // Joining again: the game's normal load, from its download cache.
        game.manager.allowServerPacks();
        game.push(PACK, SHA1);
        assertEquals(2, game.asked.size());
        game.downloaded();
        assertEquals(1, game.reloads.size());
    }

    @Test
    void aPackTheServerTookAwayLoadsAgain() throws Exception {
        PackGame game = new PackGame().applied(PACK, SHA1);
        game.manager.popPack(PACK);
        game.manager.tick();
        game.reloaded();
        game.push(PACK, SHA1);
        assertEquals(2, game.asked.size());
    }

    @Test
    void declinedPacksStayDeclined() throws Exception {
        PackGame game = new PackGame().applied(PACK, SHA1);
        // The player said no to a later prompt: the game declines every pack the server sends from then on.
        game.manager.rejectServerPacks();
        game.push(PACK, SHA1);
        assertEquals(List.of("pack DECLINED"), game.said);
    }

    @Test
    void aPackTheServerTakesAwayAndSendsAgainAtOnceIsKept() throws Exception {
        // A server that replaces its packs (Paper's setResourcePack): "take all away", then the same pack again.
        PackGame game = new PackGame().applied(PACK, SHA1);
        game.pop(null);
        assertTrue(game.reloads.isEmpty());
        game.push(PACK, SHA1);
        assertEquals(List.of("pack ACCEPTED", "pack DOWNLOADED", "pack APPLIED"), game.said);
        assertEquals(1, game.asked.size());
        assertTrue(game.reloads.isEmpty());
        // Nothing goes later either.
        game.ticks(SamePack.HOLD_TICKS);
        assertTrue(game.reloads.isEmpty());
    }

    @Test
    void aPackTakenAwayAndNotSentAgainGoesAfterAMoment() throws Exception {
        PackGame game = new PackGame().applied(PACK, SHA1);
        game.pop(PACK);
        game.ticks(SamePack.HOLD_TICKS - 1);
        assertTrue(game.reloads.isEmpty());
        game.ticks(1);
        assertEquals(List.of(), game.loading());
        assertTrue(game.said.isEmpty());
    }

    @Test
    void aPackTakenAwayGoesAtOnceWhenTheServerSendsAnother() throws Exception {
        PackGame game = new PackGame().applied(PACK, SHA1);
        game.pop(null);
        game.push(PACK, NEWER);
        assertEquals(List.of("pack ACCEPTED"), game.said);
        game.downloaded();
        // One reload, with the server's new pack only.
        assertEquals(List.of(PackGame.downloadedFile(PACK)), game.loading());
    }

    @Test
    void packsTakenAwayAndSentAgainInTheirOrderAreKept() throws Exception {
        PackGame game = new PackGame().applied(PACK, SHA1);
        game.push(OTHER, NEWER);
        game.downloaded();
        game.reloaded();
        game.said.clear();

        game.pop(null);
        game.push(PACK, SHA1);
        game.push(OTHER, NEWER);
        assertEquals(
            List.of("pack ACCEPTED", "pack DOWNLOADED", "pack APPLIED", "other ACCEPTED", "other DOWNLOADED", "other APPLIED"),
            game.said);
        assertEquals(2, game.asked.size());
        assertTrue(game.reloads.isEmpty());
        game.ticks(SamePack.HOLD_TICKS);
        assertTrue(game.reloads.isEmpty());
    }

    @Test
    void packsSentAgainTheOtherWayRoundLoadAsTheGameStacksThem() throws Exception {
        PackGame game = new PackGame().applied(PACK, SHA1);
        game.push(OTHER, NEWER);
        game.downloaded();
        game.reloaded();
        game.said.clear();

        game.pop(null);
        // The upper one first: kept. The lower one after it would go on top: it loads as the game loads it.
        game.push(OTHER, NEWER);
        game.push(PACK, SHA1);
        assertEquals(List.of("other ACCEPTED", "other DOWNLOADED", "other APPLIED", "pack ACCEPTED"), game.said);
        game.downloaded();
        assertEquals(List.of(PackGame.downloadedFile(OTHER), PackGame.downloadedFile(PACK)), game.loading());
    }

    @Test
    void onlyTheLaunchersOnSwitchesItOn() {
        assertTrue(SamePack.switchedOn("on"));
        assertTrue(SamePack.switchedOn(" ON "));
        assertFalse(SamePack.switchedOn(null));
        assertFalse(SamePack.switchedOn(""));
        assertFalse(SamePack.switchedOn("off"));
        assertFalse(SamePack.switchedOn("true"));
    }

    @Test
    void theRivalsAreTheModsThatKeepServerPacks() {
        assertEquals(List.of("rpc", "resourcepackchecker"), SamePack.RIVALS);
    }
}
