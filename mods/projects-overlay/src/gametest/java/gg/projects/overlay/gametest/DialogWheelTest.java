package gg.projects.overlay.gametest;

import gg.projects.overlay.compat.Compat;
import java.util.ArrayList;
import java.util.List;
import net.fabricmc.fabric.api.client.gametest.v1.FabricClientGameTest;
import net.fabricmc.fabric.api.client.gametest.v1.context.ClientGameTestContext;
import net.fabricmc.fabric.api.client.gametest.v1.context.TestSingleplayerContext;
import net.minecraft.client.Minecraft;
import net.minecraft.client.gui.ActiveTextCollector;
import net.minecraft.client.gui.TextAlignment;
import net.minecraft.client.gui.components.AbstractScrollArea;
import net.minecraft.client.gui.components.MultiLineTextWidget;
import net.minecraft.client.gui.components.events.ContainerEventHandler;
import net.minecraft.client.gui.components.events.GuiEventListener;
import net.minecraft.client.gui.screens.Screen;
import net.minecraft.client.gui.screens.TitleScreen;
import net.minecraft.client.gui.screens.dialog.DialogScreen;
import net.minecraft.network.chat.Component;
import net.minecraft.util.FormattedCharSequence;
import org.joml.Matrix3x2f;

/**
 * DIALOG-WHEEL in a real game, on the jar players get with the launcher's {@code -Dprojects.overlay.tweaks=...,dialog-wheel}
 * (build.gradle): the world's server shows windows the way ProLib draws a long list (its two arrows carry the wheel mark
 * beside their click, a row its own unmarked click), the test turns the mouse wheel over them, and {@link ServerClicks}
 * holds what the server received. The test plays the server's part: it shows the next frame after a click. One click
 * goes out per frame, the notches of a fast spin wait for the frames, an arrow at its end is never clicked; a window
 * without marks, and a tall window outside its list, keep the game's own wheel. Only Fabric's test calls, the game's own
 * classes and the mod's {@link Compat}, so one source serves every version.
 */
@SuppressWarnings("UnstableApiUsage")
public final class DialogWheelTest implements FabricClientGameTest {
    /** Ticks a window gets to arrive and settle. */
    private static final int SETTLE_TICKS = 5;
    /** Longer than a spin's pause (300 ms): the next notch starts a new spin. */
    private static final int PAUSE_TICKS = 10;
    /** Ticks a click gets to reach the server. */
    private static final int CLICK_TICKS = 40;

    @Override
    public void runTest(ClientGameTestContext context) {
        context.waitForScreen(TitleScreen.class);
        try (TestSingleplayerContext world = context.worldBuilder().create()) {
            context.waitFor(mc -> mc.player != null && mc.level != null);
            context.waitTicks(20);

            // Frame 1, the list at its top. Three notches down at once: one click goes, two wait for their frames.
            show(context, world, frame("f1", "up-end", "down", 0));
            point(context, "Satır 3");
            ServerClicks.clear();
            context.getInput().scroll(-1);
            context.getInput().scroll(-1);
            context.getInput().scroll(-1);
            expect(context, List.of("f1:down"), "one click, on frame 1's lower arrow");
            context.takeScreenshot("overlay-dialog-wheel");

            // The server's answer, frame 2: the second notch goes from it.
            show(context, world, frame("f2", "up", "down", 0));
            expect(context, List.of("f1:down", "f2:down"), "the second notch, from frame 2");

            // Frame 3, the list's end: the third notch never clicks the locked arrow.
            show(context, world, frame("f3", "up", "down-end", 0));
            expect(context, List.of("f1:down", "f2:down"), "no click on an arrow at its end");

            // A pause, then a notch up: the upper arrow.
            context.waitTicks(PAUSE_TICKS);
            context.getInput().scroll(1);
            expect(context, List.of("f1:down", "f2:down", "f3:up"), "a notch up clicks the upper arrow");

            // A window without marks keeps the game's wheel: it scrolls itself, and nothing is sent.
            ServerClicks.clear();
            show(context, world, plain());
            point(context, "Kural 4");
            context.getInput().scroll(-1);
            context.waitTicks(SETTLE_TICKS);
            expect(context, List.of(), "no click from a window without marks");
            check(scrolled(context) > 0, "the game's wheel scrolled the window without marks");

            // A tall window with a list: outside the list the game's wheel scrolls it, and nothing is sent.
            show(context, world, frame("t1", "up-end", "down", 60));
            check(scrolls(context), "the tall window scrolls itself");
            point(context, "Açıklama 4");
            context.getInput().scroll(-1);
            context.waitTicks(SETTLE_TICKS);
            check(scrolled(context) > 0, "the game's wheel scrolled the tall window");
            expect(context, List.of(), "no click outside the list");
            // Back to its top, a pause, then over the list: the list takes the spin, the window stays.
            context.getInput().scroll(10);
            context.waitTicks(PAUSE_TICKS);
            check(scrolled(context) == 0, "the tall window is back at its top");
            point(context, "Satır 3");
            context.getInput().scroll(-1);
            expect(context, List.of("t1:down"), "a notch over the list clicks its lower arrow");
            check(scrolled(context) == 0, "the tall window stayed while its list took the notch");
            context.setScreen(() -> null);
        }
    }

