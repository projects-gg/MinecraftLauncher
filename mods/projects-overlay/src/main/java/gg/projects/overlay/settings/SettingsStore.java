package gg.projects.overlay.settings;

import com.google.gson.GsonBuilder;
import com.google.gson.JsonArray;
import com.google.gson.JsonElement;
import com.google.gson.JsonObject;
import com.google.gson.JsonParseException;
import com.google.gson.JsonParser;
import com.google.gson.JsonPrimitive;
import java.io.IOException;
import java.nio.charset.StandardCharsets;
import java.nio.file.AtomicMoveNotSupportedException;
import java.nio.file.Files;
import java.nio.file.NoSuchFileException;
import java.nio.file.Path;
import java.nio.file.StandardCopyOption;
import java.util.ArrayList;
import java.util.List;
import java.util.concurrent.ExecutorService;
import java.util.concurrent.Executors;
import java.util.concurrent.RejectedExecutionException;
import java.util.concurrent.atomic.AtomicReference;
import gg.projects.overlay.state.OverlayState;
import org.slf4j.Logger;
import org.slf4j.LoggerFactory;

/**
 * Keeps {@link OverlaySettings} in {@code projects-overlay.json} at the instance root, next to
 * {@code options.txt}: that folder is shared by every Minecraft version of the instance, while
 * {@code config/} is per version. A missing, unreadable or half-written file means defaults (field by
 * field: one bad value does not lose the others). Writes go to a temporary file that replaces the old
 * one in one step, on a background thread, so the render thread never waits on the disk and a crash
 * mid-write leaves the previous file intact.
 */
public final class SettingsStore {
    public static final String FILE_NAME = "projects-overlay.json";
    static final int FORMAT = 1;
    private static final long WRITE_DELAY_MS = 300;

    private static final Logger LOG = LoggerFactory.getLogger("Projects Overlay");

    private final Path file;
    private final AtomicReference<OverlaySettings> pending = new AtomicReference<>();
    private final ExecutorService writer;
    private volatile OverlaySettings current;

    public SettingsStore(Path directory) {
        this.file = directory.resolve(FILE_NAME);
        this.current = read(file);
        this.writer = Executors.newSingleThreadExecutor(r -> {
            Thread t = new Thread(r, "Projects Overlay settings");
            t.setDaemon(true);
            return t;
        });
    }

    public Path file() {
        return file;
    }

    public OverlaySettings get() {
        return current;
    }

    /** Applies new settings at once and saves them soon (the latest of quick changes wins). */
    public void set(OverlaySettings next) {
        if (next == null || next.equals(current)) {
            return;
        }
        current = next;
        if (pending.getAndSet(next) == null) {
            try {
                writer.execute(this::flushSoon);
            } catch (RejectedExecutionException e) {
                flushPending();
            }
        }
    }

    /** A slider drag sends many values: wait a moment so only the last one is written. */
    private void flushSoon() {
        try {
            Thread.sleep(WRITE_DELAY_MS);
        } catch (InterruptedException e) {
            Thread.currentThread().interrupt();
        }
        flushPending();
    }

    /** Writes anything still pending on the calling thread (game shutdown). */
    public void close() {
        writer.shutdown();
        flushPending();
    }

    private void flushPending() {
        OverlaySettings next = pending.getAndSet(null);
        if (next != null) {
            try {
                write(file, next);
            } catch (IOException e) {
                LOG.warn("Could not save the overlay settings: {}", e.toString());
            }
        }
    }

    /** Reads settings, falling back to the default of every field that is missing or wrong. */
    public static OverlaySettings read(Path file) {
        String text;
        try {
            text = Files.readString(file, StandardCharsets.UTF_8);
        } catch (NoSuchFileException e) {
            return OverlaySettings.DEFAULTS;
        } catch (IOException e) {
            LOG.warn("Could not read the overlay settings, using defaults: {}", e.toString());
            return OverlaySettings.DEFAULTS;
        }
        return parse(text);
    }

