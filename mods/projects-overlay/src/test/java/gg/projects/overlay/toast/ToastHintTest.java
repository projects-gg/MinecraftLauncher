package gg.projects.overlay.toast;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertNull;
import static org.junit.jupiter.api.Assertions.assertTrue;

import gg.projects.overlay.keys.KeyHint;
import gg.projects.overlay.lang.Dictionary;
import gg.projects.overlay.lang.Language;
import java.awt.Font;
import java.awt.font.FontRenderContext;
import java.io.InputStream;
import java.util.List;
import org.junit.jupiter.api.Assumptions;
import org.junit.jupiter.api.Test;

/**
 * F7-OPEN and KEY-HINT: a toast's key hint is one line that says to press a key ("F7 ile arayüzü aç" was read as a
 * button, and players clicked it), the Fn form names both keys on one cap, and every line stays inside the card with
 * the keys' names on their caps.
 */
class ToastHintTest {
    /** The hints that name the overlay key. */
    private static final List<String> KEY_HINTS = List.of("projects_overlay.toast.hint.open",
        "projects_overlay.toast.hint.call", "projects_overlay.toast.hint.join", "projects_overlay.toast.hint.manage");
    private static final String SHORT = "projects_overlay." + ToastCard.SHORT_HINT;
    private static final String UNBOUND = "projects_overlay.toast.hint.unbound";
    /** The keys a laptop may give only with Fn held: the Fn form names one of them. */
    private static final List<String> F_KEYS = List.of("F1", "F2", "F3", "F4", "F5", "F6", "F7", "F8", "F9", "F10",
        "F11", "F12");
    /** The game rounds each glyph's advance to its pixel grid: the words keep this much room for it. */
    private static final int ROUNDING_SLACK = 8;

    @Test
    void aKeyNameGetsTheRoomTheRestOfTheLineLeaves() {
        assertEquals(41, ToastCard.keyRoom(ToastCard.TEXT_W, ToastCard.TEXT_W - 41));
        assertEquals(ToastCard.MAX_KEY_NAME, ToastCard.keyRoom(ToastCard.TEXT_W, 30), "short words: the old cap");
        assertEquals(ToastCard.MIN_KEY_NAME, ToastCard.keyRoom(ToastCard.TEXT_W, 200), "never cut to nothing");
    }

    @Test
    void aLineIsItsPartsWithASpaceBetweenThoseThatAreThere() {
        int s = ToastCard.HINT_SPACE;
        // "Açmak için [F7] tuşuna basın": words, a cap, words.
        assertEquals(37 + s + 14 + s + 36, ToastCard.lineWidth(new int[] {37, 36}, new int[] {14}));
        // A sentence that starts with its key ("[F7] tuşuna basın"), and words alone.
        assertEquals(14 + s + 40, ToastCard.lineWidth(new int[] {0, 40}, new int[] {14}));
        assertEquals(83, ToastCard.lineWidth(new int[] {83}, new int[] {}));
    }

    @Test
    void theKeysGoWhereTheSentenceHasThem() {
        assertEquals(List.of("Açmak için", "tuşuna basın"), ToastCard.split("Açmak için \u0000 tuşuna basın"));
        assertEquals(List.of("Press", "to open"), ToastCard.split("Press \u0000 to open"));
        assertEquals(List.of("", "tuşuna basın"), ToastCard.split("\u0000 tuşuna basın"));
        assertEquals(List.of("Press", ""), ToastCard.split("Press \u0000"));
        assertEquals(List.of("Açmak için Kontroller'den bir tuş atayın"),
            ToastCard.split("Açmak için Kontroller'den bir tuş atayın"));
    }

    @Test
    void fnHasACapOfItsOwn() {
        assertEquals("Fn", ToastCard.FN);
        assertEquals(".fn", ToastCard.FN_FORM);
        // "Açmak için [Fn] + [F7] tuşuna basın": the "+" between the caps is a word of its own.
        assertEquals(List.of("Açmak için", "+", "tuşuna basın"),
            ToastCard.split("Açmak için \u0000 + \u0000 tuşuna basın"));
        assertEquals(List.of("", "+", "tuşuna basın"), ToastCard.split("\u0000 + \u0000 tuşuna basın"));
    }

    @Test
    void noHintWhileTheHintIsOff() {
        assertNull(ToastCard.hintOf("toast.hint.open", "F7", KeyHint.Line.NONE));
    }

