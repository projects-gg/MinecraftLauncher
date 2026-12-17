package gg.projects.overlay.packs;

import static org.junit.jupiter.api.Assertions.assertEquals;

import com.google.common.hash.HashCode;
import java.net.URI;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.HashMap;
import java.util.List;
import java.util.Map;
import java.util.Set;
import java.util.UUID;
import java.util.function.Predicate;
import net.minecraft.client.resources.server.PackLoadFeedback;
import net.minecraft.client.resources.server.PackReloadConfig;
import net.minecraft.client.resources.server.ServerPackManager;

// DownloadQueue moved from the second package to the first in 26.4.
import net.minecraft.client.resources.server.*;
import net.minecraft.server.packs.*;

/**
 * The game's own server pack manager with what it does outside recorded instead of done: its downloads, its resource
 * reloads and its answers to the server. Pushes go through the mod's answer first, as in the game.
 */
final class PackGame {
    static final UUID PACK = UUID.fromString("3c6f8a52-1d0e-4b7a-9f21-6a5e0c4d8b17");
    static final UUID OTHER = UUID.fromString("9d2e4f60-7a1b-4c3d-8e5f-0a1b2c3d4e5f");
    static final HashCode SHA1 = HashCode.fromString("0123456789abcdef0123456789abcdef01234567");
    static final HashCode NEWER = HashCode.fromString("89abcdef0123456789abcdef0123456789abcdef");

    final List<String> said = new ArrayList<>();
    /** Every download batch the manager asked for. */
    final List<Map<UUID, DownloadQueue.DownloadRequest>> asked = new ArrayList<>();
    /** The batches not finished yet, each finishing with a file for every pack it asked for. */
    final List<Runnable> downloading = new ArrayList<>();
    final List<PackReloadConfig.Callbacks> reloads = new ArrayList<>();
    final ServerPackManager manager;
    /** The server packs the game's resources have selected (the game's pack repository): all of them by default. */
    Predicate<UUID> selected = id -> true;

    PackGame() {
        // A game of its own: nothing held from another test's.
        SamePack.forgetPopped();
        PackLoadFeedback feedback = new PackLoadFeedback() {
            @Override
            public void reportUpdate(UUID id, PackLoadFeedback.Update update) {
                said.add(name(id) + " " + update);
            }

            @Override
            public void reportFinalResult(UUID id, PackLoadFeedback.FinalResult result) {
                said.add(name(id) + " " + result);
            }
        };
        manager = new ServerPackManager(
            (requests, output) -> {
                asked.add(requests);
                downloading.add(() -> output.accept(cached(requests)));
            },
            feedback,
            reloads::add,
            () -> {
            },
            ServerPackManager.PackPromptStatus.ALLOWED);
    }

    private static DownloadQueue.BatchResult cached(Map<UUID, DownloadQueue.DownloadRequest> requests) {
        Map<UUID, Path> files = new HashMap<>();
        for (UUID id : requests.keySet()) {
            files.put(id, downloadedFile(id));
        }
        return new DownloadQueue.BatchResult(files, Set.of());
    }

    /** Where a download of pack {@code id} lands here. */
    static Path downloadedFile(UUID id) {
        return Path.of("downloads", id.toString(), "pack.zip");
    }

    /** The server pushes a pack the way the game handles it with the mod: the mod's answer first. */
    void push(UUID id, HashCode hash) throws Exception {
        if (!answer(id, hash)) {
            manager.pushPack(id, URI.create("https://packs.example/" + id).toURL(), hash);
        }
        manager.tick();
    }

    boolean answer(UUID id, HashCode hash) {
        return SamePack.answer(manager, id, hash, selected);
    }

    /** Every download under way finishes (from the game's cache). */
    void downloaded() {
        List<Runnable> finishing = List.copyOf(downloading);
        downloading.clear();
        finishing.forEach(Runnable::run);
        manager.tick();
    }

    /** The resource reloads the game started succeed. */
    void reloaded() {
        List<PackReloadConfig.Callbacks> started = List.copyOf(reloads);
        reloads.clear();
        started.forEach(PackReloadConfig.Callbacks::onSuccess);
        manager.tick();
    }

    /** A pack pushed, downloaded and applied, the way a server's first push ends. */
    PackGame applied(UUID id, HashCode hash) throws Exception {
        push(id, hash);
        downloaded();
        reloaded();
        assertEquals(List.of(name(id) + " ACCEPTED", name(id) + " DOWNLOADED", name(id) + " APPLIED"), said);
        said.clear();
        return this;
    }

    /** What the player's leaving does to the packs (DownloadedPackSource.cleanupAfterDisconnect). */
    void left() {
        manager.popAll();
        manager.resetPromptStatus();
        manager.tick();
    }

    /** The server takes pack {@code id} away (null: all of them), the way the game handles its pop with the mod. */
    void pop(UUID id) {
        List<Object> applied = SamePack.beforePop(manager);
        if (id == null) {
            manager.popAll();
        } else {
            manager.popPack(id);
        }
        SamePack.popped(manager, applied);
        manager.tick();
    }

    /** {@code ticks} client ticks pass for the packs a server's pop took. */
    void ticks(int ticks) {
        for (int i = 0; i < ticks; i++) {
            SamePack.ticked();
        }
        manager.tick();
    }

    /** The files the only reload started loads, in order. */
    List<Path> loading() {
        assertEquals(1, reloads.size());
        return reloads.get(0).packsToLoad().stream().map(PackReloadConfig.IdAndPath::path).toList();
    }

    static String name(UUID id) {
        return id.equals(PACK) ? "pack" : "other";
    }
}
