package gg.projects.overlay.packs;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertTrue;

import java.io.IOException;
import java.io.OutputStream;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.Collections;
import java.util.List;
import java.util.zip.ZipEntry;
import java.util.zip.ZipFile;
import java.util.zip.ZipOutputStream;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;

/** PACK-ALL: a folder's entries of a zipped pack, looked up instead of searched for. */
class ZipIndexTest {
    @TempDir
    Path folder;

    private static final List<String> NAMES = List.of(
        "pack.mcmeta",
        "assets/minecraft/textures/item/stick.png",
        "assets/minecraft/",
        "assets/minecraft/font/",
        "assets/minecraft/font/uniform.json",
        "assets/minecraft/fonts/odd.json",
        "assets/minecraft/font/default.json",
        "assets/minecraft/font.json",
        "assets/minecraft2/font/other.json",
        "overlay_26/assets/minecraft/font/default.json",
        "assets/minecraft/font/include/space.json",
        "assets/zephyr/font/glyphs.json",
        "assets/minecraft/font/\u011f.json",
        "assets/minecraft/font0/zero.json");

    private ZipFile zip() throws IOException {
        Path file = folder.resolve("pack.zip");
        try (OutputStream out = Files.newOutputStream(file); ZipOutputStream zip = new ZipOutputStream(out)) {
            for (String name : NAMES) {
                zip.putNextEntry(new ZipEntry(name));
                if (!name.endsWith("/")) {
                    zip.write(name.getBytes(StandardCharsets.UTF_8));
                }
                zip.closeEntry();
            }
        }
        return new ZipFile(file.toFile());
    }

    /** What the game keeps of the whole zip for a folder, in its order. */
    private static List<String> searched(ZipFile zip, String prefix) {
        return Collections.list(zip.entries()).stream().map(ZipEntry::getName).filter(name -> name.startsWith(prefix)).toList();
    }

    private static List<String> found(ZipFile zip, String prefix) {
        return Collections.list(ZipIndex.under(zip, prefix)).stream().map(ZipEntry::getName).toList();
    }

    @Test
    void aFolderIsWhatTheGameWouldFindInTheSameOrder() throws IOException {
        try (ZipFile zip = zip()) {
            for (String prefix : List.of("assets/minecraft/font/", "assets/minecraft/", "assets/zephyr/font/",
                "overlay_26/assets/minecraft/font/", "assets/minecraft/textures/", "assets/", "")) {
                assertEquals(searched(zip, prefix), found(zip, prefix), prefix);
            }
            assertEquals(
                List.of("assets/minecraft/font/", "assets/minecraft/font/uniform.json", "assets/minecraft/font/default.json",
                    "assets/minecraft/font/include/space.json", "assets/minecraft/font/\u011f.json"),
                found(zip, "assets/minecraft/font/"));
        }
    }

    @Test
    void aFolderThePackDoesNotHaveIsEmpty() throws IOException {
        try (ZipFile zip = zip()) {
            assertTrue(found(zip, "assets/minecraft/sounds/").isEmpty());
            assertTrue(found(zip, "zzz/").isEmpty());
            assertTrue(found(zip, "a/").isEmpty());
        }
    }

    @Test
    void itsEntriesRead() throws IOException {
        try (ZipFile zip = zip()) {
            ZipEntry entry = ZipIndex.under(zip, "assets/zephyr/font/").nextElement();
            assertEquals("assets/zephyr/font/glyphs.json",
                new String(zip.getInputStream(entry).readAllBytes(), StandardCharsets.UTF_8));
        }
    }
}
