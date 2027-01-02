package gg.projects.capes;

import java.io.File;
import java.lang.instrument.Instrumentation;

/**
 * Crew capes in the games our overlay mod is not in (README.md): the launcher starts them with
 * {@code -javaagent:<folder>/agent-<id>.jar} and keeps the capes in the same folder.
 */
public final class Agent {
    private Agent() {}

    public static void premain(String args, Instrumentation instrumentation) {
        try {
            File jar = new File(Agent.class.getProtectionDomain().getCodeSource().getLocation().toURI());
            Capes.start(jar.getParentFile());
            // Everything the patched methods use is loaded and works before anything is patched.
            new Hook().apply(new Object[] {null, null});
            instrumentation.addTransformer(new Patch());
        } catch (Throwable ignored) {
            // A game without crew capes, and nothing else.
        }
    }
}
