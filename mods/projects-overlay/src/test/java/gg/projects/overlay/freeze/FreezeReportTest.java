package gg.projects.overlay.freeze;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertTrue;

import gg.projects.overlay.freeze.FreezeReport.Facts;
import gg.projects.overlay.freeze.FreezeReport.Sample;
import java.nio.charset.StandardCharsets;
import java.util.Arrays;
import java.util.List;
import org.junit.jupiter.api.Test;

/** The text the launcher reads, to the letter: {@code crates/pl-mc/src/launch/freeze.rs} has the same one in its tests. */
class FreezeReportTest {
    private static final StackTraceElement[] NONE = {};

    private static StackTraceElement frame(String loader, String type, String method, String source, int line) {
        return new StackTraceElement(loader, null, null, type, method, source, line);
    }

    private static StackTraceElement[] times(StackTraceElement frame, int count) {
        StackTraceElement[] stack = new StackTraceElement[count];
        Arrays.fill(stack, frame);
        return stack;
    }

    @Test
    void theReportIsWhatTheLauncherReads() {
        StackTraceElement[] free = {
            frame("knot", "net.minecraft.client.Minecraft", "runTick", "Minecraft.java", 1226),
            frame("knot", "net.minecraft.client.main.Main", "main", "Main.java", 281),
        };
        StackTraceElement[] waits = {
            frame("knot", "com.example.slowmod.Sync", "take", "Sync.java", 41),
            frame("knot", "net.minecraft.client.Minecraft", "runTick", "Minecraft.java", 1226),
        };
        StackTraceElement[] owner = {
            frame("knot", "com.example.slowmod.Sync", "read", "Sync.java", -2),
            frame(null, "com.example.Late", "run", null, -1),
        };
        assertEquals("""
            Projects freeze report 1
            pid: 4711
            time: 1797530000000
            blockedMs: 12004
            recovered: false
            inWorld: true
            heapUsedMb: 1800
            heapMaxMb: 4096
            gcMs: 35
            heldMs: 0
            Sample 1 at 5003 ms:
            \tat knot//net.minecraft.client.Minecraft.runTick(Minecraft.java:1226)
            \tat knot//net.minecraft.client.main.Main.main(Main.java:281)
            Sample 2 at 12004 ms:
            State: BLOCKED
            \tat knot//com.example.slowmod.Sync.take(Sync.java:41)
            \tat knot//net.minecraft.client.Minecraft.runTick(Minecraft.java:1226)
            Owner:
            \tat knot//com.example.slowmod.Sync.read(Native Method)
            \tat com.example.Late.run(Unknown Source)
            """, FreezeReport.text(new Facts(4711, 1_797_530_000_000L, 12_004, false, true, 1_800, 4_096, 35, 0), List.of(
                new Sample(5_003, Thread.State.RUNNABLE, free, NONE),
                new Sample(12_004, Thread.State.BLOCKED, waits, owner))));
    }

    @Test
    void longStacksAndOddNamesStayUnderTheLaunchersCap() {
        String name = "a\nState: x\r\u0007" + "b".repeat(400);
        StackTraceElement odd = frame("knot", name, "run", "C.java", 1);
        Sample sample = new Sample(8_000, Thread.State.WAITING, times(odd, 900), times(odd, 900));
        String text = FreezeReport.text(new Facts(1, 1, 8_000, false, false, 1, 1, 0, 0), List.of(sample, sample, sample));
        List<String> lines = text.lines().toList();
        // The ten on top; per sample its line, the state, 60 frames, "Owner:" and 20 frames.
        assertEquals(10 + 3 * (1 + 1 + 60 + 1 + 20), lines.size());
        assertEquals(3 * 80, lines.stream().filter(line -> line.startsWith("\tat knot//a?State: x??bbb")).count());
        assertTrue(text.getBytes(StandardCharsets.UTF_8).length < 64 * 1024, "the launcher reads the whole report");
    }
}
