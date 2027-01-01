package gg.projects.overlay.packs;

import com.google.common.collect.Lists;
import com.google.common.collect.MapMaker;
import com.mojang.blaze3d.font.GlyphProvider;
import com.mojang.blaze3d.font.UnbakedGlyph;
import it.unimi.dsi.fastutil.ints.Int2ObjectMap;
import it.unimi.dsi.fastutil.ints.Int2ObjectOpenHashMap;
import it.unimi.dsi.fastutil.ints.IntArrayList;
import it.unimi.dsi.fastutil.ints.IntList;
import it.unimi.dsi.fastutil.ints.IntOpenHashSet;
import it.unimi.dsi.fastutil.ints.IntSet;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.BitSet;
import java.util.EnumSet;
import java.util.HashSet;
import java.util.List;
import java.util.Map;
import java.util.Set;
import java.util.function.Function;
import net.minecraft.client.Minecraft;
import net.minecraft.client.Options;
import net.minecraft.client.gui.font.FontOption;
import net.minecraft.client.gui.font.glyphs.SpecialGlyphs;
import net.minecraft.util.Mth;
import org.slf4j.Logger;
import org.slf4j.LoggerFactory;

/**
 * Part of "Hızlı Kaynak Paketi Yükleme" (PACK-2220): at the end of a resource reload the game goes through every glyph
 * of every font, one font after the other on the render thread, to learn which providers a font uses and which glyphs
 * share a width. With a server's pack (dozens of fonts, nearly each with the whole Unicode one in it) that was half of
 * the wait. The answer depends on nothing but the font's providers, so it is worked out in the reload's parallel part,
 * right after the game loaded them, each provider asked for its glyphs once for all fonts, and the game takes it at the
 * end. A font with no answer ready (its options changed meanwhile) goes the game's own way.
 */
public final class FontAhead {
    private static final Logger LOG = LoggerFactory.getLogger("projects-overlay");
    /**
     * The answers not taken yet, by the font's own list of providers (that very list). No value here holds its
     * key, so what a reload that failed left goes when the next one sorts its fonts.
     */
    private static final Map<List<GlyphProvider.Conditional>, Ahead> READY = new MapMaker().weakKeys().makeMap();
    /** The glyphs of the providers of the reloads under way, by the provider itself. */
    private static final Map<GlyphProvider, Glyphs> GLYPHS = new MapMaker().weakKeys().makeMap();
    /** The providers of the answers taken since a reload's fonts were last in place (render thread). */
    private static final List<GlyphProvider> TAKEN = new ArrayList<>();
    private static volatile boolean broken;

    private FontAhead() {
    }

    /** What the game works out for one font under {@code options}: the providers it uses, and its glyphs by width. */
    public record Selection(Set<FontOption> options, List<GlyphProvider> providers, Int2ObjectMap<IntList> glyphsByWidth) {
    }

    /** An answer and the providers it asked. */
    private record Ahead(Selection selection, List<GlyphProvider> asked) {
    }

    /**
     * One provider's codepoints and, once a font asked for it, what the provider has for each: a width, or one of the
     * marks below. Fonts on several threads may ask for the same one: each finds the same.
     */
    static final class Glyphs {
        private static final int UNASKED = Integer.MIN_VALUE;
        private static final int NONE = Integer.MIN_VALUE + 1;
        private static final int WITHOUT_WIDTH = Integer.MIN_VALUE + 2;

        private final int[] codepoints;
        private final int[] widths;

        Glyphs(GlyphProvider provider) {
            codepoints = provider.getSupportedGlyphs().toIntArray();
            widths = new int[codepoints.length];
            Arrays.fill(widths, UNASKED);
        }

        private int width(GlyphProvider provider, int index) {
            int width = widths[index];
            if (width == UNASKED) {
                width = widthOf(provider.getGlyph(codepoints[index]));
                widths[index] = width;
            }
            return width;
        }

        private static int widthOf(UnbakedGlyph glyph) {
            if (glyph == null) {
                return NONE;
            }
            return glyph.info() == SpecialGlyphs.MISSING ? WITHOUT_WIDTH : Mth.ceil(glyph.info().getAdvance(false));
        }
    }

    /**
     * A font's providers are loaded (the game's worker threads), lowest first: its answer is worked out. True when it
     * is ready: every glyph the font shows was asked for then, as the game does next to have them loaded.
     */
    public static boolean loaded(List<GlyphProvider.Conditional> providers) {
        if (!on()) {
            return false;
        }
        try {
            keep(providers, options(Minecraft.getInstance().options));
            return true;
        } catch (RuntimeException e) {
            broken = true;
            LOG.warn("A font's glyphs could not be sorted ahead; the game does it.", e);
            return false;
        }
    }

