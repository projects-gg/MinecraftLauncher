package gg.projects.overlay.gametest.mixin;

import gg.projects.overlay.gametest.ServerClicks;
import java.util.Optional;
import net.minecraft.nbt.Tag;
import net.minecraft.resources.Identifier;
import net.minecraft.server.MinecraftServer;
import org.spongepowered.asm.mixin.Mixin;
import org.spongepowered.asm.mixin.injection.At;
import org.spongepowered.asm.mixin.injection.Inject;
import org.spongepowered.asm.mixin.injection.callback.CallbackInfo;

/** Test only: the world's server notes every custom click a window sends it (DIALOG-WHEEL's test reads them). */
@Mixin(MinecraftServer.class)
abstract class ServerClicksMixin {
    @Inject(method = "handleCustomClickAction", at = @At("HEAD"))
    private void projectsGametest$noteClick(Identifier id, Optional<Tag> payload, CallbackInfo info) {
        ServerClicks.record(payload);
    }
}
