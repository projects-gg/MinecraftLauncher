package gg.projects.overlay.tweaks;

import gg.projects.overlay.compat.Compat;
import gg.projects.overlay.compat.GuiCompat;
import java.lang.ref.WeakReference;
import java.util.ArrayList;
import java.util.IdentityHashMap;
import java.util.List;
import java.util.Map;
import java.util.Optional;
import net.fabricmc.fabric.api.client.event.lifecycle.v1.ClientTickEvents;
import net.fabricmc.fabric.api.client.screen.v1.ScreenEvents;
import net.fabricmc.fabric.api.client.screen.v1.ScreenMouseEvents;
import net.minecraft.client.Minecraft;
import net.minecraft.client.gui.ActiveTextCollector;
import net.minecraft.client.gui.TextAlignment;
import net.minecraft.client.gui.components.AbstractScrollArea;
import net.minecraft.client.gui.components.MultiLineTextWidget;
import net.minecraft.client.gui.components.events.ContainerEventHandler;
import net.minecraft.client.gui.components.events.GuiEventListener;
import net.minecraft.client.gui.screens.Screen;
import net.minecraft.client.gui.screens.dialog.DialogScreen;
import net.minecraft.nbt.CompoundTag;
import net.minecraft.nbt.Tag;
import net.minecraft.network.chat.ClickEvent;
import net.minecraft.network.chat.Component;
import net.minecraft.util.FormattedCharSequence;
import org.joml.Matrix3x2f;

/**
 * DIALOG-WHEEL: the mouse wheel scrolls the lists of a server's menu windows. The zephyr and Aurora servers draw their
 * menus as the game's dialogs (ProLib's menu engine); a long list there scrolls with arrow and track buttons, and the game
 * sends no wheel to a dialog. ProLib marks a list's two arrows (and an open dropdown list's) with a {@code wheel} entry
 * beside their click; over such a window one notch of the wheel is one click of the marked arrow, sent the way the game
 * sends the player's own click ({@link DialogScreen#runAction}). {@link WheelSteps} paces the clicks: one per frame the
 * server sends back, so a fast spin never trips the engine's click limits, and never a click on an arrow at its end.
 *
 * <p>A window without a marked arrow, and every other screen, keep the game's wheel. A window taller than the screen
 * scrolls itself with the wheel: there the list takes only the spins that start over its lines, and past the list's
 * end the window scrolls on. Only the Fabric API's events and the game's public calls: no mixin, so a build for a new
 * Minecraft version needs nothing more.
 */
final class DialogWheel implements ClientTweak {
    /** Its id ({@link ClientTweaks#PROPERTY}; the launcher's `pl_overlay::tweaks::DIALOG_WHEEL`). */
    static final String ID = "dialog-wheel";
    /** The payload entry beside an arrow's click (ProLib's {@code ClickPayload.WHEEL}). */
    static final String MARK = "wheel";
    /** The game's text line ({@code MultiLineTextWidget} lays its lines 9 px apart). */
    private static final int LINE = 9;
    /** Deeper than any window nests its widgets: the search stops there. */
    private static final int MAX_DEPTH = 12;

    private final WheelSteps steps = new WheelSteps();
    /** The window the last click went out from: its own new start is not the server's answer. */
    private WeakReference<Screen> clickedOn = new WeakReference<>(null);

    @Override
    public String id() {
        return ID;
    }

    @Override
    public void install(TweakGuard guard) {
        // Fabric clears a screen's own events at each initialisation (a resize too): they are registered again each time.
        ScreenEvents.AFTER_INIT.register((mc, screen, width, height) -> guard.run(() -> afterInit(guard, screen)));
        ClientTickEvents.END_CLIENT_TICK.register(mc -> guard.run(() -> tick(mc)));
    }

    private void afterInit(TweakGuard guard, Screen screen) {
        if (!(screen instanceof DialogScreen<?> dialog)) {
            return;
        }
        if (screen != clickedOn.get()) {
            steps.framed(); // a window the server sent: the answer to the last click, or another one
        }
        if (read(dialog).arrows().isEmpty()) {
            return;
        }
        ScreenMouseEvents.allowMouseScroll(screen).register(
            (shown, x, y, horizontal, vertical) -> guard.call(() -> scroll(dialog, x, y, vertical), true));
        ScreenMouseEvents.beforeMouseClick(screen).register((shown, click) -> guard.run(steps::clear));
    }

    /** One wheel event over a window with marked arrows; false when the list took it (the game does not scroll). */
    private boolean scroll(DialogScreen<?> dialog, double x, double y, double amount) {
        if (amount == 0) {
            return true;
        }
        Read read = read(dialog);
        if (read.arrows().isEmpty()) {
            steps.clear();
            return true;
        }
        long now = System.nanoTime();
        int dir = amount > 0 ? -1 : 1;
        WheelSteps.Target target = steps.spin(now,
            () -> WheelSteps.target(read.arrows(), dir, read.windowScrolls(), read.over(x, y)));
        if (target == WheelSteps.Target.GAME) {
            return true;
        }
        steps.add(amount);
        click(dialog, read, now);
        return false;
    }

