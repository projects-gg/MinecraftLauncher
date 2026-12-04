package gg.projects.overlay.dev;

import com.google.gson.GsonBuilder;
import com.google.gson.JsonArray;
import com.google.gson.JsonObject;
import gg.projects.overlay.compat.Compat;
import java.io.IOException;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import net.fabricmc.api.ClientModInitializer;
import net.fabricmc.fabric.api.client.event.lifecycle.v1.ClientTickEvents;
import net.minecraft.client.Minecraft;
import net.minecraft.client.Screenshot;
import net.minecraft.client.gui.screens.ConnectScreen;
import net.minecraft.client.gui.screens.DisconnectedScreen;
import net.minecraft.client.gui.screens.Screen;
import net.minecraft.client.gui.screens.TitleScreen;
import org.slf4j.Logger;
import org.slf4j.LoggerFactory;

/**
 * Development-only check of "Sunucuların Kaynak Paketleri Hatırlansın" (PACK-MEMORY), enabled with
 * {@code -Dprojects.overlay.dev.script=packmemory}. A run is started the way the launcher starts Play: the game's quick
 * play into a local test server ({@code -Povl.quickPlayServer=}) whose {@code server.properties} may push a resource
 * pack, with {@code -Dprojects.overlay.fastpacks=on} and {@code -Dprojects.overlay.packmemory=on} (or {@code off}) in
 * {@code -Povl.jvmArgs}; {@code -Dprojects.overlay.dev.packmemory=<name>} names the run's results. It records when the
 * game's loading overlay shows and goes (the start's own load, then every reload), the screens, and when the player is
 * in the world with nothing over it; there it takes a screenshot, writes the packs in use and closes the game. A join
 * that ends on the game's error screen or the title screen closes it too, once the loads after it are over, and so does
 * a start without quick play once its title screen rests. Which packs each load applied is in the game's log
 * ("Reloading ResourceManager"), what the preload did in the overlay's lines.
 */
public final class PackMemoryScenario implements ClientModInitializer {
    private static final Logger LOG = LoggerFactory.getLogger("PACK-MEMORY scenario");

    private final JsonObject results = new JsonObject();
    private final JsonArray events = new JsonArray();
    private final long runStarted = System.nanoTime();
    private String variant;
    private Path out;
    private boolean done;
    private boolean overlay;
    private int overlays;
    private boolean joining;
    private int worldTicks;
    private int restTicks;
    private int titleTicks;
    private Object lastScreen = "start";

    @Override
    public void onInitializeClient() {
        if (!"packmemory".equals(System.getProperty("projects.overlay.dev.script"))) {
            return;
        }
        variant = System.getProperty("projects.overlay.dev.packmemory", "run");
        out = Path.of(System.getProperty("projects.overlay.dev.out", "packmemory-out")).toAbsolutePath();
        results.addProperty("variant", variant);
        results.addProperty("minecraft", Compat.VERSION);
        results.addProperty("fastPacksArg", String.valueOf(System.getProperty("projects.overlay.fastpacks")));
        results.addProperty("packMemoryArg", String.valueOf(System.getProperty("projects.overlay.packmemory")));
        ClientTickEvents.END_CLIENT_TICK.register(this::tick);
        LOG.info("PACK-MEMORY scenario on (run {}); results in {}", variant, out);
    }

    private void tick(Minecraft mc) {
        if (done) {
            return;
        }
        mc.options.pauseOnLostFocus = false;
        boolean showing = Compat.overlayShowing(mc);
        if (showing != overlay) {
            overlay = showing;
            if (showing) {
                overlays++;
            }
            event("overlay", showing ? "shows" : "gone");
        }
        Screen screen = Compat.screen(mc);
        Object kind = screen == null ? "none" : screen.getClass().getSimpleName();
        if (!kind.equals(lastScreen)) {
            lastScreen = kind;
            event("screen", String.valueOf(kind));
        }
        if (screen instanceof ConnectScreen) {
            joining = true;
        }
        if (seconds() > 240) {
            results.addProperty("timedOut", true);
            finish(mc);
            return;
        }
        if (showing) {
            restTicks = 0;
            titleTicks = 0;
            return;
        }
        if (!joining && screen instanceof TitleScreen && ++titleTicks >= 120) {
            // A start without quick play: the title screen rests with nothing loaded ahead.
            results.addProperty("endedOn", "TitleScreen");
            shot(mc, "title");
            finish(mc);
            return;
        }
        if (joining && mc.level == null && (screen instanceof DisconnectedScreen || screen instanceof TitleScreen)) {
            // The join failed or ended: the packs loaded with the game's start go (one more load), then the menus rest.
            if (++restTicks == 100) {
                results.addProperty("endedOn", String.valueOf(kind));
                shot(mc, "menu");
            }
            if (restTicks >= 120) {
                finish(mc);
            }
            return;
        }
        if (mc.level == null || mc.player == null || screen != null) {
            return;
        }
        if (worldTicks++ == 0) {
            results.addProperty("worldAt", seconds());
            event("world", "on screen");
        }
        if (worldTicks == 60) {
            shot(mc, "in-world");
        }
        if (worldTicks >= 80) {
            results.addProperty("inWorld", true);
            finish(mc);
        }
    }

    private void finish(Minecraft mc) {
        if (done) {
            return;
        }
        done = true;
        results.addProperty("overlays", overlays);
        results.addProperty("runSeconds", seconds());
        JsonArray packs = new JsonArray();
        mc.getResourcePackRepository().getSelectedIds().forEach(packs::add);
        results.add("selectedPacks", packs);
        results.add("events", events);
        try {
            Files.createDirectories(out);
            Files.writeString(out.resolve("packmemory-" + variant + "-results.json"),
                new GsonBuilder().setPrettyPrinting().create().toJson(results), StandardCharsets.UTF_8);
        } catch (IOException e) {
            LOG.error("could not write results", e);
        }
        mc.stop();
    }

    private void shot(Minecraft mc, String name) {
        String file = String.format("packmemory-%s-%s.png", variant, name);
        Screenshot.grab(mc.gameDirectory, file, DevCompat.mainTarget(mc), 1,
            message -> LOG.info("screenshot {}: {}", name, message.getString()));
        event("shot", file);
    }

    private double seconds() {
        return Math.round((System.nanoTime() - runStarted) / 1e6) / 1000.0;
    }

    private void event(String kind, String value) {
        JsonObject e = new JsonObject();
        e.addProperty("t", seconds());
        e.addProperty(kind, value);
        events.add(e);
        LOG.info("{}: {}", kind, value);
    }
}