    @Test
    void everyKeyHintSaysToPressTheKey() {
        Dictionary words = Dictionary.shared();
        for (String key : KEY_HINTS) {
            String tr = words.template(Language.TURKISH, key);
            String en = words.template(Language.ENGLISH, key);
            assertTrue(tr.endsWith(" için %s tuşuna basın"), key + ": " + tr);
            assertTrue(en.startsWith("Press %s to "), key + ": " + en);
            // The Fn form: both keys on caps with "+" between, as laptop makers print them, and one "tuşuna" for the
            // two as for any chord ("Ctrl + C tuşuna basın").
            String fn = key + ToastCard.FN_FORM;
            assertEquals(tr.replace(" %s tuşuna basın", " %s + %s tuşuna basın"), words.template(Language.TURKISH, fn),
                fn);
            assertEquals(en.replace("Press %s ", "Press %s + %s "), words.template(Language.ENGLISH, fn), fn);
        }
        // Too wide for the card in the current letters (the game's pixel font at GUI 1): the keys alone.
        assertEquals("%s tuşuna basın", words.template(Language.TURKISH, SHORT));
        assertEquals("%s + %s tuşuna basın", words.template(Language.TURKISH, SHORT + ToastCard.FN_FORM));
        assertEquals("Press %s", words.template(Language.ENGLISH, SHORT));
        assertEquals("Press %s + %s", words.template(Language.ENGLISH, SHORT + ToastCard.FN_FORM));
        assertEquals("Açmak için Kontroller'den bir tuş atayın", words.template(Language.TURKISH, UNBOUND));
        assertEquals("To open, set a key in Controls", words.template(Language.ENGLISH, UNBOUND));
    }

    @Test
    void everyHintLineFitsTheCard() throws Exception {
        Font font = figtree();
        Assumptions.assumeTrue(font != null, "no font rasteriser in this JVM");
        Dictionary words = Dictionary.shared();
        for (Language language : Language.values()) {
            for (String key : KEY_HINTS) {
                String template = words.template(language, key);
                fits(font, language, template, "F7");
                // A long name (a rebound key) still shows whole beside the words.
                assertTrue(width(font, "Sağ Shift") <= room(font, template, 0, "Sağ Shift"), template);
            }
            // The Fn form shows for F1 to F12 only (F10 the widest in these letters): "Açmak için [Fn] + [F7] tuşuna
            // basın" fits the card with any of them; a longer sentence ("Yanıtlamak için …") gives way to the keys
            // alone where the card is too narrow for it, and those always fit.
            String open = words.template(language, KEY_HINTS.get(0) + ToastCard.FN_FORM);
            String keysAlone = words.template(language, SHORT + ToastCard.FN_FORM);
            for (String fKey : F_KEYS) {
                fits(font, language, open, ToastCard.FN, fKey);
                for (String key : KEY_HINTS) {
                    String sentence = words.template(language, key + ToastCard.FN_FORM);
                    wholeOrKeysAlone(font, language, sentence, keysAlone, ToastCard.FN, fKey);
                }
                fits(font, language, keysAlone, ToastCard.FN, fKey);
            }
            fits(font, language, words.template(language, SHORT), "Sağ Shift");
            fits(font, language, words.template(language, UNBOUND));
        }
    }

    /** The line with {@code keys} on its caps fits the card with room for the game's rounding. */
    private static void fits(Font font, Language language, String template, String... keys) {
        int line = line(font, template, keys);
        assertTrue(line <= ToastCard.TEXT_W - ROUNDING_SLACK, language + ": " + template + " is " + line + " wide");
    }

    /**
     * The line {@code ToastCard.hintOf} shows for {@code template} with {@code keys}: the sentence where the card has
     * room for it, else the keys alone ({@code keysAlone}). One of the two fits with room for the game's rounding; a
     * sentence nearer the edge than that is whole or gives way as the game's letters measure it, inside the card
     * either way.
     */
    private static void wholeOrKeysAlone(Font font, Language language, String template, String keysAlone,
        String... keys) {
        int whole = line(font, template, keys);
        int alone = line(font, keysAlone, keys);
        assertTrue(Math.min(whole, alone) <= ToastCard.TEXT_W - ROUNDING_SLACK,
            language + ": " + template + " is " + whole + " wide, " + keysAlone + " " + alone);
    }

    /** The room key {@code index} gets in the line, as {@code ToastCard.Hint.of} gives it. */
    private static int room(Font font, String template, int index, String... keys) {
        int nameWidth = width(font, keys[index]);
        return ToastCard.keyRoom(ToastCard.TEXT_W, line(font, template, keys) - nameWidth);
    }

    private static int line(Font font, String template, String... keys) {
        List<String> parts = ToastCard.split(template.replace("%s", "\u0000"));
        int[] words = new int[parts.size()];
        for (int i = 0; i < words.length; i++) {
            words[i] = width(font, parts.get(i));
        }
        int[] caps = new int[keys.length];
        for (int i = 0; i < caps.length; i++) {
            caps[i] = width(font, keys[i]) + 2 * ToastCard.KEY_PAD;
        }
        return ToastCard.lineWidth(words, caps);
    }

    private static int width(Font font, String text) {
        if (text.isEmpty()) {
            return 0;
        }
        FontRenderContext frc = new FontRenderContext(null, true, true);
        return (int) Math.ceil(font.getStringBounds(text, frc).getWidth());
    }

    /** The toasts' small face (Figtree Medium at 7.5 GUI pixels, as font/small_*.json bakes it), or null. */
    private static Font figtree() {
        try (InputStream in = ToastHintTest.class.getResourceAsStream(
            "/assets/projects_overlay/font/figtree-medium.ttf")) {
            return in == null ? null : Font.createFont(Font.TRUETYPE_FONT, in).deriveFont(7.5f);
        } catch (Exception | Error e) {
            return null;
        }
    }
}
