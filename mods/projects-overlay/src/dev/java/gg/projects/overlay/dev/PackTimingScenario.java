package gg.projects.overlay.dev;

import gg.projects.overlay.compat.Compat;
import it.unimi.dsi.fastutil.ints.Int2ObjectMap;
import it.unimi.dsi.fastutil.ints.IntList;
import java.io.File;
import java.io.IOException;
import java.lang.management.ManagementFactory;
import java.lang.reflect.Field;
import java.lang.reflect.Method;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.HashMap;
import java.util.HashSet;
import java.util.List;
import java.util.Map;
import java.util.Set;
import java.util.StringJoiner;
import net.fabricmc.api.ClientModInitializer;
import net.fabricmc.fabric.api.client.event.lifecycle.v1.ClientTickEvents;
import net.fabricmc.fabric.api.client.networking.v1.ClientConfigurationConnectionEvents;
import net.minecraft.client.Minecraft;
import net.minecraft.client.Options;
import net.minecraft.client.Screenshot;
import net.minecraft.client.gui.components.Button;
import net.minecraft.client.gui.font.FontManager;
import net.minecraft.client.gui.font.FontSet;
import net.minecraft.client.gui.screens.ConnectScreen;
import net.minecraft.client.gui.screens.Screen;
import net.minecraft.client.gui.screens.TitleScreen;
import net.minecraft.client.gui.screens.multiplayer.JoinMultiplayerScreen;
import net.minecraft.client.input.InputWithModifiers;
import net.minecraft.client.multiplayer.ServerData;
import net.minecraft.client.multiplayer.resolver.ServerAddress;
import net.minecraft.network.chat.CommonComponents;
import net.minecraft.server.packs.FilePackResources;
import net.minecraft.world.Difficulty;
import net.minecraft.world.level.GameType;
import net.minecraft.world.level.LevelSettings;
import net.minecraft.world.level.WorldDataConfiguration;
import net.minecraft.world.level.levelgen.WorldOptions;
import org.slf4j.Logger;
import org.slf4j.LoggerFactory;

/**
 * Development-only clock for resource pack loads (PACK-2220), enabled with
 * {@code -Dprojects.overlay.dev.script=packtiming}. It writes one log line per step, {@code TIMING <epoch ms> <step>
 * <value>}: the JVM's start, the title screen, each configuration with a server and its end, each screen, and when the
 * player can play (in the world, no screen, no loading overlay). The game's own lines give the rest ("Reloading
 * ResourceManager", a pack's answers to the server). A harness drives it through the command file named by
 * {@code -Dprojects.overlay.dev.cmd=}: one command a line, each line run once ({@code connect <host:port>},
 * {@code disconnect}, {@code cancel}, {@code world <folder>}, {@code leaveworld}, {@code shot <name>}, {@code mem},
 * {@code fonts}, {@code packs}, {@code stop}). It works in a real installation too, beside the
 * player's other mods ({@code gradlew devJar}).
 */
public final class PackTimingScenario implements ClientModInitializer {
    private static final Logger LOG = LoggerFactory.getLogger("PACK-TIMING");

    private Path commands;
    private int commandsRun;
    private int ticks;
    private boolean titleSeen;
    private boolean playing;
    private boolean overlay;
    private Object lastScreen = "start";

    @Override
    public void onInitializeClient() {
        if (!"packtiming".equals(System.getProperty("projects.overlay.dev.script"))) {
            return;
        }
        commands = Path.of(System.getProperty("projects.overlay.dev.cmd", "packtiming-cmd.txt")).toAbsolutePath();
        LOG.info("TIMING {} {} {}", ManagementFactory.getRuntimeMXBean().getStartTime(), "jvm", Compat.VERSION);
        mark("mods", "initialized");
        ClientConfigurationConnectionEvents.START.register((handler, client) -> mark("config", "begins"));
        ClientConfigurationConnectionEvents.COMPLETE.register((handler, client) -> mark("config", "ends"));
        ClientTickEvents.END_CLIENT_TICK.register(this::tick);
    }

