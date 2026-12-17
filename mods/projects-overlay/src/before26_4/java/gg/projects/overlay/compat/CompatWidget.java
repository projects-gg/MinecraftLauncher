package gg.projects.overlay.compat;

import net.minecraft.client.gui.GuiGraphicsExtractor;
import net.minecraft.client.gui.components.AbstractWidget;
import net.minecraft.network.chat.Component;

/**
 * A widget of the overlay's own, as Minecraft 26.1 to 26.3 draw one: the pointer and the partial tick come with every
 * draw call. 26.4 has its own copy with the same members (src/mc26_4/java); both draw in {@link #drawWidget}.
 */
public abstract class CompatWidget extends AbstractWidget {
    protected CompatWidget(int x, int y, int width, int height, Component message) {
        super(x, y, width, height, message);
    }

    /** Draws the widget for a pointer at {@code mouseX, mouseY}; only while it is visible, its hover already known. */
    protected abstract void drawWidget(GuiGraphicsExtractor g, int mouseX, int mouseY, float partialTick);

    @Override
    protected final void extractWidgetRenderState(GuiGraphicsExtractor g, int mouseX, int mouseY, float partialTick) {
        drawWidget(g, mouseX, mouseY, partialTick);
    }

    public final boolean isVisible() {
        return visible;
    }

    public final void setVisible(boolean visible) {
        this.visible = visible;
    }
}
