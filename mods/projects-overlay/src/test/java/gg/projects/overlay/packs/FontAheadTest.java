package gg.projects.overlay.packs;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertNotNull;
import static org.junit.jupiter.api.Assertions.assertNull;
import static org.junit.jupiter.api.Assertions.assertSame;
import static org.junit.jupiter.api.Assertions.assertTrue;

import com.google.common.collect.Lists;
import com.mojang.blaze3d.font.GlyphInfo;
import com.mojang.blaze3d.font.GlyphProvider;
import com.mojang.blaze3d.font.UnbakedGlyph;
import it.unimi.dsi.fastutil.ints.IntList;
import it.unimi.dsi.fastutil.ints.IntOpenHashSet;
import it.unimi.dsi.fastutil.ints.IntSet;
import java.lang.ref.WeakReference;
import java.util.ArrayList;
import java.util.EnumSet;
import java.util.HashSet;
import java.util.IdentityHashMap;
import java.util.List;
import java.util.Map;
import java.util.Random;
import java.util.Set;
import java.util.TreeMap;
import java.util.TreeSet;
import net.minecraft.client.gui.font.AllMissingGlyphProvider;
import net.minecraft.client.gui.font.FontOption;
import net.minecraft.client.gui.font.glyphs.BakedGlyph;
import net.minecraft.client.gui.font.glyphs.SpecialGlyphs;
import net.minecraft.util.Mth;
import org.junit.jupiter.api.Test;

/** PACK-2220: the fonts' glyphs sorted ahead against the game's own rule, asked glyph by glyph of every provider. */
class FontAheadTest {
    private record Glyph(GlyphInfo info) implements UnbakedGlyph {
        @Override
        public BakedGlyph bake(UnbakedGlyph.Stitcher stitcher) {
            throw new UnsupportedOperationException();
        }
    }

    /** Glyphs by codepoint; one named with no glyph for it (null) as well. */
    private static final class Provider implements GlyphProvider {
        private final Map<Integer, UnbakedGlyph> glyphs = new TreeMap<>();
        private final IntSet named = new IntOpenHashSet();

        Provider with(int codepoint, float advance) {
            named.add(codepoint);
            glyphs.put(codepoint, new Glyph(GlyphInfo.simple(advance)));
            return this;
        }

        Provider without(int codepoint) {
            named.add(codepoint);
            return this;
        }

        @Override
        public UnbakedGlyph getGlyph(int codepoint) {
            return glyphs.get(codepoint);
        }

        @Override
        public IntSet getSupportedGlyphs() {
            return named;
        }
    }

    /** {@code FontSet.selectProviders} as the game has it. */
    private static FontAhead.Selection theGames(List<GlyphProvider.Conditional> providers, Set<FontOption> options) {
        IntSet supported = new IntOpenHashSet();
        List<GlyphProvider> selected = new ArrayList<>();
        for (GlyphProvider.Conditional conditional : providers) {
            if (conditional.filter().apply(options)) {
                selected.add(conditional.provider());
                supported.addAll(conditional.provider().getSupportedGlyphs());
            }
        }
        Set<GlyphProvider> used = new HashSet<>();
        it.unimi.dsi.fastutil.ints.Int2ObjectMap<IntList> byWidth = new it.unimi.dsi.fastutil.ints.Int2ObjectOpenHashMap<>();
        supported.forEach((int codepoint) -> {
            for (GlyphProvider provider : selected) {
                UnbakedGlyph glyph = provider.getGlyph(codepoint);
                if (glyph != null) {
                    used.add(provider);
                    if (glyph.info() != SpecialGlyphs.MISSING) {
                        byWidth.computeIfAbsent(
                            Mth.ceil(glyph.info().getAdvance(false)), w -> new it.unimi.dsi.fastutil.ints.IntArrayList()).add(codepoint);
                    }
                    break;
                }
            }
        });
        return new FontAhead.Selection(options, selected.stream().filter(used::contains).toList(), byWidth);
    }

