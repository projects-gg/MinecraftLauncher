package gg.projects.overlay.packs.mixin;

import gg.projects.overlay.packs.Preload;
import net.minecraft.client.Minecraft;
import net.minecraft.client.main.GameConfig;
import org.spongepowered.asm.mixin.Mixin;
import org.spongepowered.asm.mixin.injection.At;
import org.spongepowered.asm.mixin.injection.Inject;
import org.spongepowered.asm.mixin.injection.callback.CallbackInfo;

/**
 * "Sunucuların Kaynak Paketleri Hatırlansın" (PACK-MEMORY, {@link Preload}): the remembered packs of the server the
 * game starts into go into the game's pack list before its pack repository first looks for packs, so the game's first
 * load applies them; and should that load fail, the player's own packs come back after the game's recovery. Optional:
 * should a method be gone in a later version, the game starts as without the mod.
 */
@Mixin(Minecraft.class)
abstract class MinecraftPreloadMixin {
    @Inject(
            method = "<init>",
            at = @At(
                    value = "INVOKE",
                    target = "Lnet/minecraft/server/packs/repository/PackRepository;reload()V",
                    ordinal = 0),
            require = 0)
    private void projects$preload(GameConfig config, CallbackInfo info) {
        Preload.atStartup((Minecraft) (Object) this, config);
    }

    @Inject(method = "clearResourcePacksOnError", at = @At("HEAD"), require = 0)
    private void projects$keepSelection(CallbackInfo info) {
        Preload.loadFailed((Minecraft) (Object) this);
    }
}
