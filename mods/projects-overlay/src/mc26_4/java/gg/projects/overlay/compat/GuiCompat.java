package gg.projects.overlay.compat;

import com.mojang.blaze3d.platform.NativeImage;
import com.mojang.blaze3d.systems.RenderSystem;
import com.mojang.renderpearl.api.textures.FilterMode;
import com.mojang.renderpearl.api.textures.GpuSampler;
import gg.projects.overlay.tweaks.mixin.TooltipText;
import java.util.HashMap;
import java.util.List;
import java.util.Map;
import java.util.Optional;
import java.util.function.BiConsumer;
import java.util.function.BooleanSupplier;
import java.util.function.Supplier;
import net.fabricmc.fabric.api.client.rendering.v1.hud.HudElementRegistry;
import net.fabricmc.fabric.api.client.rendering.v1.hud.VanillaHudElements;
import net.fabricmc.fabric.api.client.screen.v1.ScreenEvents;
import net.minecraft.client.Minecraft;
import net.minecraft.client.gui.GuiGraphicsExtractor;
import net.minecraft.client.gui.GuiPipeline;
import net.minecraft.client.gui.components.AbstractWidget;
import net.minecraft.client.gui.components.Tooltip;
import net.minecraft.client.gui.screens.Screen;
import net.minecraft.client.input.KeyEvent;
import net.minecraft.client.renderer.texture.ExternalTextureProvider;
import net.minecraft.client.renderer.texture.TextureManager;
import net.minecraft.client.renderer.texture.TextureResources;
import net.minecraft.network.chat.CommonComponents;
import net.minecraft.network.chat.Component;
import net.minecraft.network.chat.FormattedText;
import net.minecraft.network.chat.Style;
import net.minecraft.resources.Identifier;
import org.jetbrains.annotations.Nullable;