    /**
     * A window as ProLib draws a list: a title line, the upper arrow, five rows (the third with its own unmarked click),
     * the lower arrow, then {@code notes} lines more (a tall window). Its clicks' {@code p} is the frame's name and the
     * part: {@code f1:down}.
     */
    private static String frame(String name, String up, String down, int notes) {
        StringBuilder more = new StringBuilder();
        for (int i = 1; i <= notes; i++) {
            more.append("\\nAçıklama ").append(i);
        }
        String contents = "[{text:\"Ünvan Listesi\\n\"}," + arrow(name, "up", up) + ",{text:\"\\nSatır 1\\nSatır 2\\n\"},"
            + "{text:\"Satır 3\",click_event:{action:\"custom\",id:\"prolib:menu\",payload:{p:\"" + name + ":row\"}}},"
            + "{text:\"\\nSatır 4\\nSatır 5\\n\"}," + arrow(name, "down", down)
            + (notes > 0 ? ",{text:\"" + more + "\"}" : "") + "]";
        return "{type:\"minecraft:notice\",title:\"Ünvan\",pause:false,after_action:\"none\","
            + "body:{type:\"minecraft:plain_message\",width:300,contents:" + contents + "}}";
    }

    private static String arrow(String frame, String part, String mark) {
        return "{text:\"" + (part.equals("up") ? "▲" : "▼") + "\",click_event:{action:\"custom\",id:\"prolib:menu\","
            + "payload:{p:\"" + frame + ":" + part + "\",wheel:\"" + mark + "\"}}}";
    }

    /** A long window without any mark. */
    private static String plain() {
        StringBuilder text = new StringBuilder("Kurallar");
        for (int i = 1; i <= 60; i++) {
            text.append("\\nKural ").append(i);
        }
        return "{type:\"minecraft:notice\",title:\"Kurallar\",pause:false,"
            + "body:{type:\"minecraft:plain_message\",width:300,contents:{text:\"" + text + "\"}}}";
    }

    /** Shows {@code dialog} from the world's server and waits for its window (a new one). */
    private static void show(ClientGameTestContext context, TestSingleplayerContext world, String dialog) {
        Screen before = context.computeOnClient(Compat::screen);
        world.getServer().runCommand("dialog show @a " + dialog);
        context.waitFor(mc -> Compat.screen(mc) instanceof DialogScreen<?> shown && shown != before);
        context.waitTicks(SETTLE_TICKS);
    }

    /** Waits until the server holds {@code clicks}, then a little more: no click may follow. */
    private static void expect(ClientGameTestContext context, List<String> clicks, String what) {
        for (int tick = 0; tick < CLICK_TICKS && !ServerClicks.received().equals(clicks); tick++) {
            context.waitTicks(1);
        }
        context.waitTicks(SETTLE_TICKS);
        check(ServerClicks.received().equals(clicks), what + ": the server received " + ServerClicks.received());
    }

    /** Puts the pointer on the window's line {@code text}, in the middle of the text. */
    private static void point(ClientGameTestContext context, String text) {
        double[] at = context.computeOnClient(mc -> {
            Body body = body(mc);
            int line = body.lines().indexOf(text);
            check(line >= 0, "the window shows the line " + text + ": " + body.lines());
            double scale = (double) mc.getWindow().getScreenWidth() / mc.getWindow().getGuiScaledWidth();
            double x = body.text().getX() + body.text().getWidth() / 2.0;
            double y = body.tops().get(line) + 4;
            return new double[] {x * scale, y * scale};
        });
        context.getInput().setCursorPos(at[0], at[1]);
        context.waitTicks(1);
    }

    private static boolean scrolls(ClientGameTestContext context) {
        return context.computeOnClient(mc -> body(mc).area().maxScrollAmount() > 0);
    }

    private static double scrolled(ClientGameTestContext context) {
        return context.computeOnClient(mc -> body(mc).area().scrollAmount());
    }

    /** The window's text, its lines (where the game lays them out, and what they say) and the scroll area around it. */
    private record Body(MultiLineTextWidget text, List<Integer> tops, List<String> lines, AbstractScrollArea area) {
    }

    private static Body body(Minecraft mc) {
        Body found = find(Compat.screen(mc), null, 0);
        check(found != null, "a window with a text");
        return found;
    }

    private static Body find(GuiEventListener node, AbstractScrollArea area, int depth) {
        if (node instanceof MultiLineTextWidget text && area != null) {
            Lines lines = new Lines();
            text.visitLines(lines);
            if (lines.texts.size() > 1) {
                return new Body(text, lines.tops, lines.texts, area);
            }
        }
        if (depth > 12 || !(node instanceof ContainerEventHandler holder)) {
            return null;
        }
        AbstractScrollArea inner = node instanceof AbstractScrollArea scrolls ? scrolls : area;
        for (GuiEventListener child : holder.children()) {
            Body body = find(child, inner, depth + 1);
            if (body != null) {
                return body;
            }
        }
        return null;
    }

    private static final class Lines implements ActiveTextCollector {
        private ActiveTextCollector.Parameters parameters = new ActiveTextCollector.Parameters(new Matrix3x2f());
        final List<Integer> tops = new ArrayList<>();
        final List<String> texts = new ArrayList<>();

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
            StringBuilder line = new StringBuilder();
            text.accept((index, style, codePoint) -> {
                line.appendCodePoint(codePoint);
                return true;
            });
            tops.add(y);
            texts.add(line.toString());
        }

        @Override
        public void acceptScrolling(Component message, int centerX, int left, int right, int top, int bottom,
                                    ActiveTextCollector.Parameters lineParameters) {
        }
    }

    private static void check(boolean holds, String what) {
        if (!holds) {
            throw new AssertionError("DIALOG-WHEEL: expected " + what);
        }
    }
}
