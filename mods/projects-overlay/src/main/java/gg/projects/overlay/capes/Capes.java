package gg.projects.overlay.capes;

import com.google.gson.JsonArray;
import com.google.gson.JsonObject;
import com.google.gson.JsonPrimitive;
import com.mojang.blaze3d.platform.NativeImage;
import gg.projects.overlay.OverlayClient;
import gg.projects.overlay.bridge.BridgeClient;
import gg.projects.overlay.bridge.Protocol;
import gg.projects.overlay.compat.GuiCompat;
import java.io.ByteArrayInputStream;
import java.io.IOException;
import java.util.ArrayList;
import java.util.List;
import net.minecraft.client.Minecraft;
import net.minecraft.client.multiplayer.ClientLevel;
import net.minecraft.client.multiplayer.PlayerInfo;
import net.minecraft.client.player.AbstractClientPlayer;
import net.minecraft.core.ClientAsset;
import net.minecraft.resources.Identifier;
import net.minecraft.world.entity.Avatar;
import net.minecraft.world.entity.player.PlayerModelPart;
import net.minecraft.world.entity.player.PlayerSkin;
import org.slf4j.Logger;
import org.slf4j.LoggerFactory;

/**
 * Crew capes on players (CREW-CAPE): on Projects, while the launcher's switch is on, the players seen are asked about
 * once ({@link Protocol#capeWho}) and those who wear their crew's cape are drawn with it, the elytra too (its wings are in
 * the same picture). The chosen cape goes over any other the player has; a player who switched their cape off in the
 * game's skin settings has neither. The mod never goes to the network. Render thread only.
 */
public final class Capes {
    private static final Logger LOG = LoggerFactory.getLogger("projects-overlay");
    /** The players seen are gone through once a second; that is also the most the launcher is asked. */
    private static final int LOOK_TICKS = 20;

    private static final CapeBook<ClientAsset.Texture, PlayerSkin> BOOK = new CapeBook<>();
    private static final CapeBook.Textures<ClientAsset.Texture> TEXTURES = new CapeBook.Textures<>() {
        @Override
        public ClientAsset.Texture upload(String sha, byte[] png) {
            NativeImage image;
            try {
                image = NativeImage.read(new ByteArrayInputStream(png));
            } catch (IOException | RuntimeException e) {
                LOG.warn("A crew cape's picture could not be read: {}", e.toString());
                return null;
            }
            if (image.getWidth() != CapePng.WIDTH || image.getHeight() != CapePng.HEIGHT) {
                image.close();
                return null;
            }
            // One name per picture: the game keeps what it makes for a texture's name for good.
            Identifier id = Identifier.fromNamespaceAndPath("projects_overlay", "capes/" + sha);
            GuiCompat.addTexture(id, () -> "Crew cape " + sha, image);
            return new ClientAsset.ResourceTexture(id, id);
        }

        @Override
        public void release(ClientAsset.Texture texture) {
            GuiCompat.releaseTexture(texture.texturePath());
        }
    };

    /** The launcher draws capes now ({@code capes} in its welcome). */
    private static boolean on;
    /** Something went wrong while drawing: no cape for the rest of this game. */
    private static boolean broken;
    private static int tick;
    private static int nextLook;
    private static ClientLevel level;

    private Capes() {
    }

    /**
     * {@code skin} with the crew cape of {@code avatar} on it, or as it is. Called for every player drawn, each frame: the
     * dressed skin is made once and kept while the game's own stays the same.
     */
    public static PlayerSkin dress(Avatar avatar, PlayerSkin skin) {
        if (BOOK.bare() || broken || !(avatar instanceof AbstractClientPlayer player)) {
            return skin;
        }
        try {
            CapeBook.Player<ClientAsset.Texture, PlayerSkin> known = BOOK.player(player.getGameProfile().name());
            // The game looks at the cape part for a cape only: a skin's own wings would show with it switched off.
            if (known == null || player.getUUID().version() == 2 || !player.isModelPartShown(PlayerModelPart.CAPE)) {
                return skin;
            }
            ClientAsset.Texture cape = BOOK.drawn(known, tick);
            if (cape == null) {
                return skin;
            }
            if (known.with != cape || !sameBody(known.skin, skin)) {
                known.dressed = new PlayerSkin(skin.body(), cape, cape, skin.model(), skin.secure());
                known.skin = skin;
                known.with = cape;
            }
            return known.dressed;
        } catch (RuntimeException e) {
            broken = true;
            LOG.warn("Crew capes are off for this game", e);
            return skin;
        }
    }

    /** What a dressed skin takes from the game's own. Other cape mods make a new skin at every call. */
    private static boolean sameBody(PlayerSkin a, PlayerSkin b) {
        return a == b || a.body() == b.body() && a.model() == b.model() && a.secure() == b.secure();
    }

    public static void tick(Minecraft mc, OverlayClient client, BridgeClient bridge) {
        if (!on) {
            return;
        }
        tick++;
        if (broken) {
            off();
            return;
        }
        BOOK.tick(tick, TEXTURES);
        if (mc.level != level) {
            level = mc.level;
            if (level == null || !client.onProjects()) {
                BOOK.left(TEXTURES);
            }
        }
        if (tick - nextLook < 0 || level == null || mc.player == null || !client.onProjects()) {
            return;
        }
        nextLook = tick + LOOK_TICKS;
        List<String> ask = BOOK.look(seen(mc));
        if (!ask.isEmpty() && bridge.send(Protocol.capeWho(ask))) {
            BOOK.asked(ask);
        }
    }

    /** The real players in the world, then those in the tab list. */
    private static List<String> seen(Minecraft mc) {
        List<String> names = new ArrayList<>();
        for (AbstractClientPlayer player : mc.level.players()) {
            String name = player.getGameProfile().name();
            if (CapeBook.real(name, player.getUUID())) {
                names.add(name);
            }
        }
        for (PlayerInfo player : mc.player.connection.getOnlinePlayers()) {
            String name = player.getProfile().name();
            if (CapeBook.real(name, player.getProfile().id())) {
                names.add(name);
            }
        }
        return names;
    }

    /** The launcher's frames about capes, in both modes of the mod; whether this was one. */
    public static boolean onFrame(JsonObject frame) {
        switch (Protocol.type(frame)) {
            case "capes" -> {
                if (on) {
                    BOOK.answer(frame, TEXTURES);
                }
            }
            case "capes-new" -> BOOK.changed();
            case "capes-off" -> off();
            default -> {
                return false;
            }
        }
        return true;
    }

    /** The launcher's greeting, the first one or a new one: capes are drawn while it names them. */
    public static void welcome(JsonObject frame) {
        boolean named = frame.get("features") instanceof JsonArray features
            && features.contains(new JsonPrimitive(Protocol.CAPES));
        if (!named) {
            off();
        } else if (!broken) {
            on = true;
        }
    }

    /** No launcher, or its switch is off: every cape goes at once, its texture with it. */
    public static void off() {
        on = false;
        level = null;
        BOOK.clear(TEXTURES);
    }

    /** Pictures on the GPU now (the game test's look). */
    public static int textures() {
        return BOOK.textures();
    }
}
