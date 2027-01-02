package gg.projects.overlay.capes;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertNotNull;
import static org.junit.jupiter.api.Assertions.assertNull;
import static org.junit.jupiter.api.Assertions.assertTrue;

import java.nio.ByteBuffer;
import java.util.Base64;
import org.junit.jupiter.api.Test;

/** CREW-CAPE: what is looked at before a picture is decoded. */
class CapePngTest {
    /** A PNG's start with this size, {@code bytes} long. */
    private static String png(int width, int height, int bytes) {
        ByteBuffer b = ByteBuffer.allocate(bytes);
        b.putLong(0x89504E470D0A1A0AL).putInt(13).putInt(0x49484452).putInt(width).putInt(height);
        return Base64.getEncoder().encodeToString(b.array());
    }

    static String cape() {
        return png(64, 32, 60);
    }

    @Test
    void onlyASmallPngOfACapesSizeIsRead() {
        assertEquals(60, CapePng.read(cape()).length);
        assertNotNull(CapePng.read(png(64, 32, CapePng.MAX_BYTES)));
        assertNull(CapePng.read(png(64, 32, CapePng.MAX_BYTES + 1)));
        assertNull(CapePng.read(png(64, 64, 60)));
        assertNull(CapePng.read(png(4096, 2048, 60)), "a small file can hold a huge picture");
        assertNull(CapePng.read(Base64.getEncoder().encodeToString(new byte[60])));
        assertNull(CapePng.read("iVBO"));
        assertNull(CapePng.read("not base64"));
        assertNull(CapePng.read(null));
    }

    @Test
    void aPicturesNameIsSixteenHexDigits() {
        assertTrue(CapePng.validSha("0123456789abcdef"));
        assertFalse(CapePng.validSha("0123456789ABCDEF"));
        assertFalse(CapePng.validSha("0123456789abcde"));
        assertFalse(CapePng.validSha("../../../../skin"));
    }
}
