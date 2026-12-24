package gg.projects.overlay.mods;

import java.io.IOException;
import java.io.InputStream;
import java.util.List;
import java.util.Set;
import org.objectweb.asm.ClassReader;
import org.objectweb.asm.tree.AbstractInsnNode;
import org.objectweb.asm.tree.ClassNode;
import org.objectweb.asm.tree.MethodInsnNode;
import org.objectweb.asm.tree.MethodNode;
import org.spongepowered.asm.mixin.extensibility.IMixinConfigPlugin;
import org.spongepowered.asm.mixin.extensibility.IMixinInfo;

/**
 * Which of the overlay's fixes to other mods apply in this game ({@code projects-overlay.mods.mixins.json}): a fix is
 * named only when the mod is there and has the fault. Otherwise the mixin loader hears of nothing: no change to the mod,
 * no line in the log.
 */
public final class OtherMods implements IMixinConfigPlugin {
    /** ReplayMod's own copy of ViaVersion: what one protocol does when it starts. */
    private static final String REPLAY_PROTOCOL =
            "com/replaymod/replaystudio/lib/viaversion/api/protocol/AbstractProtocol.class";

    @Override
    public List<String> getMixins() {
        return mixins(OtherMods.class.getClassLoader());
    }

    static List<String> mixins(ClassLoader game) {
        return replayRegistersInLoaders(game) ? List.of("ReplayViaManagerMixin") : List.of();
    }

    /**
     * ReplayMod's loader threads register the protocols' packets, not only their mapping data ({@link ReplayTables}): so
     * in 2.6.28 for 26.2 and 26.3. In 2.6.26 for 26.1 the packets are registered before the loaders start, and waiting
     * for those would only make the first join longer.
     */
    private static boolean replayRegistersInLoaders(ClassLoader game) {
        try (InputStream file = game.getResourceAsStream(REPLAY_PROTOCOL)) {
            if (file == null) {
                return false;
            }
            ClassNode protocol = new ClassNode();
            new ClassReader(file).accept(protocol, ClassReader.SKIP_DEBUG | ClassReader.SKIP_FRAMES);
            for (MethodNode method : protocol.methods) {
                if (!method.name.equals("loadMappingData")) {
                    continue;
                }
                for (AbstractInsnNode step : method.instructions) {
                    if (step instanceof MethodInsnNode call && call.name.equals("initialize")) {
                        return true;
                    }
                }
            }
            return false;
        } catch (IOException | RuntimeException unreadable) {
            return false;
        }
    }

    @Override
    public void onLoad(String mixinPackage) {
    }

    @Override
    public String getRefMapperConfig() {
        return null;
    }

    @Override
    public boolean shouldApplyMixin(String targetClassName, String mixinClassName) {
        return true;
    }

    @Override
    public void acceptTargets(Set<String> myTargets, Set<String> otherTargets) {
    }

    @Override
    public void preApply(String targetClassName, ClassNode targetClass, String mixinClassName, IMixinInfo mixinInfo) {
    }

    @Override
    public void postApply(String targetClassName, ClassNode targetClass, String mixinClassName, IMixinInfo mixinInfo) {
    }
}
