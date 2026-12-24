package gg.projects.overlay.mods.mixin;

import gg.projects.overlay.mods.ReplayTables;
import org.spongepowered.asm.mixin.Mixin;
import org.spongepowered.asm.mixin.Pseudo;
import org.spongepowered.asm.mixin.injection.At;
import org.spongepowered.asm.mixin.injection.Inject;
import org.spongepowered.asm.mixin.injection.callback.CallbackInfo;

/** ReplayMod's ViaVersion is ready only once its loader threads are ({@link ReplayTables}). */
@Pseudo
@Mixin(targets = "com.replaymod.replaystudio.viaversion.CustomViaManager", remap = false)
abstract class ReplayViaManagerMixin {
    @Inject(method = "<clinit>", at = @At("RETURN"), remap = false)
    private static void projects$waitForLoaders(CallbackInfo ci) {
        ReplayTables.settle();
    }
}
