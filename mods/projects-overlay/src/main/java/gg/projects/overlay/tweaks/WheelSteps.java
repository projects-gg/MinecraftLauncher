package gg.projects.overlay.tweaks;

import java.util.List;
import java.util.function.IntPredicate;
import java.util.function.Supplier;

/**
 * DIALOG-WHEEL's rules, apart from the game (the tests run them without it): where a wheel spin goes, and when the next
 * click of a server window's arrow may go out.
 *
 * <p>A ProLib menu (the zephyr and Aurora servers' menus) marks the two arrows of a list's scroll bar, and the arrows of
 * an open dropdown list, with a {@code wheel} entry beside their click: {@code up} or {@code down}, {@code up-end} or
 * {@code down-end} on an arrow that can go no further. One notch of the wheel is one click of the marked arrow. The
 * server answers each click with a new frame of the window; it refuses a second click from the same frame (an arrow
 * names an absolute place, which the first click already reached) and closes the window at the eleventh click within a
 * second. So one click goes out per frame, at least {@link #GAP_NANOS} after the last, and a fast spin's notches wait
 * for their frames, at most {@link #QUEUE} of them. A click the server dropped gets no frame: after
 * {@link #TIMEOUT_NANOS} the wheel lets that spin go.
 */
final class WheelSteps {
    /** One click every 130 ms at most: under 8 a second, below the engine's 10 with room for the player's own clicks. */
    static final long GAP_NANOS = 130_000_000L;
    /** A frame that has not come by now never will (the server dropped the click): the spin is let go. */
    static final long TIMEOUT_NANOS = 1_500_000_000L;
    /** Notches a fast spin keeps for the frames to come; more in one go are let go. */
    static final int QUEUE = 5;
    /** A pause this long ends a spin: the next notch chooses again between the list and the window's own scrolling. */
    static final long SPIN_GAP_NANOS = 300_000_000L;

    /** Where a spin goes: the list (its arrows' clicks) or the game (the window's own scrolling, any other screen's). */
    enum Target { LIST, GAME }

    /**
     * A marked arrow: its click, its way ({@code +1} down, {@code -1} up), whether it can go no further, and the lines it
     * stands on on the screen ({@code top} inclusive, {@code bottom} exclusive).
     */
    record Arrow<C>(C click, int dir, boolean end, int top, int bottom) {
    }

    private double partial;
    private int queued;
    private boolean waiting;
    private boolean sent;
    private long sentAt;
    private Target spin;
    private long spunAt;

    /**
     * The arrow a mark names ({@code up}, {@code down}, {@code up-end}, {@code down-end}), or null for any other value:
     * such a click is not the wheel's.
     */
    static <C> Arrow<C> arrow(C click, String mark, int top, int bottom) {
        if (mark == null) {
            return null;
        }
        return switch (mark) {
            case "up" -> new Arrow<>(click, -1, false, top, bottom);
            case "down" -> new Arrow<>(click, 1, false, top, bottom);
            case "up-end" -> new Arrow<>(click, -1, true, top, bottom);
            case "down-end" -> new Arrow<>(click, 1, true, top, bottom);
            default -> null;
        };
    }

    /** The arrow a click toward {@code dir} takes: one of that way that can still move, else null (the list's end). */
    static <C> Arrow<C> movable(List<Arrow<C>> arrows, int dir) {
        for (Arrow<C> arrow : arrows) {
            if (arrow.dir() == dir && !arrow.end()) {
                return arrow;
            }
        }
        return null;
    }

    /** True when {@code y} is on the list's lines: from its upper arrow's line to the end of its lower arrow's. */
    static <C> boolean onList(List<Arrow<C>> arrows, double y) {
        if (arrows.isEmpty()) {
            return false;
        }
        int top = Integer.MAX_VALUE;
        int bottom = Integer.MIN_VALUE;
        for (Arrow<C> arrow : arrows) {
            top = Math.min(top, arrow.top());
            bottom = Math.max(bottom, arrow.bottom());
        }
        return y >= top && y < bottom;
    }

    /**
     * Where a new spin toward {@code dir} goes. A window that does not scroll itself leaves the wheel to the list wherever
     * the pointer is; one that does (a tall page on a short screen) keeps its own scrolling, and gives the list only the
     * spins that start over its lines. A list that cannot move that way any more leaves the spin to the game: past the
     * list's end the window itself scrolls on, as a web page does.
     */
    static <C> Target target(List<Arrow<C>> arrows, int dir, boolean windowScrolls, boolean overList) {
        if (windowScrolls && !overList) {
            return Target.GAME;
        }
        return movable(arrows, dir) != null ? Target.LIST : Target.GAME;
    }

    /**
     * The target of the spin a wheel event at {@code now} belongs to; the first event of a spin asks {@code choose}, and
     * the rest of the spin keeps its answer (a spin that took the list stays on it at the list's end).
     */
    Target spin(long now, Supplier<Target> choose) {
        if (spin == null || now - spunAt > SPIN_GAP_NANOS) {
            spin = choose.get();
            partial = 0;
        }
        spunAt = now;
        return spin;
    }

    /**
     * Adds a list spin's movement, the game's amount ({@code +} up, {@code -} down; a touchpad's fractions add up), and
     * queues its whole notches. A turn the other way lets the notches queued the first way go.
     */
    void add(double amount) {
        double down = -amount;
        if (partial != 0 && Math.signum(down) != Math.signum(partial)) {
            partial = 0;
        }
        partial += down;
        while (partial >= 1) {
            queue(1);
            partial -= 1;
        }
        while (partial <= -1) {
            queue(-1);
            partial += 1;
        }
    }

    private void queue(int dir) {
        if (queued != 0 && Integer.signum(queued) != dir) {
            queued = 0;
        }
        if (Math.abs(queued) < QUEUE) {
            queued += dir;
        }
    }

    /** Notches waiting for their clicks ({@code +} down, {@code -} up). */
    int queued() {
        return queued;
    }

    /**
     * The way of the click to send at {@code now} ({@code +1} down, {@code -1} up), or 0: nothing queued, the last
     * click's frame not back, or too soon after it. {@code canMove} says whether the window on screen can still move
     * that way; when it cannot, the queue is let go. A frame that never came frees the wheel after
     * {@link #TIMEOUT_NANOS}, and lets the queue go.
     */
    int next(long now, IntPredicate canMove) {
        if (waiting) {
            if (now - sentAt < TIMEOUT_NANOS) {
                return 0;
            }
            waiting = false;
            queued = 0;
            return 0;
        }
        if (queued == 0 || (sent && now - sentAt < GAP_NANOS)) {
            return 0;
        }
        int dir = Integer.signum(queued);
        if (!canMove.test(dir)) {
            queued = 0;
            return 0;
        }
        queued -= dir;
        waiting = true;
        sent = true;
        sentAt = now;
        return dir;
    }

    /** A new frame of a window is on screen: the next click may go, once the gap since the last has passed. */
    void framed() {
        waiting = false;
    }

    /**
     * Lets the queue and the spin go: the window closed or changed, or the player clicked. A click on its way still
     * waits for its frame.
     */
    void clear() {
        queued = 0;
        partial = 0;
        spin = null;
    }
}
