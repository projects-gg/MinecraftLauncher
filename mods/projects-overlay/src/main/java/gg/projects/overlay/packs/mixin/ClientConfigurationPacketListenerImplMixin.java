package gg.projects.overlay.packs.mixin;

import gg.projects.overlay.packs.Preload;
import net.minecraft.client.Minecraft;
import net.minecraft.client.multiplayer.ClientConfigurationPacketListenerImpl;
import net.minecraft.client.multiplayer.CommonListenerCookie;
import net.minecraft.network.Connection;
import org.spongepowered.asm.mixin.Mixin;
import org.spongepowered.asm.mixin.injection.At;
import org.spongepowered.asm.mixin.injection.Inject;
import org.spongepowered.asm.mixin.injection.callback.CallbackInfo;

/**
 * "Sunucuların Kaynak Paketleri Hatırlansın" (PACK-MEMORY, {@link Preload}): a configuration with a server begins (the
 * server it talks to: whether the packs loaded with the game's start are theirs) and ends (the packs that server did
 * not push again go; what it applied is remembered). The end is handled once, on the render thread: the game's handler
 * runs first on the network thread only to hand itself over. Optional: should a method be gone in a later version, the
 * packs from the start go at the first push and nothing new is remembered.
 */
@Mixin(ClientConfigurationPacketListenerImpl.class)
abstract class ClientConfigurationPacketListenerImplMixin {
    @Inject(method = "<init>", at = @At("TAIL"), require = 0)
    private void projects$configuring(
            Minecraft minecraft, Connection connection, CommonListenerCookie cookie, CallbackInfo info) {
        Preload.configuring(connection, cookie);
    }

    @Inject(method = "handleConfigurationFinished", at = @At("HEAD"), require = 0)
    private void projects$configured(CallbackInfo info) {
        if (Minecraft.getInstance().isSameThread()) {
            Preload.configured();
        }
    }
}
