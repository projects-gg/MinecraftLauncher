package gg.projects.overlay.freeze;

import java.util.List;

/**
 * The text of {@code .launcher/freeze.txt}, which Projects Launcher reads when Windows closed a game that no longer
 * answered ({@code crates/pl-mc/src/launch/freeze.rs}: the two change together). Frames stand in it as in a crash report.
 * Numbers, class names and method names only: nothing of the player, the server, the chat or the computer's folders.
 */
final class FreezeReport {
    static final String FIRST_LINE = "Projects freeze report 1";
    static final int STACK_FRAMES = 60;
    static final int OWNER_FRAMES = 20;
    /** A frame longer than this is cut: three full samples stay under the 64 KB the launcher reads. */
    static final int FRAME_CHARS = 240;

    /**
     * The render thread {@code atMs} into the standstill; {@code owner} is what the thread holding the lock it waits for
     * was doing (empty: it waits for no such lock).
     */
    record Sample(long atMs, Thread.State state, StackTraceElement[] stack, StackTraceElement[] owner) {
    }

    /** The numbers on top, as of {@code timeMs} (since 1970). */
    record Facts(long pid, long timeMs, long blockedMs, boolean recovered, boolean inWorld, long heapUsedMb,
                 long heapMaxMb, long gcMs, long heldMs) {
    }

    private FreezeReport() {
    }

    static String text(Facts facts, List<Sample> samples) {
        StringBuilder text = new StringBuilder(4096);
        text.append(FIRST_LINE).append('\n');
        line(text, "pid", facts.pid());
        line(text, "time", facts.timeMs());
        line(text, "blockedMs", facts.blockedMs());
        line(text, "recovered", facts.recovered());
        line(text, "inWorld", facts.inWorld());
        line(text, "heapUsedMb", facts.heapUsedMb());
        line(text, "heapMaxMb", facts.heapMaxMb());
        line(text, "gcMs", facts.gcMs());
        line(text, "heldMs", facts.heldMs());
        for (int i = 0; i < samples.size(); i++) {
            Sample sample = samples.get(i);
            text.append("Sample ").append(i + 1).append(" at ").append(sample.atMs()).append(" ms:\n");
            if (sample.state() != Thread.State.RUNNABLE) {
                line(text, "State", sample.state());
            }
            frames(text, sample.stack(), STACK_FRAMES);
            if (sample.owner().length > 0) {
                text.append("Owner:\n");
                frames(text, sample.owner(), OWNER_FRAMES);
            }
        }
        return text.toString();
    }

    private static void line(StringBuilder text, String key, Object value) {
        text.append(key).append(": ").append(value).append('\n');
    }

    private static void frames(StringBuilder text, StackTraceElement[] stack, int most) {
        for (int i = 0; i < Math.min(stack.length, most); i++) {
            String frame = stack[i].toString();
            text.append("\tat ");
            for (int c = 0; c < Math.min(frame.length(), FRAME_CHARS); c++) {
                // An obfuscated mod may name its source file anything, a line break too.
                char letter = frame.charAt(c);
                text.append(Character.isISOControl(letter) ? '?' : letter);
            }
            text.append('\n');
        }
    }
}
