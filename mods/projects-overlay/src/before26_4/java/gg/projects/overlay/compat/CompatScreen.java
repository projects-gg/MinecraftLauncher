package gg.projects.overlay.compat;

import net.minecraft.client.gui.GuiGraphicsExtractor;
import net.minecraft.client.gui.screens.Screen;
import net.minecraft.network.chat.Component;

/**
 * A screen of the overlay's own, as Minecraft 26.1 to 26.3 draw one: the pointer and the partial tick come with every
 * draw call. 26.4 has its own copy with the same members (src/mc26_4/java).
 */
public abstract class CompatScreen extends Screen {
    protected CompatScreen(Component title) {
        super(title);
    }

    /** Draws what lies behind the screen, before {@link #drawScreen}: the game's own background unless overridden. */
    protected void drawBackground(GuiGraphicsExtractor g, int mouseX, int mouseY, float partialTick) {
        super.extractBackground(g, mouseX, mouseY, partialTick);
    }

    /** Draws the screen for a pointer at {@code mouseX, mouseY}. */
    protected abstract void drawScreen(GuiGraphicsExtractor g, int mouseX, int mouseY, float partialTick);

    @Override
    public final void extractBackground(GuiGraphicsExtractor g, int mouseX, int mouseY, float partialTick) {
        drawBackground(g, mouseX, mouseY, partialTick);
    }

    @Override
    public final void extractRenderState(GuiGraphicsExtractor g, int mouseX, int mouseY, float partialTick) {
        drawScreen(g, mouseX, mouseY, partialTick);
    }
}