    static OverlaySettings parse(String text) {
        JsonObject root;
        try {
            JsonElement element = JsonParser.parseString(text);
            if (!element.isJsonObject()) {
                return OverlaySettings.DEFAULTS;
            }
            root = element.getAsJsonObject();
        } catch (JsonParseException | IllegalStateException e) {
            LOG.warn("The overlay settings file is damaged, using defaults");
            return OverlaySettings.DEFAULTS;
        }
        OverlaySettings d = OverlaySettings.DEFAULTS;
        JsonObject toasts = object(root, "toasts");
        JsonObject sounds = object(root, "sounds");
        return new OverlaySettings(
            bool(toasts, "message", d.messageToasts()),
            bool(toasts, "call", d.callToasts()),
            bool(toasts, "invite", d.inviteToasts()),
            bool(toasts, "info", d.infoToasts()),
            bool(root, "showMessageText", d.showMessageText()),
            OverlaySettings.Duration.byId(string(root, "duration"), d.duration()),
            OverlaySettings.Corner.byId(string(root, "corner"), d.corner()),
            bool(root, "reduceMotion", d.reduceMotion()),
            bool(sounds, "message", d.messageSound()),
            number(sounds, "messageVolume", d.messageVolume()),
            bool(sounds, "call", d.callSound()),
            number(sounds, "callVolume", d.callVolume()),
            // F7-OPEN: the overlay key opened the panel here once (the old "hintSeen", a first-time tip long gone, is
            // not read: it never meant that).
            bool(root, "keyUsed", d.keyUsed()),
            stickers(root, "recentStickers"),
            emojis(root, "recentEmojis"),
            // VOICE-O: "Konuşanlar Gösterilsin" (a file from before voice chat has it on).
            bool(root, "showSpeakers", d.showSpeakers()),
            // OVL-SOC: the panel picker's recent emoji (a file from before it has none).
            chatEmojis(root, "recentChatEmojis"),
            // KEY-HINT: "Açma İpucu Gösterilsin" (on in a file from before it), and whether this computer's F-key needs Fn.
            bool(root, "showKeyHint", d.showKeyHint()),
            bool(root, "fnNeeded", d.fnNeeded()),
            // OVL-SOC2: the newer card kinds turned off (a file from before them shows them all).
            cardsOff(toasts));
    }

    /** OVL-SOC2: {@code toasts.off}, the newer card groups turned off; anything unknown is dropped. */
    private static java.util.List<String> cardsOff(JsonObject toasts) {
        java.util.List<String> out = new java.util.ArrayList<>();
        if (toasts != null && toasts.get("off") instanceof JsonArray list) {
            for (com.google.gson.JsonElement e : list) {
                if (e.isJsonPrimitive() && e.getAsJsonPrimitive().isString()) {
                    out.add(e.getAsString());
                }
            }
        }
        return out;
    }

    static String format(OverlaySettings s) {
        JsonObject root = new JsonObject();
        root.addProperty("version", FORMAT);
        JsonObject toasts = new JsonObject();
        toasts.addProperty("message", s.messageToasts());
        toasts.addProperty("call", s.callToasts());
        toasts.addProperty("invite", s.inviteToasts());
        toasts.addProperty("info", s.infoToasts());
        JsonArray off = new JsonArray();
        for (String group : s.cardsOff()) {
            off.add(group);
        }
        toasts.add("off", off);
        root.add("toasts", toasts);
        root.addProperty("showMessageText", s.showMessageText());
        root.addProperty("duration", s.duration().id);
        root.addProperty("corner", s.corner().id);
        root.addProperty("reduceMotion", s.reduceMotion());
        JsonObject sounds = new JsonObject();
        sounds.addProperty("message", s.messageSound());
        sounds.addProperty("messageVolume", s.messageVolume());
        sounds.addProperty("call", s.callSound());
        sounds.addProperty("callVolume", s.callVolume());
        root.add("sounds", sounds);
        root.addProperty("keyUsed", s.keyUsed());
        root.addProperty("fnNeeded", s.fnNeeded());
        root.addProperty("showKeyHint", s.showKeyHint());
        root.addProperty("showSpeakers", s.showSpeakers());
        JsonArray recent = new JsonArray();
        for (String sticker : s.recentStickers()) {
            recent.add(sticker);
        }
        root.add("recentStickers", recent);
        JsonArray emojis = new JsonArray();
        for (String emoji : s.recentEmojis()) {
            emojis.add(emoji);
        }
        root.add("recentEmojis", emojis);
        JsonArray chatEmojis = new JsonArray();
        for (String emoji : s.recentChatEmojis()) {
            chatEmojis.add(emoji);
        }
        root.add("recentChatEmojis", chatEmojis);
        return new GsonBuilder().setPrettyPrinting().create().toJson(root) + "\n";
    }

