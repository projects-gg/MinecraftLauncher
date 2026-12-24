package gg.projects.overlay.packs.mixin;

import com.mojang.blaze3d.font.GlyphProvider;
import gg.projects.overlay.packs.FontAhead;
import it.unimi.dsi.fastutil.ints.Int2ObjectMap;
import it.unimi.dsi.fastutil.ints.IntList;
import java.util.List;
import java.util.Set;
import net.minecraft.client.gui.font.FontOption;
import net.minecraft.client.gui.font.FontSet;
import org.spongepowered.asm.mixin.Final;
import org.spongepowered.asm.mixin.Mixin;
import org.spongepowered.asm.mixin.Shadow;
import org.spongepowered.asm.mixin.injection.At;
import org.spongepowered.asm.mixin.injection.Inject;
import org.spongepowered.asm.mixin.injection.callback.CallbackInfoReturnable;

/** "Hızlı Kaynak Paketi Yükleme" ({@link FontAhead}): a font takes the answer worked out ahead, when there is one. */
@Mixin(FontSet.class)
abstract class FontSetMixin {
    @Shadow
    @Final
    private Int2ObjectMap<IntList> glyphsByWidth;

    @Inject(method = "selectProviders", at = @At("HEAD"), cancellable = true, require = 0)
    private void projects$selected(
        List<GlyphProvider.Conditional> providers, Set<FontOption> options, CallbackInfoReturnable<List<GlyphProvider>> info) {
        FontAhead.Selection ready = FontAhead.take(providers, options);
        if (ready != null) {
            glyphsByWidth.putAll(ready.glyphsByWidth());
            info.setReturnValue(ready.providers());
        }
    }
}
