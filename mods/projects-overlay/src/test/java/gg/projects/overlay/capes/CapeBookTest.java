package gg.projects.overlay.capes;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertNotNull;
import static org.junit.jupiter.api.Assertions.assertNull;
import static org.junit.jupiter.api.Assertions.assertTrue;

import com.google.gson.JsonNull;
import com.google.gson.JsonObject;
import gg.projects.overlay.bridge.Protocol;
import java.util.ArrayList;
import java.util.Base64;
import java.util.List;
import java.util.UUID;
import org.junit.jupiter.api.Test;

/** CREW-CAPE: who is asked about, what the answers keep, and which pictures are on the GPU when. */
class CapeBookTest {
    private static final String BLUE = "00000000000000aa";

    private final CapeBook<String, Object> book = new CapeBook<>();
    private final List<String> uploaded = new ArrayList<>();
    private final List<String> released = new ArrayList<>();
    private boolean unreadable;
    private final CapeBook.Textures<String> textures = new CapeBook.Textures<>() {
        @Override
        public String upload(String sha, byte[] png) {
            uploaded.add(sha);
            return unreadable ? null : "tex-" + sha;
        }

        @Override
        public void release(String texture) {
            released.add(texture);
        }
    };

    private static String sha(int n) {
        return String.format("%016x", n);
    }

    private void ask(String... names) {
        book.asked(book.look(List.of(names)));
    }

    /** The launcher's answer: {@code who} as name, picture (or null), name, picture... */
    private void answer(boolean withArt, String... who) {
        JsonObject frame = Protocol.message("capes");
        JsonObject names = new JsonObject();
        JsonObject art = new JsonObject();
        for (int i = 0; i < who.length; i += 2) {
            if (who[i + 1] == null) {
                names.add(who[i], JsonNull.INSTANCE);
            } else {
                names.addProperty(who[i], who[i + 1]);
                if (withArt) {
                    art.addProperty(who[i + 1], CapePngTest.cape());
                }
            }
        }
        frame.add("who", names);
        frame.add("art", art);
        book.answer(frame, textures);
    }

    private String draw(String name, int tick) {
        CapeBook.Player<String, Object> player = book.player(name);
        return player == null ? null : book.drawn(player, tick);
    }

    @Test
    void onlyRealPlayersWithMinecraftNamesCount() {
        UUID offline = UUID.nameUUIDFromBytes("OfflinePlayer:Ayse_".getBytes());
        UUID online = UUID.fromString("069a79f4-44e9-4726-a5be-fca90e38aaf5");
        UUID npc = UUID.fromString("069a79f4-44e9-2726-a5be-fca90e38aaf5");
        assertTrue(CapeBook.real("Ayse_", offline));
        assertTrue(CapeBook.real("Ayse_", online));
        assertFalse(CapeBook.real("Ayse_", npc), "a server's NPC");
        assertFalse(CapeBook.real("Ayse_", null));
        for (String name : new String[] {null, "", "ab", ".Bedrock", "Ayse Su", "Ay\u015fe", "§aMarket", "x".repeat(17)}) {
            assertFalse(CapeBook.real(name, offline), name);
        }
    }

    @Test
    void everyPlayerIsAskedAboutOnceAHundredAtATime() {
        List<String> seen = new ArrayList<>();
        for (int i = 0; i < 130; i++) {
            seen.add("Oyuncu_" + i);
        }
        // In the world and in the tab list: one player.
        seen.add("Oyuncu_0");
        List<String> first = book.look(seen);
        assertEquals(seen.subList(0, Protocol.MAX_CAPE_WHO), first);
        assertEquals(first, book.look(seen), "the ask did not go out: the same again");
        book.asked(first);
        List<String> second = book.look(seen);
        assertEquals(seen.subList(100, 130), second);
        book.asked(second);
        assertEquals(List.of(), book.look(seen));
        seen.add("Yeni_Gelen");
        assertEquals(List.of("Yeni_Gelen"), book.look(seen));
    }

