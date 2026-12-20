package gg.projects.overlay.freeze;

/**
 * FREEZE's rules, apart from the game and the clock (the tests run them without either): when a game whose render thread
 * gets nowhere counts as frozen, when that thread is looked at, and when the game moves again.
 *
 * <p>{@link FreezeWatch} looks about once a second and says how far the game got: a number that grows while the render
 * thread works. A standstill counts from the last look that saw it grow. A look that comes {@link #HELD_MS} after the one
 * before means the watch was held as well: the whole game stood, not its render thread alone. The player sits in front of
 * a frozen window all the same, so that time counts, and is told apart ({@link #heldMs()}): the computer ran out of memory
 * and moved it to the disk, or the garbage collectors held the game (their pauses are told by themselves). A look held
 * longer than {@link #SLEPT_MS} is no freeze: the computer slept, or a debugger stopped the whole game; that time is left
 * out.
 */
final class Standstill {
    /**
     * How long the game stood still when its render thread is looked at; after the last one the watch only waits. Windows
     * calls a window that does not answer for five seconds frozen, and players close it soon after.
     */
    static final long[] SAMPLES_AT_MS = {5_000, 10_000, 20_000};
    /** Looks are a second apart: one that comes this long after the last was held up, not late. */
    static final long HELD_MS = 5_000;
    /** A look held this long: the computer slept, or a debugger stopped the game. */
    static final long SLEPT_MS = 60_000;

    /** What a look asks for. */
    enum Step {
        /** Nothing: the game moves, or has not stood still for long. */
        NONE,
        /** The render thread's stack, now. */
        SAMPLE,
        /** The game moves again after a standstill that was sampled. */
        MOVED
    }

    private boolean looked;
    /** How far the game was at the last look, when that was, and what the collectors had taken until then. */
    private long progress;
    private long lookedAt;
    private long gcLooked;
    /** The look that last saw the game move (later by the time the computer slept), and the collectors' time then. */
    private long since;
    private long gcSince;
    /** How long the watch was held with the game since then, beside the collectors. */
    private long held;
    private int samples;
    private long blockedMs;
    private long gcMs;
    private long heldMs;

    /**
     * One look at {@code now} (milliseconds, any origin), with the game {@code progress} far and the collectors at
     * {@code gc} milliseconds of pauses in all.
     */
    Step look(long now, long progress, long gc) {
        if (!looked) {
            looked = true;
            move(now, progress, gc);
            return Step.NONE;
        }
        long gap = now - lookedAt;
        if (gap >= HELD_MS && (gc - gcLooked) * 2 < gap) {
            if (gap > SLEPT_MS) {
                since += gap;
            } else {
                held += gap;
            }
        }
        blockedMs = now - since;
        gcMs = gc - gcSince;
        heldMs = held;
        if (progress != this.progress) {
            Step step = samples > 0 ? Step.MOVED : Step.NONE;
            move(now, progress, gc);
            return step;
        }
        lookedAt = now;
        gcLooked = gc;
        if (samples < SAMPLES_AT_MS.length && blockedMs >= SAMPLES_AT_MS[samples]) {
            samples++;
            return Step.SAMPLE;
        }
        return Step.NONE;
    }

    private void move(long now, long progress, long gc) {
        this.progress = progress;
        lookedAt = now;
        gcLooked = gc;
        since = now;
        gcSince = gc;
        held = 0;
        samples = 0;
    }

    /** How long the game had stood still at the last look; after {@link Step#MOVED}, how long it did in all. */
    long blockedMs() {
        return blockedMs;
    }

    /** What the collectors took of that. */
    long gcMs() {
        return gcMs;
    }

    /** How much of it the watch stood with the game, beside the collectors: the computer, not the game, was stuck. */
    long heldMs() {
        return heldMs;
    }
}
