package gg.projects.overlay.tweaks.mixin;

import java.util.List;
import net.minecraft.client.gui.components.Tooltip;
import net.minecraft.network.chat.Component;
import org.jetbrains.annotations.Nullable;
import org.spongepowered.asm.mixin.Mixin;
import org.spongepowered.asm.mixin.gen.Accessor;

/**
 * TOOLTIP-FIT reads a widget tooltip's text to wrap it wider ({@link gg.projects.overlay.tweaks.TooltipFit#lines}). A
 * 26.4 tooltip is a title and messages, wrapped or one line each: only one without a title that the game wraps is a
 * plain text.
 */
@Mixin(Tooltip.class)
public interface TooltipText {
    @Nullable
    @Accessor("title")
    Component projects$title();

    @Accessor("messages")
    List<Component> projects$messages();

    @Accessor("splitLines")
    boolean projects$splitLines();
}
