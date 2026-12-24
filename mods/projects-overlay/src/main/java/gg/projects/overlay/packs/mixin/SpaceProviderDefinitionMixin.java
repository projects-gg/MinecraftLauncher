package gg.projects.overlay.packs.mixin;

import com.llamalad7.mixinextras.injector.wrapoperation.Operation;
import com.llamalad7.mixinextras.injector.wrapoperation.WrapOperation;
import com.mojang.blaze3d.font.SpaceProvider;
import com.mojang.serialization.MapCodec;
import com.mojang.serialization.codecs.UnboundedMapCodec;
import gg.projects.overlay.packs.FontSpaces;
import java.util.Map;
import org.spongepowered.asm.mixin.Mixin;
import org.spongepowered.asm.mixin.injection.At;

/** "Hızlı Kaynak Paketi Yükleme" ({@link FontSpaces}): how a font's spaces are read from its file. Optional. */
@Mixin(SpaceProvider.Definition.class)
abstract class SpaceProviderDefinitionMixin {
    @WrapOperation(
        method = "lambda$static$0",
        at = @At(
            value = "INVOKE",
            target = "Lcom/mojang/serialization/codecs/UnboundedMapCodec;fieldOf(Ljava/lang/String;)Lcom/mojang/serialization/MapCodec;"
        ),
        require = 0
    )
    private static MapCodec<Map<Integer, Float>> projects$spaces(
        UnboundedMapCodec<Integer, Float> spaces, String name, Operation<MapCodec<Map<Integer, Float>>> game) {
        return FontSpaces.of(spaces).fieldOf(name);
    }
}
