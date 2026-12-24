package gg.projects.overlay.packs;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertTrue;

import com.google.gson.JsonElement;
import com.google.gson.JsonObject;
import com.google.gson.JsonParser;
import com.mojang.datafixers.util.Pair;
import com.mojang.serialization.Codec;
import com.mojang.serialization.DataResult;
import com.mojang.serialization.JsonOps;
import com.mojang.serialization.codecs.UnboundedMapCodec;
import java.util.List;
import java.util.Locale;
import java.util.Map;
import net.minecraft.util.ExtraCodecs;
import org.junit.jupiter.api.Test;

/** PACK-2220: a font's spaces read with one look an entry against the game's own codec, whatever the file holds. */
class FontSpacesTest {
    private static final UnboundedMapCodec<Integer, Float> GAME = Codec.unboundedMap(ExtraCodecs.CODEPOINT, Codec.FLOAT);

    private static <K, V> void same(UnboundedMapCodec<K, V> game, JsonElement input) {
        DataResult<Pair<Map<K, V>, JsonElement>> expected = game.decode(JsonOps.INSTANCE, input);
        DataResult<Pair<Map<K, V>, JsonElement>> read = new FontSpaces<>(game).decode(JsonOps.INSTANCE, input);
        assertEquals(expected.result(), read.result());
        assertEquals(expected.resultOrPartial(), read.resultOrPartial());
        assertEquals(expected.error().map(DataResult.Error::message), read.error().map(DataResult.Error::message));
        // The order as well: a later one of two providers' glyphs never depends on it, a dump of the font may.
        expected.result().ifPresent(pair ->
            assertEquals(List.copyOf(pair.getFirst().keySet()), List.copyOf(read.result().orElseThrow().getFirst().keySet())));
    }

    @Test
    void aFontsSpacesAreTheSame() {
        JsonObject spaces = new JsonObject();
        for (int i = 0; i < 3319; i++) {
            spaces.addProperty(Character.toString(0xE000 + i), (i * 7 % 512) - 256);
        }
        same(GAME, spaces);
        assertEquals(3319, new FontSpaces<>(GAME).parse(JsonOps.INSTANCE, spaces).getOrThrow().size());
        same(GAME, new JsonObject());
        same(GAME, JsonParser.parseString("{\" \": 4, \"\\u200c\": 0}"));
    }

    @Test
    void aFileTheGameRefusesIsRefusedAlike() {
        same(GAME, JsonParser.parseString("{\"a\": 1, \"two\": 2, \"b\": 3}"));
        same(GAME, JsonParser.parseString("{\"a\": 1, \"b\": \"wide\"}"));
        same(GAME, JsonParser.parseString("[1, 2]"));
        same(GAME, JsonParser.parseString("7"));
        // Two keys of the file that read as one.
        UnboundedMapCodec<String, Integer> folded =
            Codec.unboundedMap(Codec.STRING.xmap(key -> key.toLowerCase(Locale.ROOT), key -> key), Codec.INT);
        JsonElement twice = JsonParser.parseString("{\"a\": 1, \"A\": 2, \"b\": 3}");
        assertTrue(folded.decode(JsonOps.INSTANCE, twice).error().isPresent());
        same(folded, twice);
    }

    @Test
    void whatIsWrittenIsTheGames() {
        Map<Integer, Float> spaces = Map.of((int) 'a', 4F);
        assertEquals(
            GAME.encodeStart(JsonOps.INSTANCE, spaces).getOrThrow(),
            new FontSpaces<>(GAME).encodeStart(JsonOps.INSTANCE, spaces).getOrThrow());
    }
}
