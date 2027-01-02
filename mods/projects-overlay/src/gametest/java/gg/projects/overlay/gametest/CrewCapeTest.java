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
import net.minecraft.client.CameraType;
import net.minecraft.client.Minecraft;
import net.minecraft.client.gui.screens.TitleScreen;
import net.minecraft.client.multiplayer.ServerData;
import net.minecraft.client.renderer.entity.state.AvatarRenderState;
import net.minecraft.core.ClientAsset;
import net.minecraft.world.entity.player.PlayerModelPart;
import net.minecraft.world.entity.player.PlayerSkin;

/**
 * A crew cape on a player, in a real game on a real server, on the jar players get: only on Projects and only while the
 * launcher says so, on the back and on an elytra, gone with the player's own cape switch, with the server and with the
 * launcher's word. The server plays both places, as in {@link CrewCallTest}. What is looked at is the skin the game's own
 * renderer is about to draw, and the pictures.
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
        try (FakeLauncher launcher = new FakeLauncher();
            TestDedicatedServerContext server = context.worldBuilder().createServer(properties);
            var elsewhere = server.connect()) {
            context.waitFor(mc -> launcher.greeted(), LONG_TICKS);
            String me = context.computeOnClient(mc -> mc.player.getGameProfile().name());
            launcher.send(welcome("\"friends\",\"capes\""));
            context.waitTicks(QUIET_TICKS);
            expect(asks(launcher, me) == 0, "another server's players are nobody's business");

            launcher.send(connect("k1", LOBBY, port));
            context.waitFor(mc -> playingOn(mc, LOBBY), LONG_TICKS);
            waitForAsks(context, launcher, me, 1);
            launcher.send(capes(me, true));
            context.waitFor(CrewCapeTest::wearsIt, LONG_TICKS);
            context.waitTicks(QUIET_TICKS);
            expect(asks(launcher, me) == 1, "a player is asked about once");
            expect(context.computeOnClient(mc -> Capes.textures()) == 1, "one picture is up");
            context.runOnClient(mc -> mc.options.setCameraType(CameraType.THIRD_PERSON_BACK));
            server.runCommand("attribute @a minecraft:camera_distance base set 2");
            server.runCommand("time set 1000");
            context.getInput().pressKey(InputConstants.KEY_F1);
            context.waitTicks(40);
            context.takeScreenshot("crew-cape-back");
            server.runCommand("item replace entity @a armor.chest with minecraft:elytra");
            context.waitTicks(20);
            context.takeScreenshot("crew-cape-elytra");

            // The game's own cape switch: nothing of ours, the wings neither.
            switchCape(context, false);
            context.waitFor(mc -> !wearsIt(mc), LONG_TICKS);
            context.waitTicks(10);
            context.takeScreenshot("crew-cape-switched-off");
            switchCape(context, true);
            context.waitFor(CrewCapeTest::wearsIt, LONG_TICKS);

            // A changed list: asked again, the cape stays meanwhile.
            launcher.send("{\"t\":\"capes-new\"}");
            waitForAsks(context, launcher, me, 2);
            expect(context.computeOnClient(CrewCapeTest::wearsIt), "the cape stays until the answer");

            // Away and back on one launcher connection: the picture does not come twice, the cape is there.
            launcher.send(connect("k2", "localhost", port));
            context.waitFor(mc -> playingOn(mc, "localhost"), LONG_TICKS);
            context.waitTicks(QUIET_TICKS);
            expect(context.computeOnClient(mc -> Capes.textures()) == 0, "no picture stays up elsewhere");
            expect(asks(launcher, me) == 2, "nobody is asked about elsewhere");
            launcher.send(connect("k3", LOBBY, port));
            context.waitFor(mc -> playingOn(mc, LOBBY), LONG_TICKS);
            waitForAsks(context, launcher, me, 3);
            launcher.send(capes(me, false));
            context.waitFor(CrewCapeTest::wearsIt, LONG_TICKS);

            // The launcher's switch.
            launcher.send("{\"t\":\"capes-off\"}");
            context.waitFor(mc -> !wearsIt(mc) && Capes.textures() == 0, LONG_TICKS);
            launcher.send(welcome("\"friends\""));
            context.waitTicks(QUIET_TICKS);
            expect(asks(launcher, me) == 3, "nobody is asked about with the switch off");
            // The last one: the release looks for it to know the whole test ran (overlay-auto.mjs).
            context.takeScreenshot("crew-cape-gone");
            context.getInput().pressKey(InputConstants.KEY_F1);
            context.runOnClient(mc -> mc.options.setCameraType(CameraType.FIRST_PERSON));
        }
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
