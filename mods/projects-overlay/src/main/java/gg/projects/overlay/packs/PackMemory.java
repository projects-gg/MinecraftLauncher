package gg.projects.overlay.packs;

import com.google.common.hash.HashCode;
import com.google.gson.JsonArray;
import com.google.gson.JsonElement;
import com.google.gson.JsonObject;
import com.google.gson.JsonParser;
import java.io.IOException;
import java.nio.charset.StandardCharsets;
import java.nio.file.AtomicMoveNotSupportedException;
import java.nio.file.DirectoryStream;
import java.nio.file.Files;
import java.nio.file.Path;
import java.nio.file.StandardCopyOption;
import java.time.Duration;
import java.util.ArrayList;
import java.util.Comparator;
import java.util.List;
import java.util.Locale;
import java.util.Optional;
import java.util.UUID;
import java.util.regex.Pattern;
import net.minecraft.client.multiplayer.resolver.ServerAddress;

/**
 * What "Sunucuların Kaynak Paketleri Hatırlansın" keeps (PACK-MEMORY): the packs a server had the game apply, for
 * {@link #KEEP} after the last time it did. One entry per server address and game version (a server may send each
 * version its own pack): the packs in the order the server pushed them, each its id and SHA-1. No pack address, nothing
 * of the player's. A small JSON file in the game directory; the launcher's switch off deletes it.
 */
final class PackMemory {
    static final String FILE_NAME = "projects-overlay-packs.json";
    /** How long a server's packs are kept after it last had the game apply them (the owner: the last 7 days). */
    static final Duration KEEP = Duration.ofDays(7);
    /** The most servers kept (the latest stay) and packs per server: the file stays small. */
    static final int MAX_SERVERS = 16;
    static final int MAX_PACKS = 8;

    private static final int FORMAT = 1;
    private static final Pattern SHA1 = Pattern.compile("^[0-9a-f]{40}$");

    /** One pack: the server's id for it and its SHA-1 (also its name in the game's download cache). */
    record Pack(UUID id, HashCode sha1) {
    }

    /**
     * One server's packs, in the order it pushed them, and when (ms) it last had the game apply them. {@code changed}:
     * the connection before that one had others, as when a player goes back and forth between a network's servers.
     * {@code late}: the server took packs loaded as the game joined it away again, so they wait for its push.
     */
    record Server(String host, String game, long seen, List<Pack> packs, boolean changed, boolean late) {
        /** Whether a join can count on the server pushing these packs: they may load before it does. */
        boolean steady() {
            return !changed && !late;
        }
    }

    private final Path file;
    private final List<Server> servers;

    private PackMemory(Path file, List<Server> servers) {
        this.file = file;
        this.servers = servers;
    }

    /** The memory in {@code file}, without what is too old at {@code now}; empty when it is missing or unreadable. */
    static PackMemory read(Path file, long now) {
        List<Server> servers = new ArrayList<>();
        try {
            if (Files.isRegularFile(file)) {
                JsonObject root = JsonParser.parseString(Files.readString(file, StandardCharsets.UTF_8)).getAsJsonObject();
                if (root.has("version") && root.get("version").getAsInt() == FORMAT && root.has("servers")) {
                    for (JsonElement element : root.getAsJsonArray("servers")) {
                        Server server = server(element);
                        if (server != null) {
                            servers.add(server);
                        }
                    }
                }
            }
        } catch (IOException | RuntimeException e) {
            // Unreadable: the memory starts empty, and the next write replaces the file.
            servers.clear();
        }
        PackMemory memory = new PackMemory(file, servers);
        memory.prune(now);
        return memory;
    }

    private static Server server(JsonElement element) {
        try {
            JsonObject object = element.getAsJsonObject();
            String host = object.get("host").getAsString();
            String game = object.get("game").getAsString();
            long seen = object.get("seen").getAsLong();
            List<Pack> packs = new ArrayList<>();
            for (JsonElement entry : object.getAsJsonArray("packs")) {
                JsonObject pack = entry.getAsJsonObject();
                String sha1 = pack.get("sha1").getAsString();
                if (!SHA1.matcher(sha1).matches()) {
                    return null;
                }
                packs.add(new Pack(UUID.fromString(pack.get("id").getAsString()), HashCode.fromString(sha1)));
            }
            if (host.isBlank() || game.isBlank() || packs.isEmpty() || packs.size() > MAX_PACKS) {
                return null;
            }
            // Not in a file an older jar wrote, which passes over it in turn.
            return new Server(host, game, seen, List.copyOf(packs), flag(object, "changed"), flag(object, "late"));
        } catch (RuntimeException e) {
            return null;
        }
    }

    private static boolean flag(JsonObject object, String name) {
        return object.has(name) && object.get(name).getAsBoolean();
    }

