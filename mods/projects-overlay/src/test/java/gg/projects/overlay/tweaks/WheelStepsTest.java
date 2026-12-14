package gg.projects.overlay.tweaks;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertNull;
import static org.junit.jupiter.api.Assertions.assertTrue;

import java.util.List;
import org.junit.jupiter.api.Test;

/** DIALOG-WHEEL's rules: one click per frame, paced and bounded, and the wheel's way between the list and the window. */
class WheelStepsTest {
    /** The game's clock may stand anywhere, below zero too. */
    private static final long T0 = Long.MIN_VALUE / 2;
    private static final long MS = 1_000_000L;

    private static final WheelSteps.Arrow<String> UP = WheelSteps.arrow("up", "up", 20, 29);
    private static final WheelSteps.Arrow<String> DOWN = WheelSteps.arrow("down", "down", 128, 137);
    private static final List<WheelSteps.Arrow<String>> MIDDLE = List.of(UP, DOWN);
    private static final List<WheelSteps.Arrow<String>> TOP =
        List.of(WheelSteps.arrow("up", "up-end", 20, 29), DOWN);

    @Test
    void aMarkNamesItsArrowAndNothingElseIsTheWheels() {
        assertEquals(-1, UP.dir());
        assertFalse(UP.end());
        assertEquals(1, DOWN.dir());
        WheelSteps.Arrow<String> end = WheelSteps.arrow("c", "down-end", 0, 9);
        assertEquals(1, end.dir());
        assertTrue(end.end());
        assertTrue(WheelSteps.arrow("c", "up-end", 0, 9).end());
        assertNull(WheelSteps.arrow("c", "sideways", 0, 9));
        assertNull(WheelSteps.arrow("c", "", 0, 9));
        assertNull(WheelSteps.arrow("c", null, 0, 9));
        assertNull(WheelSteps.arrow("c", "DOWN", 0, 9));
    }

    @Test
    void oneClickGoesOutPerFrame() {
        WheelSteps steps = new WheelSteps();
        steps.add(-3); // three notches down
        assertEquals(1, steps.next(T0, way -> true));
        assertEquals(2, steps.queued());
        // the frame is not back: nothing more, however long the gap
        assertEquals(0, steps.next(T0 + 200 * MS, way -> true));
        assertEquals(0, steps.next(T0 + 900 * MS, way -> true));
        steps.framed();
        assertEquals(1, steps.next(T0 + 901 * MS, way -> true));
        assertEquals(0, steps.next(T0 + 1000 * MS, way -> true));
        steps.framed();
        assertEquals(1, steps.next(T0 + 1100 * MS, way -> true));
        steps.framed();
        assertEquals(0, steps.next(T0 + 1300 * MS, way -> true)); // all three went
        assertEquals(0, steps.queued());
    }

    @Test
    void clicksStayAGapApartEvenWhenFramesComeSooner() { // under the engine's ten clicks a second
        WheelSteps steps = new WheelSteps();
        steps.add(-2);
        assertEquals(1, steps.next(T0, way -> true));
        steps.framed(); // a fast server: the frame is back in 40 ms
        assertEquals(0, steps.next(T0 + 40 * MS, way -> true));
        assertEquals(0, steps.next(T0 + WheelSteps.GAP_NANOS - 1, way -> true));
        assertEquals(1, steps.next(T0 + WheelSteps.GAP_NANOS, way -> true));
        assertTrue(1_000_000_000L / WheelSteps.GAP_NANOS < 10, "fewer than ten clicks a second");
    }

    @Test
    void aFastSpinKeepsAtMostTheQueue() {
        WheelSteps steps = new WheelSteps();
        steps.add(-12);
        assertEquals(WheelSteps.QUEUE, steps.queued());
        steps.add(12); // up: the notches queued down go, the new way keeps its own queue
        assertEquals(-WheelSteps.QUEUE, steps.queued());
    }

    @Test
    void turningBackLetsTheOtherWayGo() {
        WheelSteps steps = new WheelSteps();
        steps.add(-3);
        steps.add(1);
        assertEquals(-1, steps.queued());
        assertEquals(-1, steps.next(T0, way -> true));
    }

    @Test
    void aTouchpadsFractionsAddUpToNotches() {
        WheelSteps steps = new WheelSteps();
        steps.add(-0.4);
        steps.add(-0.4);
        assertEquals(0, steps.queued());
        steps.add(-0.4);
        assertEquals(1, steps.queued());
        steps.add(0.3); // the other way: what was left of the first way goes
        steps.add(0.3);
        assertEquals(1, steps.queued());
        steps.add(0.5);
        assertEquals(-1, steps.queued());
    }

