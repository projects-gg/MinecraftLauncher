package com.replaymod.replaystudio.protocol;

import com.replaymod.replaystudio.lib.viaversion.api.Via;
import com.replaymod.replaystudio.lib.viaversion.api.protocol.AbstractProtocol;
import com.replaymod.replaystudio.viaversion.CustomViaManager;

/** Stand-in: reads every protocol's packets in its static block, and throws on one that has none, as ReplayMod's does. */
public final class PacketTypeRegistry {
    static {
        CustomViaManager.initialize();
        for (AbstractProtocol protocol : Via.getManager().getProtocolManager().getProtocols()) {
            if (!protocol.registered) {
                throw new IllegalStateException("Packet PlayerPositionRotation unexpectedly removed in 1.13");
            }
        }
    }

    private PacketTypeRegistry() {
    }
}