    @Test
    void theOnesWhoLeftMakeRoomInAFullBook() {
        for (int i = 0; i < CapeBook.MAX_PLAYERS; i++) {
            book.look(List.of("Oyuncu_" + i));
        }
        ask("Yeni_Gelen");
        assertNotNull(book.player("Yeni_Gelen"));
        assertNull(book.player("Oyuncu_0"));
        assertNotNull(book.player("Oyuncu_" + (CapeBook.MAX_PLAYERS - 1)), "seen the last time");
    }

    @Test
    void aWholeCrewSharesOneTextureAndOnlyADrawnCapeHasOne() {
        ask("Ayse_", "Can_", "Mert");
        assertTrue(book.bare(), "nothing is known yet");
        answer(true, "Ayse_", BLUE, "Can_", BLUE, "Mert", null, "Yabanci", BLUE);
        assertFalse(book.bare());
        assertNull(book.player("Yabanci"), "nobody asked about them");
        book.tick(1, textures);
        assertEquals(List.of(), uploaded, "nobody drew it");

        assertNull(draw("Ayse_", 1), "on its way");
        assertNull(draw("Can_", 1));
        assertNull(draw("Mert", 1));
        book.tick(2, textures);
        assertEquals(List.of(BLUE), uploaded);
        assertEquals("tex-" + BLUE, draw("Ayse_", 2));
        assertEquals("tex-" + BLUE, draw("Can_", 2));
        assertNull(draw("Mert", 2));
    }

    @Test
    void aChangedListIsAskedAboutAgainAndCapesStayUntilTheAnswer() {
        ask("Ayse_", "Can_");
        answer(true, "Ayse_", BLUE, "Can_", BLUE);
        draw("Ayse_", 1);
        book.tick(1, textures);
        book.changed();
        assertEquals("tex-" + BLUE, draw("Ayse_", 2));
        assertEquals(List.of("Ayse_", "Can_"), book.look(List.of("Ayse_", "Can_")));
        answer(false, "Ayse_", null, "Can_", BLUE);
        assertNull(draw("Ayse_", 3));
        assertEquals("tex-" + BLUE, draw("Can_", 3), "the picture came before");
        answer(false, "Can_", null);
        assertTrue(book.bare());
    }

    @Test
    void aPictureNobodyDrawsGivesItsTextureBackAndComesBackByItself() {
        ask("Ayse_");
        answer(true, "Ayse_", BLUE);
        draw("Ayse_", 1);
        book.tick(1, textures);
        int later = 1 + CapeBook.IDLE_TICKS + 20;
        for (int tick = 2; tick <= later; tick++) {
            book.tick(tick, textures);
        }
        assertEquals(List.of("tex-" + BLUE), released);
        assertEquals(0, book.textures());
        assertNull(draw("Ayse_", later + 1));
        book.tick(later + 1, textures);
        assertEquals("tex-" + BLUE, draw("Ayse_", later + 2));
    }

    @Test
    void sixtyFourTexturesAtMostAndTheLongestUnseenMakesRoom() {
        int many = CapeBook.MAX_TEXTURES + 1;
        for (int i = 0; i < many; i++) {
            ask("Oyuncu_" + i);
            answer(true, "Oyuncu_" + i, sha(i));
        }
        int tick = 1;
        for (; tick <= many; tick++) {
            for (int i = 0; i < many; i++) {
                draw("Oyuncu_" + i, tick);
            }
            int before = uploaded.size();
            book.tick(tick, textures);
            assertTrue(uploaded.size() - before <= CapeBook.UPLOADS_PER_TICK);
        }
        assertEquals(CapeBook.MAX_TEXTURES, book.textures());
        assertEquals(List.of(), released, "everyone up is being drawn");
        // The first one is out of sight for a while: the last one takes its place.
        for (int end = tick + CapeBook.ROOM_TICKS + 2; tick < end; tick++) {
            for (int i = 1; i < many; i++) {
                draw("Oyuncu_" + i, tick);
            }
            book.tick(tick, textures);
        }
        assertEquals(List.of("tex-" + sha(0)), released);
        assertEquals("tex-" + sha(many - 1), draw("Oyuncu_" + (many - 1), tick));
        assertEquals(CapeBook.MAX_TEXTURES, book.textures());
    }

