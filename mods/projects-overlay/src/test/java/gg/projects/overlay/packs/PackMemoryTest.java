package gg.projects.overlay.packs;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertTrue;

import com.google.common.hash.HashCode;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.List;
import java.util.UUID;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;

/** PACK-MEMORY: what is kept of the servers' packs, and for how long. */
class PackMemoryTest {
    private static final String HOST = "play.projects.gg:25565";
    private static final long NOW = 1_764_800_000_000L;
    private static final long DAY = 86_400_000L;
    private static final PackMemory.Pack A =
        new PackMemory.Pack(PackGame.PACK, HashCode.fromString("0123456789abcdef0123456789abcdef01234567"));
    private static final PackMemory.Pack B =
        new PackMemory.Pack(PackGame.OTHER, HashCode.fromString("89abcdef0123456789abcdef0123456789abcdef"));

    @TempDir
    Path dir;

    private Path file() {
        return dir.resolve(PackMemory.FILE_NAME);
    }

    @Test
    void aServersPacksAreKeptSevenDaysForEachGameVersion() throws Exception {
        PackMemory memory = PackMemory.read(file(), NOW);
        memory.remember(HOST, "26.1.2", List.of(A, B), NOW);
        memory.remember(HOST, "26.3", List.of(B), NOW);
        memory.write();

        PackMemory again = PackMemory.read(file(), NOW + 7 * DAY);
        assertEquals(List.of(A, B), again.find(HOST, "26.1.2", NOW + 7 * DAY).orElseThrow().packs());
        assertEquals(List.of(B), again.find(HOST, "26.3", NOW + 7 * DAY).orElseThrow().packs());
        assertTrue(again.find(HOST, "26.2", NOW).isEmpty());
        assertTrue(again.find("mc.example.org:25565", "26.1.2", NOW).isEmpty());

        assertTrue(PackMemory.read(file(), NOW + 7 * DAY + 1).servers().isEmpty());
        assertTrue(again.find(HOST, "26.1.2", NOW + 8 * DAY).isEmpty());
    }

    @Test
    void joiningAgainRenewsAndReplaces() {
        PackMemory memory = PackMemory.read(file(), NOW);
        memory.remember(HOST, "26.1.2", List.of(A), NOW);
        memory.remember(HOST, "26.1.2", List.of(B), NOW + 6 * DAY);
        assertEquals(1, memory.servers().size());
        assertEquals(List.of(B), memory.find(HOST, "26.1.2", NOW + 12 * DAY).orElseThrow().packs());
    }

    @Test
    void noPacksOrTooManyKeepNothing() {
        PackMemory memory = PackMemory.read(file(), NOW);
        memory.remember(HOST, "26.1.2", List.of(A), NOW);
        memory.remember(HOST, "26.1.2", List.of(), NOW);
        assertTrue(memory.servers().isEmpty());

        List<PackMemory.Pack> many = java.util.stream.IntStream.rangeClosed(0, PackMemory.MAX_PACKS)
            .mapToObj(i -> new PackMemory.Pack(UUID.randomUUID(), A.sha1())).toList();
        memory.remember(HOST, "26.1.2", many, NOW);
        assertTrue(memory.servers().isEmpty());
    }

    @Test
    void theLatestServersStay() {
        PackMemory memory = PackMemory.read(file(), NOW);
        for (int i = 0; i <= PackMemory.MAX_SERVERS; i++) {
            memory.remember("server" + i + ".example:25565", "26.1.2", List.of(A), NOW + i);
        }
        assertEquals(PackMemory.MAX_SERVERS, memory.servers().size());
        assertTrue(memory.find("server0.example:25565", "26.1.2", NOW).isEmpty());
        assertFalse(memory.find("server1.example:25565", "26.1.2", NOW).isEmpty());
    }

    @Test
    void anUnreadableOrForeignFileStartsEmpty() throws Exception {
        Files.writeString(file(), "not json", StandardCharsets.UTF_8);
        assertTrue(PackMemory.read(file(), NOW).servers().isEmpty());

        Files.writeString(file(), "{\"version\":2,\"servers\":[]}", StandardCharsets.UTF_8);
        assertTrue(PackMemory.read(file(), NOW).servers().isEmpty());

        // A bad entry is left out, the good ones stay.
        Files.writeString(file(), "{\"version\":1,\"servers\":["
            + "{\"host\":\"bad.example:25565\",\"game\":\"26.1.2\",\"seen\":" + NOW
            + ",\"packs\":[{\"id\":\"" + A.id() + "\",\"sha1\":\"XYZ\"}]},"
            + "{\"host\":\"" + HOST + "\",\"game\":\"26.1.2\",\"seen\":" + NOW
            + ",\"packs\":[{\"id\":\"" + A.id() + "\",\"sha1\":\"" + A.sha1() + "\"}]}]}", StandardCharsets.UTF_8);
        PackMemory memory = PackMemory.read(file(), NOW);
        assertEquals(1, memory.servers().size());
        assertEquals(List.of(A), memory.find(HOST, "26.1.2", NOW).orElseThrow().packs());
    }

    @Test
    void theLaunchersOffErasesIt() throws Exception {
        PackMemory memory = PackMemory.read(file(), NOW);
        memory.remember(HOST, "26.1.2", List.of(A), NOW);
        memory.write();
        assertTrue(Files.exists(file()));
        PackMemory.erase(file());
        assertFalse(Files.exists(file()));
    }

    @Test
    void addressesMeetHoweverTheyAreWritten() {
        assertEquals(HOST, PackMemory.host("play.projects.gg"));
        assertEquals(HOST, PackMemory.host(" Play.Projects.GG:25565 "));
        assertEquals("1.2.3.4:25570", PackMemory.host("1.2.3.4:25570"));
    }
}
