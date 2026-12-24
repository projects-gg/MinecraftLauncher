package com.replaymod.replaystudio.lib.viaversion.api;

/** Stand-in for the holder of ReplayMod's ViaVersion copy. */
public final class Via {
    private static ViaManager manager;

    private Via() {
    }

    public static void init(ViaManager viaManager) {
        manager = viaManager;
    }

    public static ViaManager getManager() {
        return manager;
    }
}
