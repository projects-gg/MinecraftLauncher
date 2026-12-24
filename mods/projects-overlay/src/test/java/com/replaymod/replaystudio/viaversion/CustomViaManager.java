package com.replaymod.replaystudio.viaversion;

import com.replaymod.replaystudio.lib.viaversion.api.Via;
import com.replaymod.replaystudio.lib.viaversion.api.ViaManager;
import com.replaymod.replaystudio.lib.viaversion.api.protocol.ProtocolManager;
import gg.projects.overlay.mods.ReplayTablesTest.Loaders;

/** Stand-in: starts the loaders in its static block and does not wait for them, as ReplayMod's does. */
public final class CustomViaManager implements ViaManager {
    private final ProtocolManager protocols = new ProtocolManager.Loading();

    static {
        Via.init(new CustomViaManager());
        Loaders.atEnd.run();
    }

    public static synchronized void initialize() {
    }

    @Override
    public ProtocolManager getProtocolManager() {
        return protocols;
    }
}
