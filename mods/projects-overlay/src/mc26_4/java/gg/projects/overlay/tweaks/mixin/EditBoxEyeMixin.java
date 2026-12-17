package gg.projects.overlay.tweaks.mixin;

import gg.projects.overlay.tweaks.PasswordEye;
import net.minecraft.client.gui.GuiGraphicsExtractor;
import net.minecraft.client.gui.components.EditBox;
import org.spongepowered.asm.mixin.Mixin;
import org.spongepowered.asm.mixin.injection.At;
import org.spongepowered.asm.mixin.injection.Inject;
import org.spongepowered.asm.mixin.injection.callback.CallbackInfo;

/**
 * PASSWORD-EYE: the eye at the end of a password box, drawn right after the box ({@code EditBoxMixin} has the rest), as
 * 26.4 draws a box: the graphics know the pointer.
 */
@Mixin(EditBox.class)
abstract class EditBoxEyeMixin {
    @Inject(method = "extractWidgetRenderState", at = @At("TAIL"))
    private void projects$eye(GuiGraphicsExtractor graphics, CallbackInfo info) {
        PasswordEye.drawn(graphics, (EditBox) (Object) this, graphics.mouseX(), graphics.mouseY());
    }
}
