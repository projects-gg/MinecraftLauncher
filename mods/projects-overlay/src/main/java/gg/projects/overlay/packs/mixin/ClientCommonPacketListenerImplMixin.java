package gg.projects.overlay.packs.mixin;

import gg.projects.overlay.packs.SamePack;
import java.util.List;
import net.minecraft.client.Minecraft;
import net.minecraft.client.multiplayer.ClientCommonPacketListenerImpl;
import net.minecraft.network.protocol.common.ClientboundResourcePackPopPacket;
import org.spongepowered.asm.mixin.Mixin;
import org.spongepowered.asm.mixin.Unique;
import org.spongepowered.asm.mixin.injection.At;
import org.spongepowered.asm.mixin.injection.Inject;
import org.spongepowered.asm.mixin.injection.callback.CallbackInfo;

/**
 * "Hızlı Kaynak Paketi Yükleme" ({@link SamePack}): a pack a server's pop takes while applied waits a moment, in case
 * the server pushes it again at once (a server that replaces its packs). Only the server's pop: the game's own, when
 * the player leaves, takes every pack at once as before. The game handles the packet on the render thread, after a
 * first pass on the network thread that only hands it over. Optional: should the method be gone in a later version, a
 * pop takes the packs as without the mod.
 */
@Mixin(ClientCommonPacketListenerImpl.class)
abstract class ClientCommonPacketListenerImplMixin {
    @Unique
    private List<Object> projects$applied;

    @Inject(method = "handleResourcePackPop", at = @At("HEAD"), require = 0)
    private void projects$beforePop(ClientboundResourcePackPopPacket packet, CallbackInfo info) {
        Minecraft minecraft = Minecraft.getInstance();
        if (minecraft.isSameThread()) {
            projects$applied = SamePack.enabled() ? SamePack.beforePop(minecraft.getDownloadedPackSource()) : null;
        }
    }

    @Inject(method = "handleResourcePackPop", at = @At("TAIL"), require = 0)
    private void projects$popped(ClientboundResourcePackPopPacket packet, CallbackInfo info) {
        Minecraft minecraft = Minecraft.getInstance();
        List<Object> applied = projects$applied;
        if (applied == null || !minecraft.isSameThread()) {
            return;
        }
        projects$applied = null;
        SamePack.popped(minecraft.getDownloadedPackSource(), applied);
    }
}
