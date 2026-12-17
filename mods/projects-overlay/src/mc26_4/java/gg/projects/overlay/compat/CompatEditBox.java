package gg.projects.overlay.compat;

import net.minecraft.client.gui.Font;
import net.minecraft.client.gui.GuiGraphicsExtractor;
import net.minecraft.client.gui.components.EditBox;
import net.minecraft.network.chat.Component;

/**
 * The game's text box drawn the overlay's way, as Minecraft 26.4 draws one ({@link CompatWidget} says how the versions
 * differ). 26.1 to 26.3 have their own copy with the same members (src/before26_4/java).
 */
public abstract class CompatEditBox extends EditBox {
    protected CompatEditBox(Font font, int x, int y, int width, int height, Component narration) {
        super(font, x, y, width, height, narration);
    }

    /** Draws the box for a pointer at {@code mouseX, mouseY}; the game's own drawing unless a box draws itself. */
    protected void drawWidget(GuiGraphicsExtractor g, int mouseX, int mouseY, float partialTick) {
        super.extractWidgetRenderState(g);
    }

    @Override
    public final void extractWidgetRenderState(GuiGraphicsExtractor g) {
        drawWidget(g, g.mouseX(), g.mouseY(), g.partialTicks());
    }

    /** As {@link CompatWidget#drawFor}. */
    final void drawFor(GuiGraphicsExtractor g, int mouseX, int mouseY, float partialTick) {
        if (!isVisible()) {
            return;
        }
        boolean wasHovered = isHovered;
        isHovered = g.containsPointInScissor(mouseX, mouseY) && areCoordinatesInRectangle(mouseX, mouseY);
        if (wasHovered && !isHovered) {
            onStopHovering();
        }
        drawWidget(g, mouseX, mouseY, partialTick);
        extractTooltipForNextRenderPass(g);
    }
}
