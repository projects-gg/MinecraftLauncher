package gg.projects.overlay.capes.mixin;

import com.llamalad7.mixinextras.injector.ModifyExpressionValue;
import com.llamalad7.mixinextras.sugar.Local;
import gg.projects.overlay.capes.Capes;
import net.minecraft.client.renderer.entity.player.AvatarRenderer;
import net.minecraft.world.entity.Avatar;
import net.minecraft.world.entity.player.PlayerSkin;
import org.spongepowered.asm.mixin.Mixin;
import org.spongepowered.asm.mixin.injection.At;

/**
 * Crew capes (CREW-CAPE): the skin a player is drawn with, where the renderer has just read it. Whatever another cape mod
 * did inside {@code getSkin} is done by then: a crew cape goes over theirs, and theirs stays on everyone without one.
 * Nothing else that reads a skin (the tab list, the skin settings) is touched. Optional: without it nobody has a crew
 * cape.
 */
@Mixin(AvatarRenderer.class)
abstract class AvatarRendererMixin {
    @ModifyExpressionValue(
        method = "extractRenderState(Lnet/minecraft/world/entity/Avatar;Lnet/minecraft/client/renderer/entity/state/AvatarRenderState;F)V",
        at = @At(value = "INVOKE",
            target = "Lnet/minecraft/client/entity/ClientAvatarEntity;getSkin()Lnet/minecraft/world/entity/player/PlayerSkin;"),
        require = 0
    )
    private PlayerSkin projects$crewCape(PlayerSkin skin, @Local(argsOnly = true) Avatar avatar) {
        return Capes.dress(avatar, skin);
    }
}
