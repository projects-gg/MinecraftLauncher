package gg.projects.overlay.host.mixin;

import com.mojang.authlib.GameProfile;
import net.minecraft.server.network.ServerLoginPacketListenerImpl;
import org.spongepowered.asm.mixin.Mixin;
import org.spongepowered.asm.mixin.gen.Invoker;

/** Goes on with a login under a profile nobody has to vouch for, the game's own offline way, as 26.1 to 26.3 do it. */
@Mixin(ServerLoginPacketListenerImpl.class)
public interface LoginVerification {
    @Invoker("startClientVerification")
    void projects$verify(GameProfile profile);
}