    /** The packs kept for the server at {@code host} on game version {@code game}, if they are recent enough. */
    Optional<Server> find(String host, String game, long now) {
        return servers.stream().filter(s -> s.host().equals(host) && s.game().equals(game) && fresh(s, now)).findFirst();
    }

    /**
     * The server at {@code host} had the game apply {@code packs} (in push order) at {@code now}. A server with no
     * packs, or more than {@link #MAX_PACKS}, keeps nothing: there is nothing to load ahead, or too much.
     */
    void remember(String host, String game, List<Pack> packs, long now) {
        Optional<Server> before = find(host, game, now);
        boolean changed = before.map(kept -> !kept.packs().equals(packs)).orElse(false);
        boolean late = before.map(Server::late).orElse(false);
        forget(host, game);
        if (!packs.isEmpty() && packs.size() <= MAX_PACKS) {
            servers.add(0, new Server(host, game, now, List.copyOf(packs), changed, late));
        }
        prune(now);
    }

    /** The server at {@code host} took packs away that were loaded as the game joined it: they wait for its push. */
    void waitForPush(String host, String game) {
        servers.replaceAll(s -> s.host().equals(host) && s.game().equals(game)
            ? new Server(s.host(), s.game(), s.seen(), s.packs(), s.changed(), true) : s);
    }

    /** Nothing is kept for the server at {@code host} on {@code game} any more. */
    void forget(String host, String game) {
        servers.removeIf(s -> s.host().equals(host) && s.game().equals(game));
    }

    /** Every server kept, latest first. */
    List<Server> servers() {
        return List.copyOf(servers);
    }

    /** Writes the memory (a whole new file, then moved in place; two games on one folder: the last write wins). */
    void write() throws IOException {
        JsonArray list = new JsonArray();
        for (Server server : servers) {
            JsonObject object = new JsonObject();
            object.addProperty("host", server.host());
            object.addProperty("game", server.game());
            object.addProperty("seen", server.seen());
            JsonArray packs = new JsonArray();
            for (Pack pack : server.packs()) {
                JsonObject entry = new JsonObject();
                entry.addProperty("id", pack.id().toString());
                entry.addProperty("sha1", pack.sha1().toString());
                packs.add(entry);
            }
            object.add("packs", packs);
            if (server.changed()) {
                object.addProperty("changed", true);
            }
            if (server.late()) {
                object.addProperty("late", true);
            }
            list.add(object);
        }
        JsonObject root = new JsonObject();
        root.addProperty("version", FORMAT);
        root.add("servers", list);
        Path dir = file.toAbsolutePath().getParent();
        if (dir == null) {
            throw new IOException("No folder for " + file);
        }
        Files.createDirectories(dir);
        // A file of its own for each write: two games on one folder do not write into each other's.
        Path tmp = Files.createTempFile(dir, file.getFileName() + ".", ".tmp");
        try {
            Files.writeString(tmp, root.toString(), StandardCharsets.UTF_8);
            try {
                Files.move(tmp, file, StandardCopyOption.REPLACE_EXISTING, StandardCopyOption.ATOMIC_MOVE);
            } catch (AtomicMoveNotSupportedException e) {
                Files.move(tmp, file, StandardCopyOption.REPLACE_EXISTING);
            }
        } finally {
            Files.deleteIfExists(tmp);
        }
    }

    /** The launcher's switch is off: nothing is kept. */
    static void erase(Path file) {
        try {
            Files.deleteIfExists(file);
            Path dir = file.toAbsolutePath().getParent();
            if (dir != null && Files.isDirectory(dir)) {
                // Writes a game did not finish (a file of its own for each).
                try (DirectoryStream<Path> left = Files.newDirectoryStream(dir, file.getFileName() + ".*tmp")) {
                    for (Path tmp : left) {
                        Files.deleteIfExists(tmp);
                    }
                }
            }
        } catch (IOException e) {
            // Tried again at the next start.
        }
    }

    /**
     * A server address as the memory keys it: its host in lower case and its port ({@code play.projects.gg:25565}), so
     * the address the game joins and the one in its server list meet however they are written.
     */
    static String host(String address) {
        ServerAddress parsed = ServerAddress.parseString(address.strip());
        return parsed.getHost().toLowerCase(Locale.ROOT) + ":" + parsed.getPort();
    }

    private void prune(long now) {
        servers.removeIf(s -> !fresh(s, now));
        servers.sort(Comparator.comparingLong(Server::seen).reversed());
        while (servers.size() > MAX_SERVERS) {
            servers.remove(servers.size() - 1);
        }
    }

    /** Applied within {@link #KEEP} of {@code now} (a clock set back by more than that drops it too). */
    private static boolean fresh(Server server, long now) {
        long age = now - server.seen();
        return age <= KEEP.toMillis() && age >= -KEEP.toMillis();
    }
}
