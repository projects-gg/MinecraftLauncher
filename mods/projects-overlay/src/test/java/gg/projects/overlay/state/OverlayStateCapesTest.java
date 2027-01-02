package gg.projects.overlay.state;

import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertTrue;

import gg.projects.overlay.bridge.Protocol;
import org.junit.jupiter.api.Test;

/** CREW-CAPE: the one feature of a welcome that needs no account. */
class OverlayStateCapesTest {
    private final OverlayState state = new OverlayState();

    @Test
    void capesAloneDoNotMeanSignedIn() {
        state.apply(Protocol.parse("{\"t\":\"welcome\",\"proto\":1,\"features\":[\"capes\"]}"), 1_000);
        assertFalse(state.signedIn());
        state.apply(Protocol.parse("{\"t\":\"welcome\",\"proto\":1,\"features\":[\"friends\",\"capes\"]}"), 2_000);
        assertTrue(state.signedIn());
    }
}