    private static Map<Integer, Set<Integer>> widths(FontAhead.Selection selection) {
        Map<Integer, Set<Integer>> widths = new TreeMap<>();
        selection.glyphsByWidth().forEach((width, glyphs) -> widths.put(width, new TreeSet<>(glyphs)));
        return widths;
    }

    private static void same(List<GlyphProvider.Conditional> providers, Set<FontOption> options) {
        same(providers, options, new IdentityHashMap<>());
    }

    /** With what other fonts already asked of these providers in {@code asked}. */
    private static void same(
        List<GlyphProvider.Conditional> providers, Set<FontOption> options, Map<GlyphProvider, FontAhead.Glyphs> asked) {
        FontAhead.Selection game = theGames(providers, options);
        FontAhead.Selection ahead =
            FontAhead.select(providers, options, provider -> asked.computeIfAbsent(provider, FontAhead.Glyphs::new));
        assertEquals(game.providers().size(), ahead.providers().size());
        for (int i = 0; i < game.providers().size(); i++) {
            assertSame(game.providers().get(i), ahead.providers().get(i));
        }
        assertEquals(widths(game), widths(ahead));
        // Each glyph once: a width's glyphs are drawn from at random.
        ahead.glyphsByWidth().values().forEach(glyphs -> assertEquals(new HashSet<>(glyphs).size(), glyphs.size()));
    }

    private static GlyphProvider.Conditional always(GlyphProvider provider) {
        return new GlyphProvider.Conditional(provider, FontOption.Filter.ALWAYS_PASS);
    }

    private static GlyphProvider.Conditional when(GlyphProvider provider, FontOption option, boolean value) {
        return new GlyphProvider.Conditional(provider, new FontOption.Filter(Map.of(option, value)));
    }

    @Test
    void aGlyphIsTheFirstProvidersThatHasIt() {
        Provider first = new Provider().with('a', 5).with('b', 6.2F).without('c');
        Provider second = new Provider().with('a', 9).with('c', 7);
        Provider hidden = new Provider().with('b', 3);
        List<GlyphProvider.Conditional> providers = List.of(always(first), always(second), always(hidden), always(new AllMissingGlyphProvider()));
        same(providers, EnumSet.noneOf(FontOption.class));
        FontAhead.Selection ahead = FontAhead.select(providers, EnumSet.noneOf(FontOption.class), FontAhead.Glyphs::new);
        assertEquals(List.of(first, second), ahead.providers());
        assertEquals(Map.of(5, Set.of((int) 'a'), 7, Set.of((int) 'b', (int) 'c')), widths(ahead));
    }

    @Test
    void aGlyphNoProviderHasFallsToTheMissingOne() {
        Provider only = new Provider().with('a', 5).without('z');
        AllMissingGlyphProvider missing = new AllMissingGlyphProvider();
        List<GlyphProvider.Conditional> providers = List.of(always(only), always(missing));
        same(providers, EnumSet.noneOf(FontOption.class));
        assertEquals(
            List.of(only, missing),
            FontAhead.select(providers, EnumSet.noneOf(FontOption.class), FontAhead.Glyphs::new).providers());
    }

    @Test
    void anyFontGivesTheGamesAnswer() {
        Random random = new Random(2220);
        for (int round = 0; round < 300; round++) {
            List<GlyphProvider.Conditional> providers = new ArrayList<>();
            int count = 1 + random.nextInt(12);
            for (int i = 0; i < count; i++) {
                Provider provider = new Provider();
                for (int glyph = random.nextInt(40); glyph > 0; glyph--) {
                    int codepoint = 32 + random.nextInt(80);
                    if (random.nextInt(8) == 0) {
                        provider.without(codepoint);
                    } else {
                        provider.with(codepoint, random.nextInt(12) + random.nextFloat());
                    }
                }
                providers.add(switch (random.nextInt(4)) {
                    case 0 -> when(provider, FontOption.UNIFORM, random.nextBoolean());
                    case 1 -> when(provider, FontOption.JAPANESE_VARIANTS, random.nextBoolean());
                    default -> always(provider);
                });
            }
            // Loaded lowest first with the missing one at the bottom, asked highest first.
            providers.add(0, always(new AllMissingGlyphProvider()));
            for (Set<FontOption> options : List.of(EnumSet.noneOf(FontOption.class), EnumSet.of(FontOption.UNIFORM),
                EnumSet.of(FontOption.JAPANESE_VARIANTS), EnumSet.allOf(FontOption.class))) {
                same(Lists.reverse(providers), options);
            }
        }
    }

