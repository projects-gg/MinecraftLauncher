package gg.projects.overlay.freeze;

import static org.junit.jupiter.api.Assertions.assertEquals;

import gg.projects.overlay.freeze.Standstill.Step;
import java.util.ArrayList;
import java.util.List;
import org.junit.jupiter.api.Test;

/** FREEZE's rules: when a game counts as frozen, when it is looked at, and what does not count. */
class StandstillTest {
    /** The clock may stand anywhere, below zero too. */
    private static final long T0 = -1_000_000;

    private final Standstill standstill = new Standstill();

    /** Looks once a second from {@code from} to {@code to} at a game {@code progress} far; the times that asked for a sample. */
    private List<Long> standing(long from, long to, long progress) {
        List<Long> sampled = new ArrayList<>();
        for (long now = from; now <= to; now += 1_000) {
            Step step = standstill.look(T0 + now, progress, 0);
            if (step == Step.SAMPLE) {
                sampled.add(now);
            } else {
                assertEquals(Step.NONE, step, "at " + now);
            }
        }
        return sampled;
    }

    @Test
    void aGameThatMovesIsNeverSampled() {
        for (int second = 0; second < 600; second++) {
            assertEquals(Step.NONE, standstill.look(T0 + second * 1_000L, second, 0));
        }
    }

    @Test
    void aFrozenGameIsSampledAtFiveTenAndTwentySeconds() {
        assertEquals(List.of(5_000L, 10_000L, 20_000L), standing(0, 300_000, 7));
        assertEquals(300_000, standstill.blockedMs());
        assertEquals(0, standstill.heldMs());
    }

    @Test
    void aShortStandstillIsNothing() {
        assertEquals(List.of(), standing(0, 4_000, 7));
        assertEquals(Step.NONE, standstill.look(T0 + 4_900, 8, 0));
        assertEquals(List.of(), standing(5_000, 9_000, 8));
    }

    @Test
    void aGameThatMovesAgainSaysSoOnceAndTheNextFreezeStartsAnew() {
        assertEquals(List.of(5_000L, 10_000L), standing(0, 10_000, 7));
        assertEquals(Step.MOVED, standstill.look(T0 + 11_000, 8, 0));
        assertEquals(11_000, standstill.blockedMs());
        assertEquals(Step.NONE, standstill.look(T0 + 12_000, 9, 0));
        // The next one counts from the last look that saw the game move.
        assertEquals(List.of(17_000L, 22_000L, 32_000L), standing(13_000, 60_000, 9));
    }

    @Test
    void theTimeAComputerSleptIsLeftOut() {
        assertEquals(List.of(), standing(0, 4_000, 7));
        // An hour with the lid down: the watch did not look either.
        long awake = 4_000 + 3_600_000;
        assertEquals(Step.NONE, standstill.look(T0 + awake, 7, 0));
        assertEquals(4_000, standstill.blockedMs());
        assertEquals(0, standstill.heldMs());
        assertEquals(List.of(awake + 1_000), standing(awake + 1_000, awake + 5_000, 7));
        // Asleep again in the middle of the freeze, and moving afterwards.
        long later = awake + 5_000 + 3_600_000;
        assertEquals(Step.MOVED, standstill.look(T0 + later, 8, 0));
        assertEquals(9_000, standstill.blockedMs());
    }

    @Test
    void aWatchHeldWithTheGameCountsAndSaysSo() {
        assertEquals(Step.NONE, standstill.look(T0, 7, 0));
        // The computer moved memory to the disk: the watch looked seven seconds late, the collectors took nothing.
        assertEquals(Step.SAMPLE, standstill.look(T0 + 7_000, 7, 0));
        assertEquals(7_000, standstill.blockedMs());
        assertEquals(7_000, standstill.heldMs());
        assertEquals(List.of(10_000L, 20_000L), standing(8_000, 25_000, 7));
        assertEquals(7_000, standstill.heldMs());
        assertEquals(Step.MOVED, standstill.look(T0 + 26_000, 8, 0));
        assertEquals(26_000, standstill.blockedMs());
        assertEquals(7_000, standstill.heldMs());
        // The next freeze starts with nothing held.
        assertEquals(Step.NONE, standstill.look(T0 + 27_000, 8, 0));
        assertEquals(0, standstill.heldMs());
    }

    @Test
    void aCollectorThatHoldsTheGameAndTheWatchCounts() {
        assertEquals(Step.NONE, standstill.look(T0, 7, 500));
        // Out of memory: one collection of 25 seconds, in which nothing of the game ran.
        assertEquals(Step.SAMPLE, standstill.look(T0 + 26_000, 7, 25_500));
        assertEquals(26_000, standstill.blockedMs());
        assertEquals(25_000, standstill.gcMs());
        // The samples that were due meanwhile follow with the next looks.
        assertEquals(Step.SAMPLE, standstill.look(T0 + 27_000, 7, 25_900));
        assertEquals(Step.SAMPLE, standstill.look(T0 + 28_000, 7, 26_300));
        assertEquals(Step.NONE, standstill.look(T0 + 29_000, 7, 26_500));
        assertEquals(26_000, standstill.gcMs());
        assertEquals(Step.MOVED, standstill.look(T0 + 30_000, 8, 26_500));
        assertEquals(30_000, standstill.blockedMs());
    }
}