    private void tick(Minecraft mc) {
        mc.options.pauseOnLostFocus = false;
        boolean showing = Compat.overlayShowing(mc);
        if (showing != overlay) {
            overlay = showing;
            mark("overlay", showing ? "shows" : "gone");
        }
        Screen screen = Compat.screen(mc);
        Object kind = screen == null ? "none" : screen.getClass().getSimpleName();
        if (!kind.equals(lastScreen)) {
            lastScreen = kind;
            mark("screen", String.valueOf(kind));
        }
        if (!titleSeen && screen instanceof TitleScreen && !showing) {
            titleSeen = true;
            mark("title", "rests");
        }
        boolean inWorld = mc.level != null && mc.player != null && screen == null && !showing;
        if (inWorld != playing) {
            playing = inWorld;
            mark("playable", inWorld ? "yes" : "no");
        }
        if (++ticks % 4 == 0) {
            runCommands(mc);
        }
    }

    private void runCommands(Minecraft mc) {
        List<String> lines;
        try {
            if (!Files.isRegularFile(commands)) {
                return;
            }
            String text = Files.readString(commands, StandardCharsets.UTF_8);
            // A line the harness is still writing waits for its end.
            lines = text.substring(0, text.lastIndexOf('\n') + 1).lines().toList();
        } catch (IOException e) {
            return;
        }
        while (commandsRun < lines.size()) {
            String line = lines.get(commandsRun++).strip();
            if (!line.isEmpty()) {
                mark("command", line);
                run(mc, line);
            }
        }
    }

    private void run(Minecraft mc, String line) {
        int space = line.indexOf(' ');
        String command = space < 0 ? line : line.substring(0, space);
        String value = space < 0 ? "" : line.substring(space + 1).strip();
        switch (command) {
            case "connect" -> ConnectScreen.startConnecting(new JoinMultiplayerScreen(new TitleScreen()), mc,
                ServerAddress.parseString(value), server(mc, value), false, null);
            case "disconnect" -> {
                if (mc.getConnection() != null) {
                    mc.getConnection().getConnection().disconnect(net.minecraft.network.chat.Component.literal("timing"));
                }
            }
            case "cancel" -> {
                // The connection screen's own button, as a player's click on it.
                if (Compat.screen(mc) instanceof ConnectScreen connecting) {
                    connecting.children().stream().filter(Button.class::isInstance).map(Button.class::cast)
                        .filter(button -> button.getMessage().equals(CommonComponents.GUI_CANCEL)).findFirst()
                        .ifPresentOrElse(button -> {
                            button.onPress(new InputWithModifiers() {
                                @Override
                                public int input() {
                                    return 257;
                                }

                                @Override
                                public int modifiers() {
                                    return 0;
                                }
                            });
                            mark("cancel", "pressed");
                        }, () -> mark("cancel", "no button"));
                } else {
                    mark("cancel", "no connection screen");
                }
            }
            case "world" -> world(mc, value);
            case "leaveworld" -> mc.disconnectFromWorld(net.minecraft.network.chat.Component.literal("timing"));
            case "shot" -> Screenshot.grab(mc.gameDirectory, "timing-" + value + ".png", DevCompat.mainTarget(mc), 1,
                message -> LOG.info("screenshot {}", message.getString()));
            case "mem" -> {
                System.gc();
                long heap = ManagementFactory.getMemoryMXBean().getHeapMemoryUsage().getUsed();
                mark("heapMB", String.valueOf(heap >> 20));
            }
            case "fonts" -> fonts(mc);
            case "packs" -> packs(mc);
            case "stop" -> mc.stop();
            default -> LOG.warn("unknown command {}", line);
        }
    }

    /** The player's own world {@code name}, flat, made the first time. */
    private static void world(Minecraft mc, String name) {
        if (mc.getLevelSource().levelExists(name)) {
            mc.createWorldOpenFlows().openWorld(name, () -> Compat.setScreen(mc, new TitleScreen()));
            return;
        }
        LevelSettings settings = new LevelSettings(name, GameType.CREATIVE,
            new LevelSettings.DifficultySettings(Difficulty.PEACEFUL, false, false), true, WorldDataConfiguration.DEFAULT);
        mc.createWorldOpenFlows().createFreshLevel(
            name, settings, new WorldOptions(2220L, false, false), DevCompat.flatWorld(), new TitleScreen());
    }

