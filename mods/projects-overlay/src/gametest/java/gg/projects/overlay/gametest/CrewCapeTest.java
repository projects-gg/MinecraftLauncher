package gg.projects.overlay.gametest;

import com.google.gson.JsonObject;
import com.mojang.blaze3d.platform.InputConstants;
import gg.projects.overlay.capes.Capes;
import java.io.IOException;
import java.io.InputStream;
import java.net.ServerSocket;
import java.util.Base64;
import java.util.Properties;
import net.fabricmc.fabric.api.client.gametest.v1.FabricClientGameTest;
import net.fabricmc.fabric.api.client.gametest.v1.context.ClientGameTestContext;
import net.fabricmc.fabric.api.client.gametest.v1.context.TestDedicatedServerContext;
import net.fabricmc.fabric.api.client.gametest.v1.context.TestSingleplayerContext;
import net.minecraft.client.CameraType;
import net.minecraft.client.Minecraft;
import net.minecraft.client.gui.screens.TitleScreen;
import net.minecraft.client.multiplayer.ServerData;
import net.minecraft.client.renderer.entity.state.AvatarRenderState;
import net.minecraft.core.ClientAsset;
import net.minecraft.world.entity.player.PlayerModelPart;
import net.minecraft.world.entity.player.PlayerSkin;

/**
 * A crew cape on a player, in a real game, on the jar players get: in singleplayer, on a server that is not Projects and on
 * Projects, only while the launcher says so, on the back and on an elytra, gone with the player's own cape switch and with
 * the launcher's word. One dedicated server plays both servers, as in {@link CrewCallTest}. What is looked at is the skin
 * the game's own renderer is about to draw, and the pictures.
 */
@SuppressWarnings("UnstableApiUsage")
public final class CrewCapeTest implements FabricClientGameTest {
    private static final String LOBBY = "play.projects.gg";
    private static final String SHA = "c0ffee00c0ffee00";
    private static final int LONG_TICKS = 2_400;
    /** More than two of the mod's looks at who is there. */
    private static final int QUIET_TICKS = 50;

    @Override
    public void runTest(ClientGameTestContext context) {
        context.waitForScreen(TitleScreen.class);
        int port = freePort();
        Properties properties = new Properties();
        properties.setProperty("server-port", String.valueOf(port));
        properties.setProperty("max-players", "4");
        try (FakeLauncher launcher = new FakeLauncher()) {
            String me = alone(context, launcher);
            try (TestDedicatedServerContext server = context.worldBuilder().createServer(properties);
                // Its type has another name in Fabric API before Minecraft 26.2.
                var elsewhere = server.connect()) {
                together(context, launcher, server, me, port);
            }
        }
    }

    /** In singleplayer, the player alone: nothing until the launcher says so, then their own cape. */
    private static String alone(ClientGameTestContext context, FakeLauncher launcher) {
        try (TestSingleplayerContext world = context.worldBuilder().create()) {
            context.waitFor(mc -> mc.player != null && launcher.greeted(), LONG_TICKS);
            String me = context.computeOnClient(mc -> mc.player.getGameProfile().name());
            context.waitTicks(QUIET_TICKS);
            expect(asks(launcher, me) == 0, "nobody is asked about before the launcher draws capes");
            launcher.send(welcome("\"friends\",\"capes\""));
            waitForAsks(context, launcher, me, 1);
            launcher.send(capes(me, true));
            context.waitFor(CrewCapeTest::wearsIt, LONG_TICKS);
            context.waitTicks(QUIET_TICKS);
            expect(asks(launcher, me) == 1, "a player is asked about once");
            expect(context.computeOnClient(mc -> Capes.textures()) == 1, "one picture is up");
            return me;
        }
    }

