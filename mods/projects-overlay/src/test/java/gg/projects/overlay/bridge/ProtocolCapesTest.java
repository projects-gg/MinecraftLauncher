package gg.projects.overlay.bridge;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertTrue;

import java.util.ArrayList;
import java.util.List;
import org.junit.jupiter.api.Test;

/** Crew capes (docs/tasks/crew-cape.md, "Sözleşme 2"). */
class ProtocolCapesTest {
    @Test
    void theModSaysItDrawsThemWithItsPanelAndWithout() {
        for (boolean panel : new boolean[] {true, false}) {
            assertTrue(Protocol.hello("t", "0.1.0", "26.1.2", "tr_tr", panel).getAsJsonArray("features").toString()
                .contains("\"capes\""));
        }
    }

    @Test
    void anAskNamesAtMostAHundredAndFitsAFrame() {
        assertEquals("{\"t\":\"cape-who\",\"names\":[\"Ayse_\",\"Can\"]}",
            Protocol.capeWho(List.of("Ayse_", "Can")).toString());
        List<String> many = new ArrayList<>();
        for (int i = 0; i < 130; i++) {
            many.add(String.format("Oyuncu_%09d", i));
        }
        String full = Protocol.capeWho(many).toString();
        assertEquals(Protocol.MAX_CAPE_WHO, Protocol.parse(full).getAsJsonArray("names").size());
        assertTrue(full.length() < Protocol.MAX_OUTGOING_FRAME_BYTES);
    }
}