    /** The notches a fast spin queued go out as their frames come. */
    private void tick(Minecraft mc) {
        if (steps.queued() == 0) {
            return;
        }
        if (!(Compat.screen(mc) instanceof DialogScreen<?> dialog)) {
            steps.clear();
            return;
        }
        Read read = read(dialog);
        if (read.arrows().isEmpty()) {
            steps.clear();
            return;
        }
        click(dialog, read, System.nanoTime());
    }

    private void click(DialogScreen<?> dialog, Read read, long now) {
        int dir = steps.next(now, way -> WheelSteps.movable(read.arrows(), way) != null);
        if (dir == 0) {
            return;
        }
        WheelSteps.Arrow<ClickEvent> arrow = WheelSteps.movable(read.arrows(), dir);
        clickedOn = new WeakReference<>(dialog);
        dialog.runAction(Optional.of(arrow.click()));
    }

    /** What a window shows the wheel: its marked arrows, whether it scrolls itself, the sides of the list's text. */
    private record Read(List<WheelSteps.Arrow<ClickEvent>> arrows, boolean windowScrolls, int left, int right) {
        private static final Read NONE = new Read(List.of(), false, 0, 0);

        boolean over(double x, double y) {
            return x >= left && x < right && WheelSteps.onList(arrows, y);
        }
    }

    private static Read read(Screen screen) {
        Read found = find(screen, null, 0);
        return found == null ? Read.NONE : found;
    }

    /** The first text of the window with marked arrows, and the scroll area around it. */
    private static Read find(GuiEventListener node, AbstractScrollArea area, int depth) {
        if (node instanceof MultiLineTextWidget text && GuiCompat.visible(text)) {
            Lines lines = new Lines();
            text.visitLines(lines);
            if (!lines.arrows.isEmpty()) {
                return new Read(List.copyOf(lines.arrows), area != null && area.maxScrollAmount() > 0, text.getX(),
                    text.getX() + text.getWidth());
            }
        }
        if (depth >= MAX_DEPTH || !(node instanceof ContainerEventHandler holder)) {
            return null;
        }
        AbstractScrollArea inner = node instanceof AbstractScrollArea scrolls ? scrolls : area;
        for (GuiEventListener child : holder.children()) {
            Read read = find(child, inner, depth + 1);
            if (read != null) {
                return read;
            }
        }
        return null;
    }

    /** Reads the marked clicks off a text's lines, where the game lays them out. */
    private static final class Lines implements ActiveTextCollector {
        private ActiveTextCollector.Parameters parameters = new ActiveTextCollector.Parameters(new Matrix3x2f());
        /** Each click seen, once: its mark, or "" (a run of glyphs shares one click). */
        private final Map<ClickEvent.Custom, String> marks = new IdentityHashMap<>();
        final List<WheelSteps.Arrow<ClickEvent>> arrows = new ArrayList<>();

        @Override
        public ActiveTextCollector.Parameters defaultParameters() {
            return parameters;
        }

        @Override
        public void defaultParameters(ActiveTextCollector.Parameters newParameters) {
            parameters = newParameters;
        }

        @Override
        public void accept(TextAlignment alignment, int anchorX, int y, ActiveTextCollector.Parameters lineParameters,
                           FormattedCharSequence text) {
            text.accept((index, style, codePoint) -> {
                if (style.getClickEvent() instanceof ClickEvent.Custom custom) {
                    note(custom, y);
                }
                return true;
            });
        }

        @Override
        public void acceptScrolling(Component message, int centerX, int left, int right, int top, int bottom,
                                    ActiveTextCollector.Parameters lineParameters) {
            // Scrolling labels belong to buttons, never to a window's text.
        }

        private void note(ClickEvent.Custom click, int y) {
            String mark = marks.computeIfAbsent(click, DialogWheel::markOf);
            if (mark.isEmpty()) {
                return;
            }
            for (int i = 0; i < arrows.size(); i++) {
                WheelSteps.Arrow<ClickEvent> seen = arrows.get(i);
                if (seen.click().equals(click)) { // the same arrow on another line: it covers both
                    arrows.set(i, new WheelSteps.Arrow<>(seen.click(), seen.dir(), seen.end(), Math.min(seen.top(), y),
                        Math.max(seen.bottom(), y + LINE)));
                    return;
                }
            }
            WheelSteps.Arrow<ClickEvent> arrow = WheelSteps.arrow(click, mark, y, y + LINE);
            if (arrow != null) {
                arrows.add(arrow);
            }
        }
    }

    /** The wheel mark beside a click ({@code {p:"...",wheel:"down"}}), or "" when it has none. */
    private static String markOf(ClickEvent.Custom click) {
        Optional<Tag> payload = click.payload();
        if (payload.isPresent() && payload.get() instanceof CompoundTag compound) {
            return compound.getString(MARK).orElse("");
        }
        return "";
    }
}
