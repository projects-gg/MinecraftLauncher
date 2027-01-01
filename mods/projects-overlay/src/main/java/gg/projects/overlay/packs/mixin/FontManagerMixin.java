package gg.projects.overlay.packs.mixin;

import com.llamalad7.mixinextras.injector.wrapoperation.Operation;
import com.llamalad7.mixinextras.injector.wrapoperation.WrapOperation;
import com.llamalad7.mixinextras.sugar.Local;
import com.mojang.blaze3d.font.GlyphProvider;
import gg.projects.overlay.packs.FontAhead;
import it.unimi.dsi.fastutil.ints.IntConsumer;
import it.unimi.dsi.fastutil.ints.IntSet;
import it.unimi.dsi.fastutil.ints.IntSets;
import java.util.List;
import net.minecraft.client.gui.font.FontManager;
import org.spongepowered.asm.mixin.Mixin;
import org.spongepowered.asm.mixin.injection.At;
import org.spongepowered.asm.mixin.injection.Inject;
import org.spongepowered.asm.mixin.injection.callback.CallbackInfo;

/**
 * "Hızlı Kaynak Paketi Yükleme" ({@link FontAhead}): a font's providers are all loaded, on the reload's worker threads.
 * The game then asks for every glyph the font shows, so that none is left to load later; sorting them does just that,
 * so the game's pass is left out when it is done. After quick-pack (priority), whose quicker pass is then not needed
 * either; should its hook be the outer one, the font is sorted at the end instead. Optional throughout: without these
 * the game sorts the font's glyphs at the end of the reload, as ever.
 */
@Mixin(value = FontManager.class, priority = 1500)
abstract class FontManagerMixin {
    @WrapOperation(
        method = "finalizeProviderLoading",
        at = @At(value = "INVOKE", target = "Lit/unimi/dsi/fastutil/ints/IntSet;forEach(Lit/unimi/dsi/fastutil/ints/IntConsumer;)V"),
        require = 0
    )
    private void projects$sorted(
        IntSet glyphs, IntConsumer load, Operation<Void> game, @Local(argsOnly = true) List<GlyphProvider.Conditional> providers) {
        if (!FontAhead.loaded(providers)) {
            game.call(glyphs.isEmpty() ? FontAhead.glyphs(providers) : glyphs, load);
        }
    }

    // The glyphs of all the font's providers together, gathered for that pass alone: the whole Unicode font's again for
    // nearly every font.
    @WrapOperation(
        method = "finalizeProviderLoading",
        at = @At(value = "INVOKE", target = "Lcom/mojang/blaze3d/font/GlyphProvider;getSupportedGlyphs()Lit/unimi/dsi/fastutil/ints/IntSet;"),
        require = 0
    )
    private IntSet projects$gathered(GlyphProvider provider, Operation<IntSet> game) {
        return FontAhead.on() ? IntSets.EMPTY_SET : game.call(provider);
    }

    @Inject(method = "finalizeProviderLoading", at = @At("RETURN"), require = 0)
    private void projects$loaded(List<GlyphProvider.Conditional> providers, GlyphProvider.Conditional fallback, CallbackInfo info) {
        if (!FontAhead.ready(providers)) {
            FontAhead.loaded(providers);
        }
    }

    @Inject(method = "apply", at = @At("RETURN"), require = 0)
    private void projects$applied(CallbackInfo info) {
        FontAhead.applied();
    }
}
