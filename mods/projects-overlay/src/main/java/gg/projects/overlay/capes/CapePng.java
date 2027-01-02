package gg.projects.overlay.capes;

import java.nio.ByteBuffer;
import java.util.Base64;

/** A cape's picture as the launcher sends it: checked before anything is decoded. */
final class CapePng {
    static final int WIDTH = 64;
    static final int HEIGHT = 32;
    /** A picture's bytes at most (the launcher's own limit). */
    static final int MAX_BYTES = 8 * 1024;
    private static final int MAX_CHARS = (MAX_BYTES + 2) / 3 * 4;
    private static final int SHA_CHARS = 16;
    private static final long SIGNATURE = 0x89504E470D0A1A0AL;
    private static final int HEADER = 0x49484452; // IHDR
    /** The signature, and the header's length, name, width and height. */
    private static final int HEADER_END = 24;

    private CapePng() {
    }

    /** The PNG's bytes, or null for anything but a 64 × 32 PNG within the limit. */
    static byte[] read(String base64) {
        if (base64 == null || base64.length() > MAX_CHARS) {
            return null;
        }
        byte[] png;
        try {
            png = Base64.getDecoder().decode(base64);
        } catch (IllegalArgumentException e) {
            return null;
        }
        if (png.length <= HEADER_END || png.length > MAX_BYTES) {
            return null;
        }
        ByteBuffer b = ByteBuffer.wrap(png);
        boolean cape = b.getLong(0) == SIGNATURE && b.getInt(12) == HEADER && b.getInt(16) == WIDTH
            && b.getInt(20) == HEIGHT;
        return cape ? png : null;
    }

    /** A picture's name: part of its texture's path, so nothing but the digits it always is. */
    static boolean validSha(String sha) {
        if (sha.length() != SHA_CHARS) {
            return false;
        }
        for (int i = 0; i < SHA_CHARS; i++) {
            char c = sha.charAt(i);
            if ((c < '0' || c > '9') && (c < 'a' || c > 'f')) {
                return false;
            }
        }
        return true;
    }
}