    /** On a server that is not Projects, then on Projects. */
    private static void together(ClientGameTestContext context, FakeLauncher launcher, TestDedicatedServerContext server,
        String me, int port) {
        // Met before on this launcher connection: the cape is there without an ask.
        context.waitFor(CrewCapeTest::wearsIt, LONG_TICKS);
        context.waitTicks(QUIET_TICKS);
        expect(asks(launcher, me) == 1, "a player met before is not asked about again");
        context.runOnClient(mc -> mc.options.setCameraType(CameraType.THIRD_PERSON_BACK));
        server.runCommand("attribute @a minecraft:camera_distance base set 2");
        server.runCommand("time set 1000");
        context.getInput().pressKey(InputConstants.KEY_F1);
        context.waitTicks(40);
        context.takeScreenshot("overlay-cape-back");
        server.runCommand("item replace entity @a armor.chest with minecraft:elytra");
        context.waitTicks(20);
        context.takeScreenshot("overlay-cape-elytra");

        // The game's own cape switch: nothing of ours, the wings neither.
        switchCape(context, false);
        context.waitFor(mc -> !wearsIt(mc), LONG_TICKS);
        context.waitTicks(10);
        context.takeScreenshot("overlay-cape-switched-off");
        switchCape(context, true);
        context.waitFor(CrewCapeTest::wearsIt, LONG_TICKS);

        // A changed list: asked again here too, and the cape stays until the answer. The picture comes once only.
        launcher.send("{\"t\":\"capes-new\"}");
        waitForAsks(context, launcher, me, 2);
        expect(context.computeOnClient(CrewCapeTest::wearsIt), "the cape stays until the answer");
        launcher.send(capes(me, false));
        context.waitTicks(QUIET_TICKS);
        expect(context.computeOnClient(CrewCapeTest::wearsIt), "the picture came before");

        // On to Projects.
        launcher.send(connect("k1", LOBBY, port));
        context.waitFor(mc -> playingOn(mc, LOBBY), LONG_TICKS);
        context.waitFor(CrewCapeTest::wearsIt, LONG_TICKS);
        context.waitTicks(QUIET_TICKS);
        expect(asks(launcher, me) == 2, "nor is a player met before on Projects");

        // The launcher's switch.
        launcher.send("{\"t\":\"capes-off\"}");
        context.waitFor(mc -> !wearsIt(mc) && Capes.textures() == 0, LONG_TICKS);
        launcher.send(welcome("\"friends\""));
        context.waitTicks(QUIET_TICKS);
        expect(asks(launcher, me) == 2, "nobody is asked about with the switch off");
        // The last one: the release looks for it to know the whole test ran (overlay-auto.mjs).
        context.takeScreenshot("overlay-cape-gone");
        context.getInput().pressKey(InputConstants.KEY_F1);
        context.runOnClient(mc -> mc.options.setCameraType(CameraType.FIRST_PERSON));
    }

    /** The cape's switch in the game's skin settings: the server hears it once that screen closes. */
    private static void switchCape(ClientGameTestContext context, boolean on) {
        context.runOnClient(mc -> {
            mc.options.setModelPart(PlayerModelPart.CAPE, on);
            mc.options.broadcastOptions();
        });
    }

    /** The skin the game's renderer is about to draw the player with has the crew's cape and wings. */
    private static boolean wearsIt(Minecraft mc) {
        if (mc.player == null) {
            return false;
        }
        PlayerSkin skin = ((AvatarRenderState) mc.getEntityRenderDispatcher().extractEntity(mc.player, 1f)).skin;
        return ours(skin.cape()) && ours(skin.elytra());
    }

    private static boolean ours(ClientAsset.Texture texture) {
        return texture != null && texture.texturePath().toString().equals("projects_overlay:capes/" + SHA);
    }

    private static void waitForAsks(ClientGameTestContext context, FakeLauncher launcher, String name, int times) {
        context.waitFor(mc -> asks(launcher, name) >= times, LONG_TICKS);
    }

    private static long asks(FakeLauncher launcher, String name) {
        return launcher.frames().stream().filter(frame -> names(frame, name)).count();
    }

    private static boolean names(JsonObject frame, String name) {
        return frame.get("t").getAsString().equals("cape-who") && frame.get("names").toString().contains("\"" + name + "\"");
    }

    private static String welcome(String features) {
        return "{\"t\":\"welcome\",\"proto\":1,\"launcher\":\"gametest\",\"me\":{\"name\":\"KumPasta\"},\"dnd\":false,"
            + "\"reducedMotion\":false,\"lang\":\"tr\",\"features\":[" + features + "]}";
    }

    private static String capes(String name, boolean picture) {
        return "{\"t\":\"capes\",\"who\":{\"" + name + "\":\"" + SHA + "\"},\"art\":{"
            + (picture ? "\"" + SHA + "\":\"" + png() + "\"" : "") + "}}";
    }

    /** A cape as the launcher makes them: the back, and the wings from it. */
    private static String png() {
        try (InputStream in = CrewCapeTest.class.getResourceAsStream("/crew-cape.png")) {
            return Base64.getEncoder().encodeToString(in.readAllBytes());
        } catch (IOException e) {
            throw new IllegalStateException(e);
        }
    }

    private static String connect(String id, String host, int port) {
        return "{\"t\":\"connect\",\"id\":\"" + id + "\",\"host\":\"" + host + "\",\"port\":" + port + "}";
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
            throw new AssertionError("Crew cape: " + what);
        }
    }
}
