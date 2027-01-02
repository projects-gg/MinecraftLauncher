package gg.projects.capes;

import java.util.Map;
import java.util.function.Function;

/**
 * What the patched methods hand their answer to ({@link Patch}). They find it by name through the
 * system class loader, since the class loaders of Forge, NeoForge and Fabric do not see this jar, and
 * know it as a {@link Function} for the same reason. Its argument is the method's own answer and then
 * its arguments; what it returns is answered instead.
 */
public final class Hook implements Function<Object, Object> {
    @Override
    public Object apply(Object call) {
        Object[] args = (Object[]) call;
        Object answer = args[0];
        try {
            if (args.length == 3) {
                return Capes.textures((Map<?, ?>) answer, args[1], (Boolean) args[2]);
            }
            if (args[1] == null) {
                return answer;
            }
            return args[1].getClass().getSimpleName().equals("GameProfile")
                    ? Capes.packed(answer, args[1])
                    : Capes.unpacked(answer, args[1]);
        } catch (Throwable ignored) {
            return answer;
        }
    }
}
