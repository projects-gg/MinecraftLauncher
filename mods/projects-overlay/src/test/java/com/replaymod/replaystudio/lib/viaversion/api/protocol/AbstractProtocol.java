package com.replaymod.replaystudio.lib.viaversion.api.protocol;

import gg.projects.overlay.mods.ReplayTablesTest.Loaders;

/** Stand-in for one protocol. Its loader registers the packets as well, as in ReplayMod 2.6.28. */
public abstract class AbstractProtocol {
    public volatile boolean registered;

    public final void initialize() {
        registered = true;
    }

    public final void loadMappingData() {
        Loaders.reading.countDown();
        try {
            Loaders.hold.await();
        } catch (InterruptedException stopped) {
            Thread.currentThread().interrupt();
        }
        initialize();
        if (Loaders.fail) {
            throw new IllegalStateException("after its packets were registered");
        }
    }

    /** Has no mapping data: no loader. */
    public static final class Plain extends AbstractProtocol {
    }

    /** Has mapping data: a loader. */
    public static final class Mapped extends AbstractProtocol {
    }
}