    @Test
    void theListsEndLetsTheQueueGoAndNeverClicksALockedArrow() {
        WheelSteps steps = new WheelSteps();
        steps.add(4);
        assertEquals(0, steps.next(T0, way -> WheelSteps.movable(TOP, way) != null));
        assertEquals(0, steps.queued());
        assertNull(WheelSteps.movable(TOP, -1));
        assertEquals(DOWN, WheelSteps.movable(TOP, 1));
    }

    @Test
    void aClickWithoutAnAnswerFreesTheWheelAfterTheTimeout() {
        WheelSteps steps = new WheelSteps();
        steps.add(-3);
        assertEquals(1, steps.next(T0, way -> true));
        assertEquals(0, steps.next(T0 + WheelSteps.TIMEOUT_NANOS - 1, way -> true));
        assertEquals(0, steps.next(T0 + WheelSteps.TIMEOUT_NANOS, way -> true)); // the spin is let go
        assertEquals(0, steps.queued());
        steps.add(-1); // a new notch goes at once
        assertEquals(1, steps.next(T0 + WheelSteps.TIMEOUT_NANOS + 1, way -> true));
    }

    @Test
    void clearingKeepsTheClickOnItsWayWaiting() {
        WheelSteps steps = new WheelSteps();
        steps.add(-1);
        assertEquals(1, steps.next(T0, way -> true));
        steps.clear(); // the player clicked
        steps.add(-1);
        assertEquals(0, steps.next(T0 + 500 * MS, way -> true)); // its frame is still to come
        steps.framed();
        assertEquals(1, steps.next(T0 + 501 * MS, way -> true));
    }

    @Test
    void aWindowThatDoesNotScrollGivesTheListEverySpin() {
        assertEquals(WheelSteps.Target.LIST, WheelSteps.target(MIDDLE, 1, false, false));
        assertEquals(WheelSteps.Target.LIST, WheelSteps.target(MIDDLE, -1, false, true));
        // at the top a spin up has nothing to move: the game keeps it
        assertEquals(WheelSteps.Target.GAME, WheelSteps.target(TOP, -1, false, false));
        assertEquals(WheelSteps.Target.LIST, WheelSteps.target(TOP, 1, false, false));
        assertEquals(WheelSteps.Target.GAME, WheelSteps.target(List.<WheelSteps.Arrow<String>>of(), 1, false, true));
    }

    @Test
    void aWindowThatScrollsItselfGivesTheListOnlyTheSpinsOverIt() {
        assertEquals(WheelSteps.Target.GAME, WheelSteps.target(MIDDLE, 1, true, false));
        assertEquals(WheelSteps.Target.LIST, WheelSteps.target(MIDDLE, 1, true, true));
        // past the list's end the window scrolls on
        assertEquals(WheelSteps.Target.GAME, WheelSteps.target(TOP, -1, true, true));
    }

    @Test
    void theListsLinesRunFromItsUpperArrowToTheEndOfItsLowerOne() {
        assertFalse(WheelSteps.onList(MIDDLE, 19.9));
        assertTrue(WheelSteps.onList(MIDDLE, 20));
        assertTrue(WheelSteps.onList(MIDDLE, 80));
        assertTrue(WheelSteps.onList(MIDDLE, 136.9));
        assertFalse(WheelSteps.onList(MIDDLE, 137));
        assertFalse(WheelSteps.onList(List.<WheelSteps.Arrow<String>>of(), 50));
    }

    @Test
    void aSpinKeepsItsTargetUntilAPause() {
        WheelSteps steps = new WheelSteps();
        assertEquals(WheelSteps.Target.LIST, steps.spin(T0, () -> WheelSteps.Target.LIST));
        assertEquals(WheelSteps.Target.LIST, steps.spin(T0 + 200 * MS, () -> WheelSteps.Target.GAME));
        assertEquals(WheelSteps.Target.LIST,
            steps.spin(T0 + 200 * MS + WheelSteps.SPIN_GAP_NANOS, () -> WheelSteps.Target.GAME));
        assertEquals(WheelSteps.Target.GAME,
            steps.spin(T0 + 201 * MS + 2 * WheelSteps.SPIN_GAP_NANOS, () -> WheelSteps.Target.GAME));
        steps.clear(); // a click ends the spin too
        assertEquals(WheelSteps.Target.LIST,
            steps.spin(T0 + 202 * MS + 2 * WheelSteps.SPIN_GAP_NANOS, () -> WheelSteps.Target.LIST));
    }
}
