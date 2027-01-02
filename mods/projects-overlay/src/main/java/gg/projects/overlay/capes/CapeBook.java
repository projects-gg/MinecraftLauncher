package gg.projects.overlay.capes;

import com.google.gson.JsonElement;
import com.google.gson.JsonObject;
import com.google.gson.JsonPrimitive;
import gg.projects.overlay.bridge.Protocol;
import gg.projects.overlay.host.Names;
import java.util.ArrayList;
import java.util.HashMap;
import java.util.Iterator;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import java.util.UUID;

/**
 * Who wears which crew cape (CREW-CAPE), without Minecraft: the players to ask the launcher about, its answers, the
 * pictures it sent and which of them are on the GPU. {@link Capes} brings the players seen, sends the asks and owns the
 * textures ({@code T}) and the skins with a cape on ({@code S}). Render thread only. Times are client ticks.
 */
final class CapeBook<T, S> {
    /** Players remembered at most, with or without a cape. */
    static final int MAX_PLAYERS = 2048;
    /**
     * Pictures kept at most. The launcher sends each one once a connection and forgets past 256 of them, so this many
     * always holds the ones it counts as sent.
     */
    static final int MAX_PICTURES = 320;
    /** Pictures on the GPU at most. */
    static final int MAX_TEXTURES = 64;
    /** A picture nobody drew this long gives its texture back. */
    static final int IDLE_TICKS = 60 * 20;
    /** With every place taken, one not drawn this long makes room for one that is. */
    static final int ROOM_TICKS = 2 * 20;
    /** Pictures uploaded in one tick at most. */
    static final int UPLOADS_PER_TICK = 2;

    /** Puts a picture on the GPU and takes it off. */
    interface Textures<T> {
        /** The texture, or null for a picture that cannot be read: it is not tried again. */
        T upload(String sha, byte[] png);

        void release(T texture);
    }

    /** One cape's picture, shared by everyone who wears it. */
    static final class Picture<T> {
        private final String sha;
        private final byte[] png;
        private T texture;
        private int drawnAt;
        private boolean waiting;
        private boolean unreadable;

        private Picture(String sha, byte[] png) {
            this.sha = sha;
            this.png = png;
        }
    }

    /** One player: what the launcher said about them, and the skin with the cape on as it was drawn last. */
    static final class Player<T, S> {
        private Picture<T> cape;
        private boolean asked;
        private int seenAt;
        /** The game's own skin {@link #dressed} was made from, and the cape on it. */
        S skin;
        T with;
        S dressed;
    }

    private final Map<String, Player<T, S>> players = new HashMap<>();
    /** By name, the oldest first. */
    private final Map<String, Picture<T>> pictures = new LinkedHashMap<>();
    private final List<Picture<T>> uploaded = new ArrayList<>();
    private final List<Picture<T>> waiting = new ArrayList<>();
    private int wearing;
    private int looks;

    /** A player the launcher can know: a real one (a server's NPC has a version 2 id) with a Minecraft name. */
    static boolean real(String name, UUID id) {
        return id != null && id.version() != 2 && Names.valid(name);
    }

    // ---- Drawing ----------------------------------------------------------------------------------------------

    /** Nobody known wears a cape: there is nothing to look up. */
    boolean bare() {
        return wearing == 0;
    }

    Player<T, S> player(String name) {
        return players.get(name);
    }

    /** The cape {@code player} wears, ready to draw now; null without one or while it is not on the GPU yet. */
    T drawn(Player<T, S> player, int tick) {
        Picture<T> cape = player.cape;
        if (cape == null) {
            return null;
        }
        cape.drawnAt = tick;
        if (cape.texture == null && !cape.waiting && !cape.unreadable) {
            cape.waiting = true;
            waiting.add(cape);
        }
        return cape.texture;
    }

    // ---- Asking -----------------------------------------------------------------------------------------------

    /**
     * The players seen now, those in the world first: who of them to ask about, {@link Protocol#MAX_CAPE_WHO} at most.
     * They are asked again the next time unless {@link #asked} says the ask went out.
     */
    List<String> look(List<String> seen) {
        looks++;
        List<String> ask = new ArrayList<>();
        for (String name : seen) {
            Player<T, S> player = players.get(name);
            if (player == null) {
                if (players.size() >= MAX_PLAYERS && !forgetUnseen()) {
                    continue;
                }
                player = new Player<>();
                players.put(name, player);
            }
            boolean again = player.seenAt == looks;
            player.seenAt = looks;
            if (!player.asked && !again && ask.size() < Protocol.MAX_CAPE_WHO) {
                ask.add(name);
            }
        }
        return ask;
    }

    void asked(List<String> names) {
        for (String name : names) {
            Player<T, S> player = players.get(name);
            if (player != null) {
                player.asked = true;
            }
        }
    }