    /** The files of the server packs the game's resources come from now: the cache names them by SHA-1. */
    private static void packs(Minecraft mc) {
        StringJoiner files = new StringJoiner(" ", "[", "]");
        mc.getResourceManager().listPacks().filter(pack -> pack.packId().startsWith("server/")).forEach(pack -> {
            try {
                Object main = pack;
                if (!(pack instanceof FilePackResources)) {
                    // A pack with overlays for some versions is wrapped, by a class of another name in each version.
                    for (Field field : pack.getClass().getDeclaredFields()) {
                        if (value(pack.getClass(), field.getName(), pack) instanceof FilePackResources file) {
                            main = file;
                        }
                    }
                }
                Object zip = main instanceof FilePackResources ? value(FilePackResources.class, "zipFileAccess", main) : null;
                files.add(zip == null ? pack.getClass().getName() : ((File) value(zip.getClass(), "file", zip)).getName());
            } catch (ReflectiveOperationException e) {
                files.add("unknown");
            }
        });
        mark("packs", files.toString());
    }

    /** Every font as the reload left it against what the game itself works out for it now. */
    private static void fonts(Minecraft mc) {
        try {
            Object manager = value(Minecraft.class, "fontManager", mc);
            Map<?, ?> sets = (Map<?, ?>) value(FontManager.class, "fontSets", manager);
            Method options = FontManager.class.getDeclaredMethod("getFontOptions", Options.class);
            options.setAccessible(true);
            Method select = FontSet.class.getDeclaredMethod("selectProviders", List.class, Set.class);
            select.setAccessible(true);
            int glyphs = 0;
            int different = 0;
            for (Object set : sets.values()) {
                List<?> active = (List<?>) value(FontSet.class, "activeProviders", set);
                @SuppressWarnings("unchecked")
                Int2ObjectMap<IntList> byWidth = (Int2ObjectMap<IntList>) value(FontSet.class, "glyphsByWidth", set);
                Map<Integer, Set<Integer>> before = widths(byWidth);
                byWidth.clear();
                List<?> again = (List<?>) select.invoke(set, value(FontSet.class, "allProviders", set), options.invoke(null, mc.options));
                glyphs += before.values().stream().mapToInt(Set::size).sum();
                if (!again.equals(active) || !widths(byWidth).equals(before)) {
                    different++;
                }
            }
            mark("fonts", sets.size() + " sets, " + glyphs + " glyphs, " + different + " different");
        } catch (ReflectiveOperationException | RuntimeException e) {
            LOG.warn("fonts could not be compared", e);
        }
    }

    private static Object value(Class<?> owner, String field, Object of) throws ReflectiveOperationException {
        Field found = owner.getDeclaredField(field);
        found.setAccessible(true);
        return found.get(of);
    }

    private static Map<Integer, Set<Integer>> widths(Int2ObjectMap<IntList> byWidth) {
        Map<Integer, Set<Integer>> widths = new HashMap<>();
        byWidth.forEach((width, glyphs) -> widths.put(width, new HashSet<>(glyphs)));
        return widths;
    }

    /** The server as the player's list holds it (its answer to resource packs), else one that takes them. */
    private static ServerData server(Minecraft mc, String address) {
        var list = new net.minecraft.client.multiplayer.ServerList(mc);
        list.load();
        ServerData listed = list.get(address);
        if (listed != null) {
            return listed;
        }
        ServerData data = new ServerData("timing", address, ServerData.Type.OTHER);
        data.setResourcePackStatus(ServerData.ServerPackStatus.ENABLED);
        return data;
    }

    private static void mark(String step, String value) {
        LOG.info("TIMING {} {} {}", System.currentTimeMillis(), step, value);
    }
}
