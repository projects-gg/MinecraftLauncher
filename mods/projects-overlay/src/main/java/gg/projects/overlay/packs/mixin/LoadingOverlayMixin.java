package gg.projects.overlay.packs.mixin;

import com.llamalad7.mixinextras.injector.ModifyExpressionValue;
import gg.projects.overlay.packs.SamePack;
import net.minecraft.client.gui.screens.LoadingOverlay;
import org.spongepowered.asm.mixin.Final;
import org.spongepowered.asm.mixin.Mixin;
import org.spongepowered.asm.mixin.Shadow;
import org.spongepowered.asm.mixin.injection.At;

/**
 * "Hızlı Kaynak Paketi Yükleme" (PACK-ALL): once a reload is done the game keeps its loading screen for two more seconds
 * (one in full, one fading), and the player can do nothing until it is gone. Here it goes in half a second. The game's
 * start keeps its own. Optional: with a mod that hides the screen there is nothing to shorten.
 */
@Mixin(LoadingOverlay.class)
abstract class LoadingOverlayMixin {
    /** A reload's screen fades in over what is there; the game's start has nothing to fade in over. */
    @Shadow
    @Final
    private boolean fadeIn;

    // Where the fade is worked out: extractRenderState up to 26.3, a method of its own since 26.4.
    @ModifyExpressionValue(
        method = {"extractRenderState", "fadeOutAnim"},
        at = @At(value = "CONSTANT", args = "floatValue=1000.0"),
        require = 0
    )
    private float projects$sooner(float fadeOut) {
        return fadeIn && SamePack.enabled() ? fadeOut / 4 : fadeOut;
    }
}
