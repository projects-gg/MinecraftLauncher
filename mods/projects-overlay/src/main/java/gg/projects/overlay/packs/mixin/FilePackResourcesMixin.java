package gg.projects.overlay.packs.mixin;

import com.llamalad7.mixinextras.injector.wrapoperation.Operation;
import com.llamalad7.mixinextras.injector.wrapoperation.WrapOperation;
import com.llamalad7.mixinextras.sugar.Local;
import gg.projects.overlay.packs.SamePack;
import gg.projects.overlay.packs.ZipIndex;
import java.util.Enumeration;
import java.util.zip.ZipEntry;
import java.util.zip.ZipFile;
import net.minecraft.server.packs.FilePackResources;
import net.minecraft.server.packs.PackType;
import org.spongepowered.asm.mixin.Mixin;
import org.spongepowered.asm.mixin.Shadow;
import org.spongepowered.asm.mixin.injection.At;

/**
 * "Hızlı Kaynak Paketi Yükleme" ({@link ZipIndex}): a folder's files in a zipped pack, without going through the whole
 * zip. Optional; where another mod lists them its own way, this is not asked.
 */
@Mixin(FilePackResources.class)
abstract class FilePackResourcesMixin {
    @Shadow
    private String addPrefix(String path) {
        throw new AssertionError();
    }

    @WrapOperation(
        method = "listResources",
        at = @At(value = "INVOKE", target = "Ljava/util/zip/ZipFile;entries()Ljava/util/Enumeration;"),
        require = 0
    )
    private Enumeration<? extends ZipEntry> projects$folder(
        ZipFile zip,
        Operation<Enumeration<? extends ZipEntry>> game,
        @Local(argsOnly = true) PackType type,
        @Local(argsOnly = true, ordinal = 0) String namespace,
        @Local(argsOnly = true, ordinal = 1) String path) {
        if (!SamePack.enabled()) {
            return game.call(zip);
        }
        return ZipIndex.under(zip, addPrefix(type.getDirectory() + "/" + namespace + "/") + path + "/");
    }
}