    /** Drops the players who were not there the last time either; whether that made room. */
    private boolean forgetUnseen() {
        players.values().removeIf(player -> {
            if (player.seenAt >= looks - 1) {
                return false;
            }
            wear(player, null);
            return true;
        });
        return players.size() < MAX_PLAYERS;
    }

    // ---- Answers ----------------------------------------------------------------------------------------------

    /** The launcher's {@code capes}: the new pictures, then who wears what. */
    void answer(JsonObject frame, Textures<T> textures) {
        if (frame.get("art") instanceof JsonObject art) {
            for (Map.Entry<String, JsonElement> e : art.entrySet()) {
                byte[] png = CapePng.read(text(e.getValue()));
                if (png != null && CapePng.validSha(e.getKey())) {
                    put(e.getKey(), png, textures);
                }
            }
        }
        if (frame.get("who") instanceof JsonObject who) {
            for (Map.Entry<String, JsonElement> e : who.entrySet()) {
                Player<T, S> player = players.get(e.getKey());
                if (player != null) {
                    String sha = text(e.getValue());
                    wear(player, sha == null ? null : pictures.get(sha));
                }
            }
        }
    }

    private static String text(JsonElement e) {
        return e instanceof JsonPrimitive p && p.isString() ? p.getAsString() : null;
    }

    private void put(String sha, byte[] png, Textures<T> textures) {
        Picture<T> known = pictures.remove(sha);
        // The same name is the same picture: only its place in the order is new.
        pictures.put(sha, known != null ? known : new Picture<>(sha, png));
        if (pictures.size() > MAX_PICTURES) {
            Iterator<Picture<T>> oldest = pictures.values().iterator();
            Picture<T> gone = oldest.next();
            oldest.remove();
            for (Player<T, S> player : players.values()) {
                if (player.cape == gone) {
                    // Asked about again the next time they are seen: the launcher sends the picture anew.
                    wear(player, null);
                    player.asked = false;
                }
            }
            takeDown(gone, textures);
            uploaded.remove(gone);
            waiting.remove(gone);
        }
    }

    private void wear(Player<T, S> player, Picture<T> cape) {
        if (player.cape != null) {
            wearing--;
        }
        player.cape = cape;
        if (cape != null) {
            wearing++;
        } else {
            player.skin = null;
            player.with = null;
            player.dressed = null;
        }
    }

    /** Who wears what changed: everyone is asked about again when seen, and keeps their cape until the answer. */
    void changed() {
        for (Player<T, S> player : players.values()) {
            player.asked = false;
        }
    }

    // ---- Textures ---------------------------------------------------------------------------------------------

    /** Puts up the pictures drawn without one, a few a tick, and takes down those nobody drew for long. */
    void tick(int tick, Textures<T> textures) {
        if (!uploaded.isEmpty() && tick % 20 == 0) {
            uploaded.removeIf(picture -> {
                boolean idle = tick - picture.drawnAt > IDLE_TICKS;
                if (idle) {
                    takeDown(picture, textures);
                }
                return idle;
            });
        }
        for (int n = 0; n < UPLOADS_PER_TICK && !waiting.isEmpty(); n++) {
            Picture<T> next = waiting.removeFirst();
            next.waiting = false;
            if (uploaded.size() >= MAX_TEXTURES && !makeRoom(tick, textures)) {
                // Everyone with a cape up is being drawn: whoever still has none asks again when drawn.
                continue;
            }
            next.texture = textures.upload(next.sha, next.png);
            if (next.texture == null) {
                next.unreadable = true;
            } else {
                uploaded.add(next);
            }
        }
    }

    private boolean makeRoom(int tick, Textures<T> textures) {
        Picture<T> oldest = null;
        for (Picture<T> picture : uploaded) {
            if (oldest == null || picture.drawnAt - oldest.drawnAt < 0) {
                oldest = picture;
            }
        }
        if (oldest == null || tick - oldest.drawnAt <= ROOM_TICKS) {
            return false;
        }
        takeDown(oldest, textures);
        uploaded.remove(oldest);
        return true;
    }

    private void takeDown(Picture<T> picture, Textures<T> textures) {
        if (picture.texture != null) {
            textures.release(picture.texture);
            picture.texture = null;
        }
    }

    // ---- The end ----------------------------------------------------------------------------------------------

    /**
     * The game left Projects: the players and the textures go. The pictures themselves stay (about a kilobyte each): the
     * launcher sends them once a connection.
     */
    void left(Textures<T> textures) {
        players.clear();
        wearing = 0;
        for (Picture<T> picture : uploaded) {
            takeDown(picture, textures);
        }
        uploaded.clear();
        for (Picture<T> picture : waiting) {
            picture.waiting = false;
        }
        waiting.clear();
    }

    /** The launcher is gone or its switch is off: nothing stays. */
    void clear(Textures<T> textures) {
        left(textures);
        pictures.clear();
    }

    boolean knowsNobody() {
        return players.isEmpty();
    }

    int pictures() {
        return pictures.size();
    }

    int textures() {
        return uploaded.size();
    }
}
