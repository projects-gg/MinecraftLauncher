package gg.projects.overlay.compat;

import com.mojang.blaze3d.platform.NativeImage;
import gg.projects.overlay.tweaks.mixin.TooltipText;
import java.util.Optional;
import java.util.function.BiConsumer;
import java.util.function.BooleanSupplier;
import java.util.function.Supplier;
import net.fabricmc.fabric.api.client.rendering.v1.hud.HudElementRegistry;
import net.fabricmc.fabric.api.client.rendering.v1.hud.VanillaHudElements;
import net.fabricmc.fabric.api.client.screen.v1.ScreenEvents;
import net.minecraft.client.Minecraft;
import net.minecraft.client.gui.GuiGraphicsExtractor;
import net.minecraft.client.gui.components.AbstractWidget;
import net.minecraft.client.gui.components.Tooltip;
import net.minecraft.client.gui.screens.Screen;
import net.minecraft.client.input.KeyEvent;
import net.minecraft.client.renderer.RenderPipelines;
import net.minecraft.client.renderer.texture.DynamicTexture;
import net.minecraft.client.renderer.texture.TextureManager;
import net.minecraft.network.chat.Component;
import net.minecraft.network.chat.FormattedText;
import net.minecraft.network.chat.Style;
import net.minecraft.resources.Identifier;
import org.jetbrains.annotations.Nullable;

/**
 * Drawing, textures and styled text as Minecraft 26.1 to 26.3 have them. 26.4 changed how all of it is called: it has
 * its own copy with the same members (src/mc26_4/java). What differs between 26.1, 26.2 and 26.3 is in {@link Compat}.
 */
public final class GuiCompat {
    /** Draws one frame of a layer of the HUD. */
    @FunctionalInterface
    public interface HudDraw {
        void draw(GuiGraphicsExtractor g);
    }

    /** Runs as a screen draws a frame, the pointer at {@code mouseX, mouseY}. */
    @FunctionalInterface
    public interface ScreenDraw {
        void draw(GuiGraphicsExtractor g, int mouseX, int mouseY);
    }

    private GuiCompat() {
    }

    // ---- Widgets ----------------------------------------------------------------------------------------------

    /**
     * Draws a widget the overlay places itself, for a pointer at {@code mouseX, mouseY}: not always the real one
     * (-1, -1 behind a dialog, or a dialog on its way up).
     */
    public static void draw(GuiGraphicsExtractor g, AbstractWidget widget, int mouseX, int mouseY, float partialTick) {
        widget.extractRenderState(g, mouseX, mouseY, partialTick);
    }

    /** Whether a widget (the game's, a mod's or the overlay's) shows. */
    public static boolean visible(AbstractWidget widget) {
        return widget.visible;
    }

    public static void setVisible(AbstractWidget widget, boolean visible) {
        widget.visible = visible;
    }

    /** A widget's plain tooltip as one text, to wrap it anew; null for a tooltip that is more than a text. */
    @Nullable
    public static Component tooltipText(Tooltip tooltip) {
        return ((TooltipText) tooltip).projects$message();
    }

    // ---- The HUD and the screens ------------------------------------------------------------------------------

    /** A layer of the HUD under everything the game draws there. */
    public static void hudFirst(Identifier id, HudDraw layer) {
        HudElementRegistry.addFirst(id, (g, delta) -> layer.draw(g));
    }

    /** A layer of the HUD over everything the game draws there. */
    public static void hudLast(Identifier id, HudDraw layer) {
        HudElementRegistry.addLast(id, (g, delta) -> layer.draw(g));
    }

    /** The game's aim mark shows only while {@code shown} says so. */
    public static void crosshairWhile(BooleanSupplier shown) {
        HudElementRegistry.replaceElement(VanillaHudElements.CROSSHAIR, crosshair -> (g, delta) -> {
            if (shown.getAsBoolean()) {
                crosshair.extractRenderState(g, delta);
            }
        });
    }

    /** Runs before {@code screen} draws each frame, until it is initialised again. */
    public static void beforeDraw(Screen screen, ScreenDraw draw) {
        ScreenEvents.beforeExtract(screen).register((s, g, mouseX, mouseY, delta) -> draw.draw(g, mouseX, mouseY));
    }

    /** Runs after {@code screen} drew each frame, until it is initialised again: what it draws lies over the screen. */
    public static void afterDraw(Screen screen, ScreenDraw draw) {
        ScreenEvents.afterExtract(screen).register((s, g, mouseX, mouseY, delta) -> draw.draw(g, mouseX, mouseY));
    }

    // ---- Textures ---------------------------------------------------------------------------------------------

    /** Draws a region of a texture ({@code uw x vh} texels at {@code u, v} of {@code tw x th}) over a box, tinted. */
    public static void blit(GuiGraphicsExtractor g, Identifier texture, int x, int y, float u, float v, int w, int h,
        int uw, int vh, int tw, int th, int color) {
        g.blit(RenderPipelines.GUI_TEXTURED, texture, x, y, u, v, w, h, uw, vh, tw, th, color);
    }

    /**
     * Uploads {@code image} as the texture {@code id}, sampled as the game samples its own pictures, in place of what
     * the id had. The image is the texture's from here on: nobody else closes or reads it. Render thread, as the three
     * below.
     */
    public static void addTexture(Identifier id, Supplier<String> label, NativeImage image) {
        textures().register(id, new DynamicTexture(label, image));
    }

    /** {@link #addTexture}, smoothed: a picture that moves or is drawn at another size than its own. */
    public static void addSmoothTexture(Identifier id, Supplier<String> label, NativeImage image) {
        textures().register(id, Compat.smoothTexture(label, image));
    }

    /** {@link #addTexture}, never smoothed: pixel art at any size. */
    public static void addSharpTexture(Identifier id, Supplier<String> label, NativeImage image) {
        textures().register(id, Compat.sharpTexture(label, image));
    }

    /** Gives back a texture added above, its memory with it. */
    public static void releaseTexture(Identifier id) {
        textures().release(id);
    }

    private static TextureManager textures() {
        return Minecraft.getInstance().getTextureManager();
    }

    // ---- Keys -------------------------------------------------------------------------------------------------

    /**
     * A key pressed once, as the game hands it to a screen ({@code keycode}: the layout's own code, which the versions
     * on SDL read shortcuts from). The mod only receives keys; its test drivers press them.
     */
    public static KeyEvent key(int key, int keycode, int modifiers) {
        return new KeyEvent(key, keycode, modifiers);
    }

    // ---- Styled text ------------------------------------------------------------------------------------------

    /** {@code text}'s words without their styles. */
    public static String plain(FormattedText text) {
        return text.getString();
    }

    /** Hands {@code part} every run of {@code text} with its style, in order. */
    public static void eachPart(FormattedText text, BiConsumer<Style, String> part) {
        text.visit((style, words) -> {
            part.accept(style, words);
            return Optional.empty();
        }, Style.EMPTY);
    }
}
