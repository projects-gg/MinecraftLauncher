package gg.projects.overlay.gametest;

import com.mojang.blaze3d.platform.InputConstants;
import gg.projects.overlay.compat.Compat;
import gg.projects.overlay.connect.Route;
import gg.projects.overlay.connect.RoutePayload;
import gg.projects.overlay.ui.panel.JoinScreen;
import gg.projects.overlay.ui.panel.OverlayScreen;
import java.io.IOException;
import java.net.ServerSocket;
import java.util.List;
import java.util.Properties;
import java.util.concurrent.CopyOnWriteArrayList;
import net.fabricmc.fabric.api.client.gametest.v1.FabricClientGameTest;
import net.fabricmc.fabric.api.client.gametest.v1.context.ClientGameTestContext;
import net.fabricmc.fabric.api.client.gametest.v1.context.TestDedicatedServerContext;
import net.fabricmc.fabric.api.command.v2.CommandRegistrationCallback;
import net.fabricmc.fabric.api.networking.v1.ServerPlayNetworking;
import net.minecraft.client.Minecraft;
import net.minecraft.client.gui.screens.TitleScreen;
import net.minecraft.client.multiplayer.ServerData;
import net.minecraft.commands.Commands;
import net.minecraft.server.level.ServerPlayer;

/**
 * A crew call from one of our games, in a real game on a real server, on the jar players get: the player is on another
 * server, the launcher says to go to Projects and on to the sub-server the call waits on, and the lobby gets that
 * sub-server's command exactly once, only after its {@code ready}. Joining Projects again without a call sends nothing.
 *
 * <p>One dedicated server plays both places: as {@code localhost} it is the other server, as {@code play.projects.gg} the
 * lobby. The game's own hosts file (build.gradle, {@code jdk.net.hosts.file}) points that name at this computer, so the
 * real server is never reached.
 */
@SuppressWarnings("UnstableApiUsage")
public final class CrewCallTest implements FabricClientGameTest {
    private static final String LOBBY = "play.projects.gg";
    private static final String COMMAND = "gametest-multigames";
    private static final String ROUTE = "{\"name\":\"MultiGames\",\"command\":\"/" + COMMAND + "\"}";
    /** Ticks in which something that must not happen would have happened. */
    private static final int QUIET_TICKS = 40;
    /** A join from its start to its end, and the back-off of a bridge that found no launcher before. */
    private static final int LONG_TICKS = 2_400;
    /** Who sent the sub-server's command, in order: the server's thread writes. */
    private static final List<String> SENT = new CopyOnWriteArrayList<>();

    @Override
    public void runTest(ClientGameTestContext context) {
        context.waitForScreen(TitleScreen.class);
        CommandRegistrationCallback.EVENT.register((dispatcher, registries, selection) ->
            dispatcher.register(Commands.literal(COMMAND).executes(command -> {
                SENT.add(command.getSource().getTextName());
                return 1;
            })));
        int port = freePort();
        Properties properties = new Properties();
        properties.setProperty("server-port", String.valueOf(port));
        properties.setProperty("max-players", "4");
        try (FakeLauncher launcher = new FakeLauncher();
            TestDedicatedServerContext server = context.worldBuilder().createServer(properties);
            // Its type has another name in Fabric API before Minecraft 26.2.
            var elsewhere = server.connect()) {
            // The game's own first notices stand where the panel draws: they go by themselves.
            context.waitTicks(260);
            context.getInput().pressKey(InputConstants.KEY_F7);
            context.waitForScreen(OverlayScreen.class);
            context.waitFor(mc -> launcher.greeted(), LONG_TICKS);
            showCall(context, launcher);
            expect(!hears(server), "no route waits: the server hears of no channel");

            // "Geliyorum" on the call: the lobby, then the command once, after its ready and never before.
            launcher.send(connect("c1", LOBBY, port, ROUTE));
            context.waitFor(mc -> playingOn(mc, LOBBY), LONG_TICKS);
            for (int ticks = 0; ticks < LONG_TICKS && !hears(server); ticks++) {
                context.waitTick();
            }
            expect(hears(server), "a route waits: the lobby hears of its channel");
            context.waitTicks(QUIET_TICKS);
            expect(SENT.isEmpty(), "nothing goes before the lobby's ready");
            ready(server);
            ready(server);
            context.waitFor(mc -> !SENT.isEmpty(), LONG_TICKS);
            context.waitTicks(10);
            context.takeScreenshot("overlay-call-route");
            context.waitTicks(QUIET_TICKS);
            expect(SENT.size() == 1, "the command goes once, not " + SENT);
            // The channel stays while the travel card does (the switch may still be on its way); nothing more goes.
            ready(server);
            context.waitTicks(QUIET_TICKS);
            expect(SENT.size() == 1, "a later ready sends nothing, not " + SENT);

            // Elsewhere and back to Projects without a call: the lobby hears of no channel, so nobody is moved.
            launcher.send(connect("c2", "localhost", port, null));
            context.waitFor(mc -> playingOn(mc, "localhost"), LONG_TICKS);
            context.waitTicks(QUIET_TICKS);
            launcher.send(connect("c3", LOBBY, port, null));
            context.waitFor(mc -> playingOn(mc, LOBBY), LONG_TICKS);
            context.waitTicks(QUIET_TICKS);
            expect(!hears(server), "a join without a call waits for no lobby");
            expect(SENT.size() == 1, "a join without a call sends no command, not " + SENT);
        }
    }

