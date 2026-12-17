package gg.projects.overlay.compat;

import net.minecraft.client.gui.GuiGraphicsExtractor;
import net.minecraft.client.gui.screens.Screen;
import net.minecraft.network.chat.Component;

/**
 * A screen of the overlay's own, as Minecraft 26.4 draws one: a draw call brings no pointer any more, the graphics know
 * it. 26.1 to 26.3 have their own copy with the same members (src/before26_4/java).
 */
public abstract class CompatScreen extends Screen {
    protected CompatScreen(Component title) {
        super(title);
    }

    /** Draws what lies behind the screen, before {@link #drawScreen}: the game's own background unless overridden. */
    protected void drawBackground(GuiGraphicsExtractor g, int mouseX, int mouseY, float partialTick) {
        super.extractBackground(g);
    }

    /** Draws the screen for a pointer at {@code mouseX, mouseY}. */
    protected abstract void drawScreen(GuiGraphicsExtractor g, int mouseX, int mouseY, float partialTick);

    @Override
    public final void extractBackground(GuiGraphicsExtractor g) {
        drawBackground(g, g.mouseX(), g.mouseY(), g.partialTicks());
    }

    @Override
    public final void extractRenderState(GuiGraphicsExtractor g) {
        drawScreen(g, g.mouseX(), g.mouseY(), g.partialTicks());
    }
}
