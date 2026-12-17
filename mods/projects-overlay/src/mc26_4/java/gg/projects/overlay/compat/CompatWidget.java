package gg.projects.overlay.compat;

import net.minecraft.client.gui.GuiGraphicsExtractor;
import net.minecraft.client.gui.components.AbstractWidget;
import net.minecraft.network.chat.Component;

/**
 * A widget of the overlay's own, as Minecraft 26.4 draws one: a draw call brings no pointer any more, the graphics know
 * it. 26.1 to 26.3 have their own copy with the same members (src/before26_4/java); both draw in {@link #drawWidget}.
 */
public abstract class CompatWidget extends AbstractWidget {
    protected CompatWidget(int x, int y, int width, int height, Component message) {
        super(x, y, width, height, message);
    }

    /** Draws the widget for a pointer at {@code mouseX, mouseY}; only while it is visible, its hover already known. */
    protected abstract void drawWidget(GuiGraphicsExtractor g, int mouseX, int mouseY, float partialTick);

    @Override
    protected final void extractWidgetRenderState(GuiGraphicsExtractor g) {
        drawWidget(g, g.mouseX(), g.mouseY(), g.partialTicks());
    }

    /**
     * {@link GuiCompat#draw}: what the game does around a widget's drawing ({@code extractRenderState}, which is final),
     * for the pointer the overlay gives instead of the real one.
     */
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
