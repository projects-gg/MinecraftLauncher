package com.replaymod.replaystudio.lib.viaversion.api.protocol;

import java.util.Collection;
import java.util.List;
import java.util.concurrent.CompletableFuture;

/** Stand-in. */
public interface ProtocolManager {
    Collection<AbstractProtocol> getProtocols();

    CompletableFuture<Void> getMappingLoaderFuture(Class<? extends AbstractProtocol> protocol);

    /** Starts the loader when made. */
    final class Loading implements ProtocolManager {
        private final AbstractProtocol plain = new AbstractProtocol.Plain();
        private final AbstractProtocol mapped = new AbstractProtocol.Mapped();
        private final CompletableFuture<Void> loader;

        public Loading() {
            plain.initialize();
            loader = CompletableFuture.runAsync(mapped::loadMappingData, task -> Thread.ofPlatform().daemon().start(task));
        }

        @Override
        public Collection<AbstractProtocol> getProtocols() {
            return List.of(plain, mapped);
        }

        @Override
        public CompletableFuture<Void> getMappingLoaderFuture(Class<? extends AbstractProtocol> protocol) {
            return protocol == AbstractProtocol.Mapped.class ? loader : null;
        }
    }
}
