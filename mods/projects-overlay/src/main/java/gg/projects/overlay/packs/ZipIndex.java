package gg.projects.overlay.packs;

import com.google.common.collect.MapMaker;
import java.util.Arrays;
import java.util.Collections;
import java.util.Comparator;
import java.util.Enumeration;
import java.util.List;
import java.util.Map;
import java.util.zip.ZipEntry;
import java.util.zip.ZipFile;

/**
 * Part of "Hızlı Kaynak Paketi Yükleme" (PACK-ALL): the game finds a folder's files in a zipped pack by going through
 * every entry of the zip, and a reload asks that for each kind of resource in each namespace: with a server's pack of
 * thousands of files it was more than half of the reload's work. Here a zip's entries are read once and sorted by name,
 * and a folder's are found by looking it up. The game still reads the answer itself: it gets the entries it would have
 * kept, in the zip's own order.
 */
public final class ZipIndex {
    /** By the open zip itself: an index goes with it. */
    private static final Map<ZipFile, ZipIndex> INDEXES = new MapMaker().weakKeys().makeMap();

    /** An entry and its place in the zip. */
    private record Placed(String name, ZipEntry entry, int place) {
    }

    private final Placed[] byName;

    private ZipIndex(List<? extends ZipEntry> entries) {
        byName = new Placed[entries.size()];
        for (int i = 0; i < byName.length; i++) {
            ZipEntry entry = entries.get(i);
            byName[i] = new Placed(entry.getName(), entry, i);
        }
        Arrays.sort(byName, Comparator.comparing(Placed::name));
    }

    /** {@code zip}'s entries whose names start with {@code prefix}, in the zip's order. */
    public static Enumeration<? extends ZipEntry> under(ZipFile zip, String prefix) {
        return Collections.enumeration(
            INDEXES.computeIfAbsent(zip, open -> new ZipIndex(Collections.list(open.entries()))).under(prefix));
    }

    private List<ZipEntry> under(String prefix) {
        int from = 0;
        int to = byName.length;
        while (from < to) {
            int middle = (from + to) >>> 1;
            if (byName[middle].name().compareTo(prefix) < 0) {
                from = middle + 1;
            } else {
                to = middle;
            }
        }
        int end = from;
        while (end < byName.length && byName[end].name().startsWith(prefix)) {
            end++;
        }
        return Arrays.stream(byName, from, end).sorted(Comparator.comparingInt(Placed::place)).map(Placed::entry).toList();
    }
}