    /** The call as the player sees it: the panel, the question behind "Katılın" and the card over the game. */
    private static void showCall(ClientGameTestContext context, FakeLauncher launcher) {
        long now = System.currentTimeMillis();
        launcher.send("{\"t\":\"snapshot\",\"friends\":[{\"id\":\"f1\",\"name\":\"GeceKurdu_\",\"where\":\"projects\","
            + "\"joinable\":true}],\"convs\":[{\"id\":\"crew:1\",\"title\":\"Gece Ekibi\",\"unread\":0}],"
            + "\"calls\":[{\"id\":\"c1\",\"crew\":\"Gece Ekibi\",\"from\":\"GeceKurdu_\",\"since\":" + now
            + ",\"until\":" + (now + 600_000) + ",\"answers\":{\"coming\":1,\"soon\":0,\"cant\":0},\"mine\":null,"
            + "\"where\":\"projects\",\"mode\":\"pixel_strike\",\"route\":" + ROUTE + "}],\"dnd\":false}");
        context.waitTicks(20);
        context.takeScreenshot("overlay-call-panel");
        context.runOnClient(mc -> {
            OverlayScreen panel = (OverlayScreen) Compat.screen(mc);
            Compat.setScreen(mc, new JoinScreen(panel, new JoinScreen.Target(null, "GeceKurdu_", LOBBY, true,
                "pixel_strike", new Route.Pick("MultiGames", "/" + COMMAND))));
        });
        context.waitTicks(20);
        context.takeScreenshot("overlay-call-join");
        context.setScreen(() -> null);
        context.waitTicks(4);
        launcher.send("{\"t\":\"toast\",\"kind\":\"call\",\"key\":\"c1\",\"title\":\"Gece Ekibi\","
            + "\"body\":\"GeceKurdu_\",\"mode\":\"pixel_strike\"}");
        context.waitTicks(20);
        context.takeScreenshot("overlay-call-toast");
    }

    private static String connect(String id, String host, int port, String route) {
        return "{\"t\":\"connect\",\"id\":\"" + id + "\",\"host\":\"" + host + "\",\"port\":" + port
            + (route == null ? "" : ",\"route\":" + route) + "}";
    }

    /** The lobby's word that the player is through its login: what its Skript sends. */
    private static void ready(TestDedicatedServerContext server) {
        server.runOnServer(s -> s.getPlayerList().getPlayers().forEach(player ->
            ServerPlayNetworking.send(player, new RoutePayload("{\"t\":\"ready\",\"v\":1}"))));
    }

    private static boolean hears(TestDedicatedServerContext server) {
        return server.computeOnServer(s -> s.getPlayerList().getPlayers().stream().anyMatch(CrewCallTest::hears));
    }

    private static boolean hears(ServerPlayer player) {
        return ServerPlayNetworking.canSend(player, RoutePayload.TYPE);
    }

    private static boolean playingOn(Minecraft mc, String host) {
        ServerData server = mc.getCurrentServer();
        return mc.player != null && mc.level != null && server != null && server.ip.startsWith(host);
    }

    private static int freePort() {
        try (ServerSocket socket = new ServerSocket(0)) {
            return socket.getLocalPort();
        } catch (IOException e) {
            throw new IllegalStateException(e);
        }
    }

    private static void expect(boolean holds, String what) {
        if (!holds) {
            throw new AssertionError("Crew call: " + what);
        }
    }
}