    static void write(Path file, OverlaySettings settings) throws IOException {
        Path dir = file.toAbsolutePath().getParent();
        if (dir != null) {
            Files.createDirectories(dir);
        }
        Path tmp = file.resolveSibling(file.getFileName() + ".tmp");
        Files.writeString(tmp, format(settings), StandardCharsets.UTF_8);
        try {
            Files.move(tmp, file, StandardCopyOption.REPLACE_EXISTING, StandardCopyOption.ATOMIC_MOVE);
        } catch (AtomicMoveNotSupportedException e) {
            Files.move(tmp, file, StandardCopyOption.REPLACE_EXISTING);
        }
    }

    private static JsonObject object(JsonObject o, String key) {
        JsonElement e = o.get(key);
        return e != null && e.isJsonObject() ? e.getAsJsonObject() : new JsonObject();
    }

    private static boolean bool(JsonObject o, String key, boolean fallback) {
        JsonElement e = o.get(key);
        return e instanceof JsonPrimitive p && p.isBoolean() ? p.getAsBoolean() : fallback;
    }

    private static int number(JsonObject o, String key, int fallback) {
        JsonElement e = o.get(key);
        if (e instanceof JsonPrimitive p && p.isNumber()) {
            double v = p.getAsDouble();
            if (!Double.isNaN(v) && !Double.isInfinite(v)) {
                return (int) Math.round(Math.max(-1e6, Math.min(1e6, v)));
            }
        }
        return fallback;
    }

    /** Sticker references ({@code pl1/gg}); anything else is left out. */
    private static List<String> stickers(JsonObject o, String key) {
        JsonElement e = o.get(key);
        if (e == null || !e.isJsonArray()) {
            return List.of();
        }
        List<String> out = new ArrayList<>();
        for (JsonElement item : e.getAsJsonArray()) {
            if (item instanceof JsonPrimitive p && p.isString() && OverlayState.stickerRef(p.getAsString())
                && !out.contains(p.getAsString()) && out.size() < OverlaySettings.RECENT_STICKERS) {
                out.add(p.getAsString());
            }
        }
        return out;
    }

    /** What the emoji picker wrote last (a code or a short text, at most 64 characters); anything else is left out. */
    private static List<String> emojis(JsonObject o, String key) {
        JsonElement e = o.get(key);
        if (e == null || !e.isJsonArray()) {
            return List.of();
        }
        List<String> out = new ArrayList<>();
        for (JsonElement item : e.getAsJsonArray()) {
            if (item instanceof JsonPrimitive p && p.isString() && !p.getAsString().isEmpty()
                && p.getAsString().length() <= 64 && !out.contains(p.getAsString())
                && out.size() < OverlaySettings.RECENT_EMOJIS) {
                out.add(p.getAsString());
            }
        }
        return out;
    }

    /** What the panel's emoji picker wrote last (OVL-SOC): one emoji each, at most 8 characters; anything else goes. */
    private static List<String> chatEmojis(JsonObject o, String key) {
        JsonElement e = o.get(key);
        if (e == null || !e.isJsonArray()) {
            return List.of();
        }
        List<String> out = new ArrayList<>();
        for (JsonElement item : e.getAsJsonArray()) {
            if (item instanceof JsonPrimitive p && p.isString() && !p.getAsString().isEmpty()
                && p.getAsString().length() <= 8 && !out.contains(p.getAsString())
                && out.size() < OverlaySettings.RECENT_CHAT_EMOJIS) {
                out.add(p.getAsString());
            }
        }
        return out;
    }

    private static String string(JsonObject o, String key) {
        JsonElement e = o.get(key);
        return e instanceof JsonPrimitive p && p.isString() ? p.getAsString() : "";
    }
}