/**
 * Drawing, textures and styled text as Minecraft 26.4 has them. 26.1 to 26.3 share their own copy with the same members
 * (src/before26_4/java).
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

    /** The overlay's own textures: the game's texture manager only borrows them, so they are closed here. */
    private static final Map<Identifier, TextureResources> OWN = new HashMap<>();

    private GuiCompat() {
    }

    // ---- Widgets ----------------------------------------------------------------------------------------------

    /**
     * Draws a widget the overlay places itself, for a pointer at {@code mouseX, mouseY}: not always the real one
     * (-1, -1 behind a dialog, or a dialog on its way up).
     */
    public static void draw(GuiGraphicsExtractor g, AbstractWidget widget, int mouseX, int mouseY, float partialTick) {
        if (mouseX < 0 || mouseY < 0) {
            // What reads the pointer from the graphics (a tooltip, the game's own widgets) finds none either.
            g.extractWithoutMouse(() -> drawFor(g, widget, mouseX, mouseY, partialTick));
        } else {
            drawFor(g, widget, mouseX, mouseY, partialTick);
        }
    }

    private static void drawFor(GuiGraphicsExtractor g, AbstractWidget widget, int mouseX, int mouseY,
        float partialTick) {
        if (widget instanceof CompatWidget own) {
            own.drawFor(g, mouseX, mouseY, partialTick);
        } else if (widget instanceof CompatEditBox box) {
            box.drawFor(g, mouseX, mouseY, partialTick);
        } else {
            widget.extractRenderState(g);
        }
    }

    /** Whether a widget (the game's, a mod's or the overlay's) shows. */
    public static boolean visible(AbstractWidget widget) {
        return widget.isVisible();
    }

    public static void setVisible(AbstractWidget widget, boolean visible) {
        widget.setVisible(visible);
    }

    /** A widget's plain tooltip as one text, to wrap it anew; null for a tooltip that is more than a text. */
    @Nullable
    public static Component tooltipText(Tooltip tooltip) {
        TooltipText parts = (TooltipText) tooltip;
        List<Component> messages = parts.projects$messages();
        if (parts.projects$title() != null || !parts.projects$splitLines() || tooltip.besideCursor()
            || messages.isEmpty()) {
            return null;
        }
        return messages.size() == 1 ? messages.getFirst() : CommonComponents.joinLines(messages);
    }

    // ---- The HUD and the screens ------------------------------------------------------------------------------

    /** A layer of the HUD under everything the game draws there. */
    public static void hudFirst(Identifier id, HudDraw layer) {
        HudElementRegistry.addFirst(id, layer::draw);
    }

    /** A layer of the HUD over everything the game draws there. */
    public static void hudLast(Identifier id, HudDraw layer) {
        HudElementRegistry.addLast(id, layer::draw);
    }

    /** The game's aim mark shows only while {@code shown} says so. */
    public static void crosshairWhile(BooleanSupplier shown) {
        HudElementRegistry.replaceElement(VanillaHudElements.CROSSHAIR, crosshair -> g -> {
            if (shown.getAsBoolean()) {
                crosshair.extractRenderState(g);
            }
        });
    }

    /** Runs before {@code screen} draws each frame, until it is initialised again. */
    public static void beforeDraw(Screen screen, ScreenDraw draw) {
        ScreenEvents.beforeExtract(screen).register((s, g) -> draw.draw(g, g.mouseX(), g.mouseY()));
    }

    /** Runs after {@code screen} drew each frame, until it is initialised again: what it draws lies over the screen. */
    public static void afterDraw(Screen screen, ScreenDraw draw) {
        ScreenEvents.afterExtract(screen).register((s, g) -> draw.draw(g, g.mouseX(), g.mouseY()));
    }

    // ---- Textures ---------------------------------------------------------------------------------------------

    /** Draws a region of a texture ({@code uw x vh} texels at {@code u, v} of {@code tw x th}) over a box, tinted. */
    public static void blit(GuiGraphicsExtractor g, Identifier texture, int x, int y, float u, float v, int w, int h,
        int uw, int vh, int tw, int th, int color) {
        g.blit(GuiPipeline.TEXTURED, texture, x, y, u, v, w, h, uw, vh, tw, th, color);
    }

    /**
     * Uploads {@code image} as the texture {@code id}, sampled as the game samples its own pictures, in place of what
     * the id had. The image is the texture's from here on: nobody else closes or reads it. Render thread, as the three
     * below.
     */
    public static void addTexture(Identifier id, Supplier<String> label, NativeImage image) {
        add(id, label, image, RenderSystem.getSamplerCache().getRepeat(FilterMode.NEAREST));
    }

    /** {@link #addTexture}, smoothed: a picture that moves or is drawn at another size than its own. */
    public static void addSmoothTexture(Identifier id, Supplier<String> label, NativeImage image) {
        add(id, label, image, RenderSystem.getSamplerCache().getClampToEdge(FilterMode.LINEAR));
    }

    /** {@link #addTexture}, never smoothed: pixel art at any size. */
    public static void addSharpTexture(Identifier id, Supplier<String> label, NativeImage image) {
        add(id, label, image, RenderSystem.getSamplerCache().getClampToEdge(FilterMode.NEAREST));
    }

    /** Gives back a texture added above, its memory with it. */
    public static void releaseTexture(Identifier id) {
        textures().release(id);
        TextureResources own = OWN.remove(id);
        if (own != null) {
            own.close();
        }
    }

    private static void add(Identifier id, Supplier<String> label, NativeImage image, GpuSampler sampler) {
        TextureResources made;
        try (image) {
            made = TextureResources.from2dImage(label, image, sampler);
        }
        textures().registerProvider(id, new ExternalTextureProvider(made));
        TextureResources before = OWN.put(id, made);
        if (before != null) {
            before.close();
        }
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
        return new KeyEvent(key, keycode, modifiers, false);
    }

    // ---- Styled text ------------------------------------------------------------------------------------------

    /** {@code text}'s words without their styles. */
    public static String plain(FormattedText text) {
        return text.getString(Integer.MAX_VALUE);
    }

    /** Hands {@code part} every run of {@code text} with its style, in order. */
    public static void eachPart(FormattedText text, BiConsumer<Style, String> part) {
        text.visitWithoutResult((style, words) -> {
            part.accept(style, words);
            return Optional.empty();
        }, Style.EMPTY);
    }
}