    @Test
    void aReloadLeavesWhatTheNextOneHasReady() {
        Set<FontOption> options = EnumSet.noneOf(FontOption.class);
        Provider shared = new Provider().with('a', 5);
        List<GlyphProvider.Conditional> first = new ArrayList<>(List.of(always(new AllMissingGlyphProvider()), always(shared)));
        List<GlyphProvider.Conditional> second = new ArrayList<>(List.of(always(new Provider().with('b', 6)), always(shared)));
        List<GlyphProvider.Conditional> next = new ArrayList<>(List.of(always(new Provider().with('c', 7))));
        int before = FontAhead.kept();
        FontAhead.keep(first, options);
        FontAhead.keep(second, options);
        // The next reload's fonts are being sorted while this one's go in place.
        FontAhead.keep(next, options);
        assertEquals(before + 4, FontAhead.kept());
        assertNotNull(FontAhead.take(Lists.reverse(first), options));
        assertNull(FontAhead.take(Lists.reverse(second), EnumSet.of(FontOption.UNIFORM)), "sorted for other options");
        FontAhead.applied();
        assertEquals(before + 1, FontAhead.kept());
        assertTrue(FontAhead.ready(next));
        assertNotNull(FontAhead.take(Lists.reverse(next), options));
        FontAhead.applied();
        assertEquals(before, FontAhead.kept());
    }

    @Test
    void aFailedReloadsFontsGoWithTheNextReload() throws InterruptedException {
        WeakReference<Provider> font = failed();
        for (int i = 0; i < 100 && font.get() != null; i++) {
            System.gc();
            Thread.sleep(20);
            // The next one (the game's recovery) has fonts to sort; it need not end well either.
            for (int j = 0; j < 20; j++) {
                FontAhead.keep(new ArrayList<>(List.of(always(new Provider().with('b', 6)))), EnumSet.noneOf(FontOption.class));
            }
        }
        assertNull(font.get());
    }

    /** A font sorted for a reload that never put it in place. */
    private static WeakReference<Provider> failed() {
        Provider provider = new Provider().with('a', 5);
        List<GlyphProvider.Conditional> providers = new ArrayList<>(List.of(always(provider)));
        FontAhead.keep(providers, EnumSet.noneOf(FontOption.class));
        assertTrue(FontAhead.ready(providers));
        return new WeakReference<>(provider);
    }

    @Test
    void fontsShareWhatAProviderSaid() {
        Provider everyFonts = new Provider().without('q');
        for (int codepoint = 32; codepoint < 400; codepoint++) {
            if (codepoint != 'q') {
                everyFonts.with(codepoint, codepoint % 9);
            }
        }
        Provider icons = new Provider().with('a', 11).with('q', 3);
        Provider others = new Provider().with('b', 12);
        GlyphProvider.Conditional missing = always(new AllMissingGlyphProvider());
        Map<GlyphProvider, FontAhead.Glyphs> asked = new IdentityHashMap<>();
        Set<FontOption> options = EnumSet.noneOf(FontOption.class);
        // One hides glyphs the next one shows, and the other way round.
        same(List.of(always(icons), always(everyFonts), missing), options, asked);
        same(List.of(always(others), always(everyFonts), missing), options, asked);
        same(List.of(always(everyFonts), always(icons), missing), options, asked);
        same(List.of(always(icons), always(everyFonts), missing), options, asked);
        assertEquals(4, asked.size());
    }
}
