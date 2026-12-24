package gg.projects.overlay.packs;

import com.google.common.collect.ImmutableMap;
import com.mojang.datafixers.util.Pair;
import com.mojang.serialization.Codec;
import com.mojang.serialization.DataResult;
import com.mojang.serialization.DynamicOps;
import com.mojang.serialization.MapLike;
import com.mojang.serialization.codecs.UnboundedMapCodec;
import java.util.LinkedHashMap;
import java.util.Map;

/**
 * Part of "Hızlı Kaynak Paketi Yükleme" (PACK-2220): the game reads a map from a file by looking through all it has read
 * for every entry it adds. A font's spaces are such a map, and a server's pack may give thousands of them in each of
 * several fonts. This reads the same map with one look an entry. Anything out of order (an entry that cannot be read, a
 * key twice, no map at all) is left to the game's own codec from the start, with its own result and message.
 */
public record FontSpaces<K, V>(UnboundedMapCodec<K, V> game) implements Codec<Map<K, V>> {
    /** The codec to read {@code game}'s map with: this one, while the launcher has it on. */
    public static <K, V> Codec<Map<K, V>> of(UnboundedMapCodec<K, V> game) {
        return SamePack.enabled() ? new FontSpaces<>(game) : game;
    }

    @Override
    public <T> DataResult<Pair<Map<K, V>, T>> decode(DynamicOps<T> ops, T input) {
        MapLike<T> entries = ops.getMap(input).result().orElse(null);
        if (entries != null) {
            Map<K, V> read = new LinkedHashMap<>();
            boolean whole = entries.entries().allMatch(entry -> {
                K key = game.keyCodec().parse(ops, entry.getFirst()).result().orElse(null);
                V value = key == null ? null : game.elementCodec().parse(ops, entry.getSecond()).result().orElse(null);
                return value != null && read.putIfAbsent(key, value) == null;
            });
            if (whole) {
                return DataResult.success(Pair.of(ImmutableMap.copyOf(read), input));
            }
        }
        return game.decode(ops, input);
    }

    @Override
    public <T> DataResult<T> encode(Map<K, V> input, DynamicOps<T> ops, T prefix) {
        return game.encode(input, ops, prefix);
    }
}