    /** Whether fonts are sorted ahead: the game need not gather a font's glyphs first ({@link #glyphs}). */
    public static boolean on() {
        Minecraft minecraft = Minecraft.getInstance();
        return !broken && minecraft != null && minecraft.options != null && SamePack.enabled();
    }

    /** Every glyph of {@code providers}, as the game gathers them for its own pass. */
    public static IntSet glyphs(List<GlyphProvider.Conditional> providers) {
        IntSet glyphs = new IntOpenHashSet();
        for (GlyphProvider.Conditional provider : providers) {
            glyphs.addAll(provider.provider().getSupportedGlyphs());
        }
        return glyphs;
    }

    /** Works out the answer for {@code providers} (lowest first) and keeps it until the game takes it. */
    static void keep(List<GlyphProvider.Conditional> providers, Set<FontOption> options) {
        List<GlyphProvider> asked = new ArrayList<>();
        Selection selection = select(Lists.reverse(providers), options, provider -> {
            asked.add(provider);
            return GLYPHS.computeIfAbsent(provider, Glyphs::new);
        });
        READY.put(providers, new Ahead(selection, asked));
    }

    /** Whether the answer for {@code providers} (lowest first) waits. */
    public static boolean ready(List<GlyphProvider.Conditional> providers) {
        return READY.containsKey(providers);
    }

    /** The answer for {@code providers} (highest first, as the game asks), once; null: the game works it out. */
    public static Selection take(List<GlyphProvider.Conditional> providers, Set<FontOption> options) {
        // The game reverses the font's list for this, and reversing that view gives the list itself again.
        Ahead ready = READY.isEmpty() ? null : READY.remove(Lists.reverse(providers));
        if (ready == null) {
            return null;
        }
        TAKEN.addAll(ready.asked());
        return ready.selection().options().equals(options) ? ready.selection() : null;
    }

    /** A reload's fonts are in place: nothing of it is kept. Another one's, still loading, stay. */
    public static void applied() {
        TAKEN.forEach(GLYPHS::remove);
        TAKEN.clear();
    }

    /** Tests: how many providers' glyphs are kept. */
    static int kept() {
        return GLYPHS.size();
    }

    /** The options fonts depend on, as the game reads them ({@code FontManager.getFontOptions}). */
    private static Set<FontOption> options(Options options) {
        Set<FontOption> set = EnumSet.noneOf(FontOption.class);
        if (options.forceUnicodeFont().get()) {
            set.add(FontOption.UNIFORM);
        }
        if (options.japaneseGlyphVariants().get()) {
            set.add(FontOption.JAPANESE_VARIANTS);
        }
        return set;
    }

    /**
     * {@code FontSet.selectProviders} on {@code providers} (highest first): a glyph is the first provider's that has it,
     * a provider is used when a glyph is its. The game asks every provider for every glyph of the font; here each is
     * asked for the ones it names, and only a glyph none of those had is asked of all.
     */
    static Selection select(
        List<GlyphProvider.Conditional> providers, Set<FontOption> options, Function<GlyphProvider, Glyphs> glyphsOf) {
        List<GlyphProvider> chosen = new ArrayList<>();
        for (GlyphProvider.Conditional provider : providers) {
            if (provider.filter().apply(options)) {
                chosen.add(provider.provider());
            }
        }
        Set<GlyphProvider> used = new HashSet<>();
        Int2ObjectMap<IntList> byWidth = new Int2ObjectOpenHashMap<>();
        BitSet found = new BitSet();
        BitSet missing = new BitSet();
        for (GlyphProvider provider : chosen) {
            Glyphs glyphs = glyphsOf.apply(provider);
            boolean has = false;
            for (int i = 0; i < glyphs.codepoints.length; i++) {
                int codepoint = glyphs.codepoints[i];
                if (found.get(codepoint)) {
                    continue;
                }
                int width = glyphs.width(provider, i);
                if (width == Glyphs.NONE) {
                    missing.set(codepoint);
                    continue;
                }
                found.set(codepoint);
                has = true;
                add(byWidth, width, codepoint);
            }
            if (has) {
                used.add(provider);
            }
        }
        missing.andNot(found);
        for (int codepoint = missing.nextSetBit(0); codepoint >= 0; codepoint = missing.nextSetBit(codepoint + 1)) {
            for (GlyphProvider provider : chosen) {
                int width = Glyphs.widthOf(provider.getGlyph(codepoint));
                if (width != Glyphs.NONE) {
                    used.add(provider);
                    add(byWidth, width, codepoint);
                    break;
                }
            }
        }
        return new Selection(options, chosen.stream().filter(used::contains).toList(), byWidth);
    }

    private static void add(Int2ObjectMap<IntList> byWidth, int width, int codepoint) {
        if (width != Glyphs.WITHOUT_WIDTH) {
            byWidth.computeIfAbsent(width, any -> new IntArrayList()).add(codepoint);
        }
    }
}
