package gg.projects.overlay.packs.mixin;

import gg.projects.overlay.packs.Preload;
import net.minecraft.client.resources.server.DownloadedPackSource;
import org.spongepowered.asm.mixin.Mixin;
import org.spongepowered.asm.mixin.injection.At;
import org.spongepowered.asm.mixin.injection.Inject;
import org.spongepowered.asm.mixin.injection.callback.CallbackInfo;

/**
 * "Sunucuların Kaynak Paketleri Hatırlansın" (PACK-MEMORY, {@link Preload}): what a reload applied for the server is
 * remembered, and the player's leaving (the game takes every server pack away) ends the watch on the packs loaded with
 * the game's start. Optional: should a method be gone in a later version, nothing new is remembered.
 */
@Mixin(DownloadedPackSource.class)
abstract class DownloadedPackSourceMixin {
    @Inject(method = "onReloadSuccess", at = @At("TAIL"), require = 0)
    private void projects$remember(CallbackInfo info) {
        Preload.reloaded();
    }

    @Inject(method = "cleanupAfterDisconnect", at = @At("HEAD"), require = 0)
    private void projects$left(CallbackInfo info) {
        Preload.left();
    }
}