    @Test
    void theOldestPictureGoesAndItsWearerIsAskedAboutAgain() {
        ask("Ayse_");
        answer(true, "Ayse_", sha(0));
        draw("Ayse_", 1);
        book.tick(1, textures);
        for (int i = 1; i <= CapeBook.MAX_PICTURES; i++) {
            ask("Oyuncu_" + i);
            answer(true, "Oyuncu_" + i, sha(i));
        }
        assertEquals(CapeBook.MAX_PICTURES, book.pictures());
        assertEquals(List.of("tex-" + sha(0)), released);
        assertNull(draw("Ayse_", 2));
        assertEquals(List.of("Ayse_"), book.look(List.of("Ayse_", "Oyuncu_1")));
    }

    @Test
    void aPictureTheGameCannotReadIsTriedOnce() {
        unreadable = true;
        ask("Ayse_");
        answer(true, "Ayse_", BLUE);
        for (int tick = 1; tick < 5; tick++) {
            assertNull(draw("Ayse_", tick));
            book.tick(tick, textures);
        }
        assertEquals(List.of(BLUE), uploaded);
    }

    @Test
    void anotherServerAsksOnlyAboutThePlayersNotMetYet() {
        ask("Ayse_", "Can_");
        answer(true, "Ayse_", BLUE, "Can_", null);
        // Ayse_ is there too; she keeps her cape meanwhile.
        assertEquals(List.of("Mert"), book.look(List.of("Mert", "Ayse_")));
        draw("Ayse_", 1);
        book.tick(1, textures);
        assertEquals("tex-" + BLUE, draw("Ayse_", 2));
    }

    @Test
    void nothingStaysOnceTheLauncherIsGoneOrItsSwitchIsOff() {
        ask("Ayse_", "Can_");
        answer(true, "Ayse_", BLUE, "Can_", sha(2));
        draw("Ayse_", 1);
        book.tick(1, textures);
        draw("Can_", 2);
        book.clear(textures);
        assertEquals(List.of("tex-" + BLUE), released);
        assertTrue(book.bare());
        assertNull(book.player("Ayse_"));
        assertEquals(0, book.textures());
        assertEquals(0, book.pictures());
        book.tick(3, textures);
        assertEquals(List.of(BLUE), uploaded, "nothing waits for a texture any more");
        // Asked again once it is back; without the picture there is no cape.
        ask("Ayse_");
        answer(false, "Ayse_", BLUE);
        assertTrue(book.bare());
    }

    @Test
    void anAnswerWithAnythingElseInItChangesNothing() {
        ask("Ayse_");
        for (String frame : new String[] {
            "{\"t\":\"capes\"}",
            "{\"t\":\"capes\",\"who\":[],\"art\":1}",
            "{\"t\":\"capes\",\"who\":{\"Ayse_\":3},\"art\":{\"" + BLUE + "\":{}}}",
            "{\"t\":\"capes\",\"who\":{\"Ayse_\":\"../x\"},\"art\":{\"../x\":\"" + CapePngTest.cape() + "\"}}",
            "{\"t\":\"capes\",\"who\":{\"Ayse_\":\"" + BLUE + "\"},\"art\":{\"" + BLUE + "\":\""
                + Base64.getEncoder().encodeToString(new byte[40]) + "\"}}"}) {
            book.answer(Protocol.parse(frame), textures);
            assertTrue(book.bare(), frame);
            assertEquals(0, book.pictures(), frame);
        }
    }
}
