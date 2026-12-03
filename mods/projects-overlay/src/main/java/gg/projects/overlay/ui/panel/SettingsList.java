package gg.projects.overlay.ui.panel;

import com.mojang.blaze3d.platform.InputConstants;
import gg.projects.overlay.lang.Language;
import gg.projects.overlay.motion.Ease;
import gg.projects.overlay.motion.Spring;
import gg.projects.overlay.motion.Tween;
import gg.projects.overlay.settings.Defaults;
import gg.projects.overlay.settings.OverlaySettings;
import gg.projects.overlay.settings.SocialRows;
import gg.projects.overlay.state.OverlayState;
import gg.projects.overlay.ui.Fonts;
import gg.projects.overlay.ui.Sounds;
import gg.projects.overlay.ui.Texts;
import gg.projects.overlay.ui.Theme;
import gg.projects.overlay.ui.draw.Draw;
import gg.projects.overlay.ui.draw.Frames;
import gg.projects.overlay.ui.draw.Icon;
import java.util.ArrayList;
import java.util.HashMap;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import java.util.function.BiConsumer;
import java.util.function.BooleanSupplier;
import java.util.function.Function;
import java.util.function.IntConsumer;
import java.util.function.Predicate;
import java.util.function.Supplier;
import java.util.function.UnaryOperator;
import net.minecraft.client.gui.Font;
import net.minecraft.client.gui.GuiGraphicsExtractor;
import net.minecraft.client.gui.narration.NarratedElementType;
import net.minecraft.client.gui.narration.NarrationElementOutput;
import net.minecraft.client.input.KeyEvent;
import net.minecraft.client.input.MouseButtonEvent;
import net.minecraft.network.chat.Component;
import net.minecraft.util.FormattedCharSequence;

/**
 * The overlay's settings page, one list: switches, choices and sliders in rows, the shortcuts, and "Varsayılana Dönün"
 * (with "Geri Alın" for a while after). The mouse clicks and drags; the keyboard moves with the arrows (up and down between
 * rows, left and right to change), Enter or Space flips. A change applies at once: the next toast already follows it.
 * Switch thumbs and choice plates glide on springs (they jump under reduced motion).
 *
 * <p>Adding a row: one {@code add(...)} in the constructor, to its part of the page ({@link #rebuild} puts the parts
 * together, with the rows that come and go with what the launcher says). A row may carry a help line
 * ({@link Item#hint}: one short sentence saying what it really changes, wrapped beside its control, as the launcher's
 * settings rows do); a section may too, under its title. A key the game binds goes in as a {@link Shortcut}:
 * "Varsayılana Dönün" covers it with the display settings ({@link Defaults}).
 *
 * <p>OVL-SOC2, while the launcher says it takes them ({@link People}): "Oyunda gösterilecek kartlar" (every card kind
 * it takes over when off here, apart from the cards' look under "Bildirimler"), "Arkadaş bildirimleri" (its own
 * switches, shared with it) and "Engellenenler" with "Engeli Kaldırın". The rows follow the launcher's words.
 */
public final class SettingsList extends PanelWidget {
    private static final int ROW_H = 20;
    private static final int SECTION_H = 18;
    /** A help line's height (small face), and the gap between a row's words and its control. */
    private static final int HINT_LINE_H = 10;
    private static final int CONTROL_GAP = 10;
    private static final int TOGGLE_W = 18;
    private static final int TOGGLE_H = 10;
    private static final int SLIDER_W = 60;
    private static final long UNDO_MS = 6_000;
    /** "Varsayılana Dönün" stands apart from the last section: a hairline this far down its row, the button below it. */
    private static final int RESET_RULE = 6;
    private static final int RESET_H = RESET_RULE + 26;
    /** The note's plate at the list's foot ("X artık engelli değil"), as the friend list's. */
    private static final int NOTE_H = 14;

    private abstract static class Item {
        String label;
        /** The label as it fits beside the row's control (an ellipsis when narrow); set by {@link #layout}. */
        String fitted = "";
        /** One short line under the label saying what the row really changes, or null. Wrapped by {@link #layout}. */
        String hint;
        List<FormattedCharSequence> hintLines = List.of();
        float y;
        int height = ROW_H;

        /** Whether the arrows and the pointer stop on it (section titles and quiet lines they pass). */
        boolean selectable() {
            return true;
        }

        boolean enabled(OverlaySettings s) {
            return true;
        }

        Component value(OverlaySettings s) {
            return Component.empty();
        }
    }

    private static final class Section extends Item {
        Section(String label) {
            this(label, null);
        }

        /** {@code hint}: one quiet line under the title, about every row of the section ("Launcher'la ortak."). */
        Section(String label, String hint) {
            this.label = label;
            this.hint = hint;
            this.height = SECTION_H;
        }

        @Override
        boolean selectable() {
            return false;
        }
    }

    /** A quiet line in place of rows ("Kimseyi engellemediniz."): nothing to press. */
    private static final class QuietLine extends Item {
        QuietLine(String label) {
            this.label = label;
        }

        @Override
        boolean selectable() {
            return false;
        }
    }

    private static final class Toggle extends Item {
        final Predicate<OverlaySettings> get;
        final Function<OverlaySettings, OverlaySettings> flip;
        final Spring thumb = Spring.snappy(0f);
        final Tween on = new Tween(0f);
        Predicate<OverlaySettings> enabledIf;
        /** A switch kept elsewhere than in the overlay's settings (the launcher's emoji picker): the flip goes here. */
        java.util.function.Consumer<Boolean> pick;
        boolean placed;

        Toggle(String label, Predicate<OverlaySettings> get, Function<OverlaySettings, OverlaySettings> flip) {
            this.label = label;
            this.get = get;
            this.flip = flip;
        }

        @Override
        boolean enabled(OverlaySettings s) {
            return enabledIf == null || enabledIf.test(s);
        }

        @Override
        Component value(OverlaySettings s) {
            // The overlay's words, not the game's "On" / "Off": the game may speak another language.
            return Texts.tr(get.test(s) ? "settings.on" : "settings.off");
        }
    }

    private static final class Slider extends Item {
        final Function<OverlaySettings, Integer> get;
        final java.util.function.BiFunction<OverlaySettings, Integer, OverlaySettings> set;
        final Sounds.Cue cue;
        final Predicate<OverlaySettings> enabledIf;
        final Spring shown = Spring.snappy(0f);
        boolean placed;
        int labelValue = -1;
        String labelText = "";

        Slider(String label, Function<OverlaySettings, Integer> get,
            java.util.function.BiFunction<OverlaySettings, Integer, OverlaySettings> set, Sounds.Cue cue,
            Predicate<OverlaySettings> enabledIf) {
            this.label = label;
            this.get = get;
            this.set = set;
            this.cue = cue;
            this.enabledIf = enabledIf;
        }

        @Override
        boolean enabled(OverlaySettings s) {
            return enabledIf.test(s);
        }

        @Override
        Component value(OverlaySettings s) {
            return Component.literal(Texts.percent(get.apply(s)));
        }
    }

    private static final class Choice extends Item {
        final String[] options;
        final int[] widths;
        final Function<OverlaySettings, Integer> get;
        final java.util.function.BiFunction<OverlaySettings, Integer, OverlaySettings> set;
        final Spring plate = Spring.snappy(0f);
        /** A choice kept elsewhere than in the overlay's settings (the language, the launcher's): the pick goes here. */
        IntConsumer pick;
        BooleanSupplier enabledIf;
        boolean placed;
        float optionWidth;
        /** The GUI scale and font the widths were measured in (LABEL-FIT: they change with them). */
        private int measuredFor = -1;

        Choice(String label, String[] options, Function<OverlaySettings, Integer> get,
            java.util.function.BiFunction<OverlaySettings, Integer, OverlaySettings> set) {
            this.label = label;
            this.options = options;
            this.widths = new int[options.length];
            this.get = get;
            this.set = set;
            measure();
        }

        /**
         * The options measured again when the GUI scale or the font changed (the game's pixel font at GUI 1 is wider
         * than ours): each option's box always holds its words.
         */
        Choice measure() {
            int key = Draw.scale() * 2 + (Fonts.bundled() ? 1 : 0);
            if (key != measuredFor) {
                measuredFor = key;
                Font small = Fonts.small();
                int widest = 0;
                for (int i = 0; i < options.length; i++) {
                    widths[i] = small.width(options[i]);
                    widest = Math.max(widest, widths[i]);
                }
                optionWidth = widest + 12;
            }
            return this;
        }

        @Override
        boolean enabled(OverlaySettings s) {
            return enabledIf == null || enabledIf.getAsBoolean();
        }

        @Override
        Component value(OverlaySettings s) {
            return Component.literal(options[get.apply(s)]);
        }
    }

    /**
     * The "Dil" row (OVL-LANG): the language the overlay shows, whether a pick reaches the launcher now (which keeps it),
     * and the pick. The options name themselves in their own language.
     */
    public interface Languages {
        Language current();

        boolean editable();

        void pick(Language language);
    }

    /**
     * The "Sohbette emoji seçici" row (CHAT-EMOJI): the launcher's switch (its Settings → Genel shows the same one), whether
     * a flip reaches the launcher now (which keeps it), and the flip. "Varsayılana Dönün" leaves it alone, as the language.
     */
    public interface EmojiSwitch {
        boolean on();

        boolean editable();

        void set(boolean on);
    }

    /**
     * OVL-SOC2: what the launcher says of the player's people, and the page's presses about them. The state says which
     * rows show (the card kinds it takes, its notification switches, the blocked people); a switch goes to the launcher
     * ({@code setNotify}, which shows it at once), "Engeli Kaldırın" too ({@code unblock}; its note says how it went).
     * "Varsayılana Dönün" leaves the launcher's switches and the blocked people alone, as the language.
     */
    public interface People {
        OverlayState state();

        void setNotify(String key, boolean on);

        void unblock(String id, String name);

        static People of(Supplier<OverlayState> state, BiConsumer<String, Boolean> notify,
            BiConsumer<String, String> unblock) {
            return new People() {
                @Override
                public OverlayState state() {
                    return state.get();
                }

                @Override
                public void setNotify(String key, boolean on) {
                    notify.accept(key, on);
                }

                @Override
                public void unblock(String id, String name) {
                    unblock.accept(id, name);
                }
            };
        }
    }

    /**
     * A key the game binds that the page offers under "Kısayol" (the overlay key): its row's words, the key's name, and
     * changing it in the game's Controls. "Varsayılana Dönün" puts it back with the display settings ({@link Defaults}).
     */
    public interface Shortcut extends Defaults.Key {
        /** The row's words ("Arayüzü Açın ve Kapatın"). */
        String label();

        /** The bound key's name in the game's language ("F7"), or null when no key is bound. */
        String name();

        /** Opens the game's Controls, where the player binds it. */
        void change();
    }

    private static final class KeyRow extends Item {
        final Shortcut shortcut;
        final String changeLabel;
        final String noneLabel;
        String shown;
        boolean bound;
        long checkedAt;

        KeyRow(Shortcut shortcut) {
            this.label = shortcut.label();
            this.shortcut = shortcut;
            this.changeLabel = Texts.str("settings.key.change");
            this.noneLabel = Texts.str("settings.key.none");
        }

        /** The key's name, read again at most twice a second (it changes in Controls, or with "Varsayılana Dönün"). */
        void check(long now) {
            if (shown == null || now - checkedAt > 500) {
                String k = shortcut.name();
                bound = k != null;
                shown = k == null ? noneLabel : k;
                checkedAt = now;
            }
        }

        @Override
        Component value(OverlaySettings s) {
            String k = shortcut.name();
            return k == null ? Texts.tr("settings.key.none") : Component.literal(k);
        }
    }

    /** Someone the player blocked (OVL-SOC2): their name and "Engeli Kaldırın", a quiet button (never gold). */
    private static final class BlockedRow extends Item {
        final String id;
        /** The name as it fits beside the button, in display order. */
        FormattedCharSequence name = FormattedCharSequence.EMPTY;

        BlockedRow(String id, String name) {
            this.id = id;
            this.label = name;
        }

        @Override
        Component value(OverlaySettings s) {
            return Texts.tr("settings.unblock");
        }
    }

    private static final class ResetRow extends Item {
        ResetRow(String label) {
            this.label = label;
            this.height = RESET_H;
        }
    }

    private final Supplier<OverlaySettings> settings;
    private final java.util.function.Consumer<UnaryOperator<OverlaySettings>> apply;
    private final List<Shortcut> shortcuts;
    private final People people;
    private final List<Item> items = new ArrayList<>();
    /** The rows that always show, in their places; {@link #rebuild} puts them together with the launcher's. */
    private final List<Item> general = new ArrayList<>();
    private final Section notifications;
    private final Section cardsSection;
    private final Map<String, Toggle> cardToggles = new LinkedHashMap<>();
    private final Toggle infoToggle;
    private final List<Item> look = new ArrayList<>();
    private final Section friendNotify;
    private final Map<String, Toggle> notifyToggles = new HashMap<>();
    private final List<Item> rest = new ArrayList<>();
    private final Section blockedSection;
    private final QuietLine blockedEmpty;
    private final Map<String, BlockedRow> blockedRows = new HashMap<>();
    private final ResetRow resetRow;
    private final String unblockLabel;
    private final Spring scroll = Spring.snappy(0f);
    private int selected = -1;
    private float contentHeight;
    private boolean reducedMotion;
    private long lastFrame;
    private Slider dragging;
    private Defaults.Undo undo;
    private long undoUntil;
    private String resetLabel = "";
    private String resetDone = "";
    private String undoLabel = "";
    /** What the rows were laid out for: the list's width, the GUI scale and whether the bundled fonts draw. */
    private int laidWidth = -1;
    private int laidScale = -1;
    private boolean laidBundled;
    /** The state's revision the rows were last checked against, and what decided them then ({@link #shapeOf}). */
    private int seenRevision = Integer.MIN_VALUE;
    private String shape = "";
    /** The person note at the list's foot ("X artık engelli değil"), as the friend list says it. */
    private OverlayState.PersonNote note;
    private FormattedCharSequence noteText;
    private float noteWidth;
    private boolean noteError;
    private boolean noteComing;
    private final Tween noteAlpha = new Tween(0f);

    /**
     * {@code shortcuts}: the keys under "Kısayol" (the overlay key and the chat emoji picker's, both in the game's
     * Controls). {@code languages}: the "Dil" row's language, the launcher's (OVL-LANG), at the top under "Genel"; null
     * leaves it out (an older launcher: the overlay follows the game's language).
     */
    public SettingsList(Supplier<OverlaySettings> settings,
        java.util.function.Consumer<UnaryOperator<OverlaySettings>> apply, List<Shortcut> shortcuts,
        Languages languages) {
        this(settings, apply, shortcuts, languages, null);
    }

    /**
     * {@code emojis}: the chat's emoji picker switch (CHAT-EMOJI), the launcher's, under "Genel" after the language; null
     * leaves it out.
     */
    public SettingsList(Supplier<OverlaySettings> settings,
        java.util.function.Consumer<UnaryOperator<OverlaySettings>> apply, List<Shortcut> shortcuts,
        Languages languages, EmojiSwitch emojis) {
        this(settings, apply, shortcuts, languages, emojis, false);
    }

    /**
     * {@code voice}: the launcher speaks of voice chat in this game (VOICE-O): a "Sesli sohbet" section after the
     * notifications, with "Konuşanlar Gösterilsin".
     */
    public SettingsList(Supplier<OverlaySettings> settings,
        java.util.function.Consumer<UnaryOperator<OverlaySettings>> apply, List<Shortcut> shortcuts,
        Languages languages, EmojiSwitch emojis, boolean voice) {
        this(settings, apply, shortcuts, languages, emojis, voice, null);
    }

    /**
     * {@code people} (OVL-SOC2): the launcher's words about the player's people, and the presses about them; null
     * leaves out every row that follows them (the page as before).
     */
    public SettingsList(Supplier<OverlaySettings> settings,
        java.util.function.Consumer<UnaryOperator<OverlaySettings>> apply, List<Shortcut> shortcuts,
        Languages languages, EmojiSwitch emojis, boolean voice, People people) {
        super(0, 0, 100, 100, Texts.tr("settings.title"));
        this.settings = settings;
        this.apply = apply;
        this.shortcuts = List.copyOf(shortcuts);
        this.people = people;
        if (languages != null || emojis != null) {
            general.add(new Section(Texts.str("settings.general")));
        }
        if (languages != null) {
            Language[] all = Language.values();
            String[] names = new String[all.length];
            for (int i = 0; i < all.length; i++) {
                names[i] = all[i].ownName;
            }
            Choice language = new Choice(Texts.str("settings.language"), names, s -> languages.current().ordinal(),
                null);
            language.pick = i -> languages.pick(all[i]);
            language.enabledIf = languages::editable;
            general.add(language);
        }
        if (emojis != null) {
            Toggle picker = new Toggle(Texts.str("settings.chat_emoji"), s -> emojis.on(), s -> s);
            picker.pick = emojis::set;
            picker.enabledIf = s -> emojis.editable();
            general.add(picker);
        }
        notifications = new Section(Texts.str("settings.notifications"));
        // The card kinds (OVL-SOC2: the newer four show only while the launcher takes them, in their own section).
        for (String group : SocialRows.CARDS) {
            cardToggles.put(group, new Toggle(Texts.str(SocialRows.words(group)), s -> SocialRows.shows(s, group),
                s -> SocialRows.show(s, group, !SocialRows.shows(s, group))));
        }
        infoToggle = new Toggle(Texts.str("settings.toasts.info"), OverlaySettings::infoToasts,
            s -> s.withInfoToasts(!s.infoToasts()));
        cardsSection = new Section(Texts.str("settings.cards"), Texts.str("settings.cards.hint"));
        Toggle text = new Toggle(Texts.str("settings.show_text"), OverlaySettings::showMessageText,
            s -> s.withShowMessageText(!s.showMessageText()));
        text.enabledIf = OverlaySettings::messageToasts;
        look.add(text);
        // KEY-HINT: the toasts' one line that says which key opens the panel (the owner: a switch to hide it).
        look.add(new Toggle(Texts.str("settings.key_hint"), OverlaySettings::showKeyHint,
            s -> s.withShowKeyHint(!s.showKeyHint())));
        look.add(new Choice(Texts.str("settings.duration"), new String[] {Texts.str("settings.duration.short"),
            Texts.str("settings.duration.normal"), Texts.str("settings.duration.long")},
            s -> s.duration().ordinal(), (s, i) -> s.withDuration(OverlaySettings.Duration.values()[i])));
        look.add(new Choice(Texts.str("settings.corner"), new String[] {Texts.str("settings.corner.bottom"),
            Texts.str("settings.corner.top")}, s -> s.corner().ordinal(),
            (s, i) -> s.withCorner(OverlaySettings.Corner.values()[i])));
        // OVL-SOC2: the launcher's notification switches; what they show is always what it said last.
        friendNotify = new Section(Texts.str("settings.friend_notify"), Texts.str("settings.friend_notify.hint"));
        if (people != null) {
            for (SocialRows.Notify n : SocialRows.notify(true, true)) {
                Toggle t = new Toggle(Texts.str(n.words()), s -> SocialRows.on(prefsNow(), n.key()), s -> s);
                t.pick = on -> people.setNotify(n.key(), on);
                notifyToggles.put(n.key(), t);
            }
        }
        if (voice) {
            rest.add(new Section(Texts.str("voice.title")));
            rest.add(new Toggle(Texts.str("settings.voice.speakers"), OverlaySettings::showSpeakers,
                s -> s.withShowSpeakers(!s.showSpeakers())));
        }
        rest.add(new Section(Texts.str("settings.sound")));
        rest.add(new Toggle(Texts.str("settings.sound.message"), OverlaySettings::messageSound,
            s -> s.withMessageSound(!s.messageSound())));
        rest.add(new Slider(Texts.str("settings.sound.volume"), OverlaySettings::messageVolume,
            OverlaySettings::withMessageVolume, Sounds.Cue.MESSAGE, OverlaySettings::messageSound));
        rest.add(new Toggle(Texts.str("settings.sound.call"), OverlaySettings::callSound,
            s -> s.withCallSound(!s.callSound())));
        rest.add(new Slider(Texts.str("settings.sound.volume"), OverlaySettings::callVolume,
            OverlaySettings::withCallVolume, Sounds.Cue.CALL, OverlaySettings::callSound));
        rest.add(new Section(Texts.str("settings.motion")));
        Toggle motion = new Toggle(Texts.str("settings.reduce_motion"), OverlaySettings::reduceMotion,
            s -> s.withReduceMotion(!s.reduceMotion()));
        // What it really turns off (OVL-FIX; testers did not know): the panel's and the toasts' slide, the stickers'
        // motion. Dialogs, switches and scrolling stop moving too; those the player does not miss.
        motion.hint = Texts.str("settings.reduce_motion.hint");
        rest.add(motion);
        if (!this.shortcuts.isEmpty()) {
            rest.add(new Section(Texts.str("settings.key")));
            for (Shortcut shortcut : this.shortcuts) {
                rest.add(new KeyRow(shortcut));
            }
        }
        // OVL-SOC2: the blocked people last (a long list pushes no setting down), above the reset (which leaves them).
        blockedSection = new Section(Texts.str("settings.blocked"));
        blockedEmpty = new QuietLine(Texts.str("settings.blocked.empty"));
        unblockLabel = Texts.str("settings.unblock");
        resetLabel = Texts.str("settings.reset");
        resetRow = new ResetRow(resetLabel);
        resetDone = Texts.str("settings.reset.done");
        undoLabel = Texts.str("settings.reset.undo");
        OverlayState st = people == null ? null : people.state();
        if (st != null) {
            seenRevision = st.revision();
            shape = shapeOf(st);
        }
        rebuild(st);
    }

    public void setReducedMotion(boolean value) {
        reducedMotion = value;
    }

    /** The scenario driver: the "Dil" row chosen as the arrow keys choose it (false: there is no such row). */
    public boolean chooseLanguageRow() {
        for (int i = 0; i < items.size(); i++) {
            if (items.get(i) instanceof Choice c && c.pick != null) {
                selected = i;
                reveal();
                return true;
            }
        }
        return false;
    }

    /** The scenario driver: the middle of the "Dil" row's option {@code index} on screen, or null without the row. */
    public float[] languageOption(int index) {
        for (Item item : items) {
            if (item instanceof Choice c && c.pick != null) {
                c.measure();
                float wellX = getX() + getWidth() - (c.optionWidth * c.options.length + 4);
                return new float[] {wellX + 2 + (index + 0.5f) * c.optionWidth,
                    getY() + c.y - scroll.value() + c.height / 2f};
            }
        }
        return null;
    }

    /** The scenario driver: the list scrolled to its end at once ("Hareket", "Kısayol" and the reset in view). */
    public void scrollToEnd() {
        follow();
        layout();
        scroll.snap(maxScroll());
    }

    /** The scenario driver: the list scrolled at once so the section titled {@code title} is at its top (false: none). */
    public boolean scrollToSectionForDriver(String title) {
        follow();
        layout();
        for (Item item : items) {
            if (item instanceof Section && item.label.equals(title)) {
                scroll.snap(Math.max(0f, Math.min(maxScroll(), item.y)));
                return true;
            }
        }
        return false;
    }

    /** The scenario driver: the middle of "Varsayılana Dönün" (or "Geri Alın") on screen. */
    public float[] resetButton() {
        for (Item item : items) {
            if (item instanceof ResetRow) {
                float[] span = resetSpan(now());
                return new float[] {span[0] + span[1] / 2f, resetMid(getY() + item.y - scroll.value(), item)};
            }
        }
        return null;
    }

    /** The scenario driver: whether "Varsayılana Dönün" can be pressed now (something differs, or "Geri Alın" is up). */
    public boolean resetAvailable() {
        return resetAvailable(settings.get(), now());
    }

    /** Stands where {@code from} stood: the same row chosen, the same scroll (the panel built anew in another language). */
    public void carry(SettingsList from) {
        if (from == null || from.items.size() != items.size()) {
            return;
        }
        selected = from.selected;
        scroll.snap(from.scroll.target());
    }

    /** The launcher's notification switches as it said them last, or null. */
    private OverlayState.Prefs prefsNow() {
        OverlayState st = people == null ? null : people.state();
        return st == null ? null : st.prefs();
    }

    /**
     * What decides the launcher's rows (OVL-SOC2): which sections it takes, and who is blocked. The rows are put
     * together again only when it changes.
     */
    private static String shapeOf(OverlayState st) {
        StringBuilder b = new StringBuilder(64);
        b.append(st.cards2() ? 'c' : '-').append(st.prefs() != null ? 'p' : '-').append(st.crews2() ? 'w' : '-')
            .append(st.has("chat") ? 'h' : '-').append(st.people5() ? 'b' : '-');
        if (st.people5()) {
            for (OverlayState.Request r : st.blocked()) {
                b.append('\n').append(r.id()).append('\t').append(r.name());
            }
        }
        return b.toString();
    }

    /** The rows follow the launcher's words: checked when the state changed, put together again when they changed. */
    private void follow() {
        OverlayState st = people == null ? null : people.state();
        if (st == null || st.revision() == seenRevision) {
            return;
        }
        seenRevision = st.revision();
        String next = shapeOf(st);
        if (!next.equals(shape)) {
            shape = next;
            rebuild(st);
        }
    }

    /**
     * The rows in their order for what the launcher says now ({@code st}; null: none of its rows). The chosen row stays
     * chosen and the rows in view stay where they are; a row that went (someone no longer blocked) hands the choice to
     * the one that took its place, else to the row above, never to the reset below it (Enter would press it next).
     */
    private void rebuild(OverlayState st) {
        Item was = selected >= 0 && selected < items.size() ? items.get(selected) : null;
        int wasIndex = selected;
        Item anchor = was != null && inView(was) ? was : firstInView();
        float anchorTop = anchor == null ? 0f : anchor.y - scroll.target();
        items.clear();
        items.addAll(general);
        if (st != null && st.cards2()) {
            // The launcher takes over the kinds turned off here: they have their own section, with what that means.
            items.add(cardsSection);
            items.addAll(cardToggles.values());
            items.add(notifications);
            items.add(infoToggle);
        } else {
            items.add(notifications);
            items.add(cardToggles.get("message"));
            items.add(cardToggles.get("call"));
            items.add(cardToggles.get("invite"));
            items.add(infoToggle);
        }
        items.addAll(look);
        if (st != null && st.prefs() != null && !notifyToggles.isEmpty()) {
            items.add(friendNotify);
            for (SocialRows.Notify n : SocialRows.notify(st.crews2(), st.has("chat"))) {
                items.add(notifyToggles.get(n.key()));
            }
        }
        items.addAll(rest);
        Map<String, BlockedRow> kept = new HashMap<>();
        if (st != null && st.people5()) {
            items.add(blockedSection);
            List<OverlayState.Request> blocked = st.blocked();
            if (blocked.isEmpty()) {
                items.add(blockedEmpty);
            }
            for (OverlayState.Request r : blocked) {
                BlockedRow row = blockedRows.get(r.id());
                if (row == null || !row.label.equals(r.name())) {
                    row = new BlockedRow(r.id(), r.name());
                }
                if (kept.putIfAbsent(r.id(), row) == null) {
                    items.add(row);
                }
            }
        }
        blockedRows.clear();
        blockedRows.putAll(kept);
        items.add(resetRow);
        if (was != null) {
            int i = items.indexOf(was);
            selected = i >= 0 ? i : settle(wasIndex, was);
        }
        laidWidth = -1;
        layout();
        if (anchor != null && items.contains(anchor)) {
            scroll.snap(Math.max(0f, Math.min(maxScroll(), anchor.y - anchorTop)));
        }
    }

    /** The row that takes a gone row's choice: the same kind in its place, else the nearest above, else below. */
    private int settle(int index, Item was) {
        int i = Math.min(index, items.size() - 1);
        if (i < 0) {
            return -1;
        }
        if (items.get(i).selectable() && items.get(i).getClass() == was.getClass()) {
            return i;
        }
        for (int j = i - 1; j >= 0; j--) {
            if (items.get(j).selectable()) {
                return j;
            }
        }
        for (int j = i; j < items.size(); j++) {
            if (items.get(j).selectable()) {
                return j;
            }
        }
        return -1;
    }

    private boolean inView(Item item) {
        float top = scroll.target();
        return item.y + item.height > top && item.y < top + getHeight();
    }

    private Item firstInView() {
        for (Item item : items) {
            if (inView(item)) {
                return item;
            }
        }
        return null;
    }

    /**
     * Lays the rows out for the list's width and the fonts drawing now: a row with a help line is as tall as its
     * wrapped words, a label too long beside its control ends in an ellipsis. Runs again only when the width, the GUI
     * scale or the font (the game's at GUI 1) changed, or the rows did.
     */
    private void layout() {
        int width = getWidth();
        int scale = Draw.scale();
        boolean bundled = Fonts.bundled();
        if (width == laidWidth && scale == laidScale && bundled == laidBundled) {
            return;
        }
        laidWidth = width;
        laidScale = scale;
        laidBundled = bundled;
        Font ui = Fonts.ui();
        Font small = Fonts.small();
        float y = 0f;
        for (Item item : items) {
            if (item instanceof Section) {
                if (item.hint != null) {
                    // The section's line under its title, then a pixel of air before its first row.
                    item.hintLines = balanced(small, Component.literal(item.hint), Math.max(60, width));
                    item.height = SECTION_H + item.hintLines.size() * HINT_LINE_H + 1;
                }
            } else if (item instanceof QuietLine) {
                item.fitted = Texts.fit(small, item.label, Math.max(24, width));
            } else if (!(item instanceof ResetRow)) {
                if (item instanceof KeyRow k) {
                    // The key's own name, not "Atanmamış", decides how much room its words have.
                    k.check(now());
                }
                int room = Math.max(24, width - controlWidth(item, small) - CONTROL_GAP);
                if (item instanceof BlockedRow b) {
                    b.name = Texts.visual(Texts.fit(ui, b.label, room));
                } else {
                    item.fitted = Texts.fit(ui, item.label, room);
                }
                if (item.hint != null) {
                    item.hintLines = balanced(small, Component.literal(item.hint), Math.max(60, room));
                    // The label sits where a plain row's sits; the help lines follow, then a little air.
                    item.height = ROW_H + item.hintLines.size() * HINT_LINE_H - 1;
                }
            }
            item.y = y;
            y += item.height;
        }
        contentHeight = y + 4;
        if (scroll.target() > maxScroll()) {
            scroll.snap(maxScroll());
        }
    }

    /**
     * {@code text} wrapped to {@code room} in as many lines as that takes, but as narrow as those lines allow, so they
     * come out even and no word is left alone on the last one (the launcher's {@code text-wrap: balance}). Two lines
     * break after a comma when both halves fit: each line then reads as it is said.
     */
    private static List<FormattedCharSequence> balanced(Font font, Component text, int room) {
        List<FormattedCharSequence> lines = font.split(text, room);
        if (lines.size() < 2) {
            return lines;
        }
        if (lines.size() == 2) {
            List<FormattedCharSequence> clauses = atClause(font, text.getString(), room);
            if (clauses != null) {
                return clauses;
            }
        }
        int lo = room / 2;
        int hi = room;
        while (lo < hi) {
            int mid = (lo + hi) >>> 1;
            if (font.split(text, mid).size() <= lines.size()) {
                hi = mid;
            } else {
                lo = mid + 1;
            }
        }
        return font.split(text, hi);
    }

    /** {@code text} as two lines broken after one of its commas (the evenest pair that fits), or null. */
    private static List<FormattedCharSequence> atClause(Font font, String text, int room) {
        List<FormattedCharSequence> best = null;
        int bestWidth = Integer.MAX_VALUE;
        for (int i = text.indexOf(", "); i > 0; i = text.indexOf(", ", i + 1)) {
            String first = text.substring(0, i + 1);
            String rest = text.substring(i + 2);
            int widest = Math.max(font.width(first), font.width(rest));
            if (widest <= room && widest < bestWidth) {
                bestWidth = widest;
                best = List.of(Component.literal(first).getVisualOrderText(),
                    Component.literal(rest).getVisualOrderText());
            }
        }
        return best;
    }

    /** How wide a row's control is (its words wrap beside it). */
    private float controlWidthFloat(Item item, Font small) {
        if (item instanceof Toggle) {
            return TOGGLE_W;
        } else if (item instanceof Slider) {
            return SLIDER_W + 6 + small.width(Texts.percent(OverlaySettings.MAX_VOLUME));
        } else if (item instanceof Choice c) {
            return c.measure().optionWidth * c.options.length + 4;
        } else if (item instanceof KeyRow k) {
            String shown = k.shown == null ? k.noneLabel : k.shown;
            return changeWidth(k) + 6 + small.width(shown) + 6;
        } else if (item instanceof BlockedRow) {
            return unblockWidth();
        }
        return 0f;
    }

    private int controlWidth(Item item, Font small) {
        return (int) Math.ceil(controlWidthFloat(item, small));
    }

    /** A choice row's pick: the launcher's choice goes to it, the overlay's own changes its settings. */
    private void choose(Choice c, int option) {
        if (c.pick != null) {
            undoUntil = 0;
            c.pick.accept(option);
        } else {
            change(x -> c.set.apply(x, option));
        }
    }

    private float maxScroll() {
        return Math.max(0f, contentHeight - getHeight());
    }

    private void change(UnaryOperator<OverlaySettings> op) {
        undoUntil = 0;
        apply.accept(op);
    }

    /**
     * Whether a row takes input now: the reset only while something differs from its default or "Geri Alın" is up, a
     * blocked person's row not while their "Engeli Kaldırın" is on its way.
     */
    private boolean enabled(Item item, OverlaySettings s, long now) {
        if (item instanceof ResetRow) {
            return resetAvailable(s, now);
        }
        if (item instanceof BlockedRow b) {
            OverlayState st = people == null ? null : people.state();
            return st != null && !st.pressing("unblock", b.id);
        }
        return item.enabled(s);
    }

    private boolean resetAvailable(OverlaySettings s, long now) {
        return undoing(now) || !Defaults.all(s, shortcuts);
    }

    private boolean undoing(long now) {
        return undoUntil > now && undo != null;
    }

    private void activate(Item item, int direction) {
        OverlaySettings s = settings.get();
        if (!enabled(item, s, now())) {
            return;
        }
        if (item instanceof Toggle t) {
            boolean on = t.get.test(s);
            if (direction == 0 || (direction > 0) != on) {
                if (t.pick != null) {
                    undoUntil = 0;
                    t.pick.accept(!on);
                } else {
                    change(t.flip::apply);
                }
            }
        } else if (item instanceof Choice c) {
            int now = c.get.apply(s);
            int next = direction == 0 ? (now + 1) % c.options.length
                : Math.max(0, Math.min(c.options.length - 1, now + direction));
            if (next != now) {
                choose(c, next);
            }
        } else if (item instanceof Slider sl) {
            if (direction != 0) {
                int next = OverlaySettings.clampVolume(sl.get.apply(s) + direction * 5);
                change(x -> sl.set.apply(x, next));
                Sounds.preview(sl.cue, next);
            }
        } else if (item instanceof KeyRow k) {
            if (direction == 0) {
                k.shortcut.change();
            }
        } else if (item instanceof BlockedRow b) {
            if (direction == 0) {
                people.unblock(b.id, b.label);
            }
        } else if (item instanceof ResetRow) {
            if (direction == 0) {
                reset();
            }
        }
    }

    /** "Varsayılana Dönün", or "Geri Alın" while it is up: the display settings and the shortcuts ({@link Defaults}). */
    private void reset() {
        long now = now();
        if (undoing(now)) {
            Defaults.Undo back = undo;
            undo = null;
            undoUntil = 0;
            Defaults.undo(back, apply, shortcuts);
            keysChanged();
            return;
        }
        Defaults.Undo taken = Defaults.reset(settings.get(), apply, shortcuts);
        if (taken == null) {
            return;
        }
        keysChanged();
        undo = taken;
        undoUntil = now + UNDO_MS;
    }

    /** The key rows read their key again at once (not within half a second) and the rows are laid out for it. */
    private void keysChanged() {
        for (Item item : items) {
            if (item instanceof KeyRow k) {
                k.shown = null;
            }
        }
        laidWidth = -1;
    }

    private void moveSelection(int direction) {
        int i = selected;
        do {
            i += direction;
        } while (i >= 0 && i < items.size() && !items.get(i).selectable());
        if (i < 0 || i >= items.size()) {
            if (selected < 0) {
                for (int j = 0; j < items.size(); j++) {
                    if (items.get(j).selectable()) {
                        selected = j;
                        break;
                    }
                }
            }
        } else {
            selected = i;
        }
        reveal();
    }

    private void reveal() {
        if (selected < 0) {
            return;
        }
        Item item = items.get(selected);
        float target = scroll.target();
        if (item.y < target + 2) {
            // The titles (and their lines) right above the row come into view with it, while the row stays in view.
            float top = item.y - 4;
            for (int j = selected - 1; j >= 0 && !items.get(j).selectable(); j--) {
                top = items.get(j).y;
            }
            target = Math.max(top, item.y + item.height - getHeight() + 4);
        } else if (item.y + item.height > target + getHeight()) {
            target = item.y + item.height - getHeight() + 4;
        }
        target = Math.max(0f, Math.min(maxScroll(), target));
        if (reducedMotion) {
            scroll.snap(target);
        } else {
            scroll.setTarget(target);
        }
    }

    @Override
    public void setFocused(boolean focused) {
        super.setFocused(focused);
        if (focused && selected < 0) {
            moveSelection(1);
        }
    }

    @Override
    public boolean keyPressed(KeyEvent event) {
        if (event.isUp()) {
            PanelInput.usedKeyboard();
            moveSelection(-1);
            return true;
        }
        if (event.isDown()) {
            PanelInput.usedKeyboard();
            moveSelection(1);
            return true;
        }
        if (selected >= 0 && (event.isLeft() || event.isRight())) {
            PanelInput.usedKeyboard();
            activate(items.get(selected), event.isLeft() ? -1 : 1);
            return true;
        }
        if (selected >= 0 && (event.isSelection() || event.isConfirmation())) {
            PanelInput.usedKeyboard();
            activate(items.get(selected), 0);
            return true;
        }
        if (event.key() == InputConstants.KEY_HOME || event.key() == InputConstants.KEY_END) {
            PanelInput.usedKeyboard();
            selected = -1;
            if (event.key() == InputConstants.KEY_HOME) {
                moveSelection(1);
            } else {
                selected = items.size();
                moveSelection(-1);
            }
            return true;
        }
        return false;
    }

    @Override
    public boolean mouseScrolled(double mouseX, double mouseY, double scrollX, double scrollY) {
        if (!isMouseOver(mouseX, mouseY) || maxScroll() <= 0f) {
            return false;
        }
        float target = Math.max(0f, Math.min(maxScroll(), scroll.target() - (float) scrollY * 24f));
        if (reducedMotion) {
            scroll.snap(target);
        } else {
            scroll.setTarget(target);
        }
        return true;
    }

    private int itemAt(double mouseY) {
        float cy = (float) mouseY - getY() + scroll.value();
        for (int i = 0; i < items.size(); i++) {
            Item item = items.get(i);
            if (item.selectable() && cy >= item.y && cy < item.y + item.height) {
                return i;
            }
        }
        return -1;
    }

    @Override
    public void onClick(MouseButtonEvent event, boolean doubleClick) {
        PanelInput.usedMouse();
        int i = itemAt(event.y());
        if (i < 0) {
            return;
        }
        selected = i;
        Item item = items.get(i);
        OverlaySettings s = settings.get();
        if (!enabled(item, s, now())) {
            return;
        }
        float right = getX() + getWidth();
        if (item instanceof Choice c) {
            c.measure();
            float start = right - c.optionWidth * c.options.length - 2;
            int option = (int) ((event.x() - start - 2) / c.optionWidth);
            if (option >= 0 && option < c.options.length && option != c.get.apply(s)) {
                choose(c, option);
            }
        } else if (item instanceof Slider sl) {
            dragging = sl;
            dragTo(sl, event.x());
        } else if (item instanceof KeyRow k) {
            if (event.x() >= right - changeWidth(k)) {
                k.shortcut.change();
            }
        } else if (item instanceof BlockedRow b) {
            // Only the button unblocks; a click on the name just chooses the row.
            if (event.x() >= right - unblockWidth()) {
                people.unblock(b.id, b.label);
            }
        } else if (item instanceof ResetRow) {
            if (onResetButton(item, event.x(), event.y())) {
                reset();
            }
        } else {
            activate(item, 0);
        }
    }

    @Override
    protected void onDrag(MouseButtonEvent event, double dragX, double dragY) {
        if (dragging != null) {
            dragTo(dragging, event.x());
        }
    }

    @Override
    public void onRelease(MouseButtonEvent event) {
        if (dragging != null) {
            Sounds.preview(dragging.cue, dragging.get.apply(settings.get()));
            dragging = null;
        }
    }

    private void dragTo(Slider sl, double mouseX) {
        float trackX = getX() + getWidth() - SLIDER_W;
        int value = Math.round((float) ((mouseX - trackX) / SLIDER_W) * OverlaySettings.MAX_VOLUME);
        int next = OverlaySettings.clampVolume(value);
        if (next != sl.get.apply(settings.get())) {
            apply.accept(x -> sl.set.apply(x, next));
        }
    }

    private static float changeWidth(KeyRow k) {
        return Fonts.small().width(k.changeLabel) + 12;
    }

    private float unblockWidth() {
        return Fonts.small().width(unblockLabel) + 12;
    }

    @Override
    protected void draw(GuiGraphicsExtractor g, int mouseX, int mouseY, long now) {
        float dt = lastFrame == 0 ? 0f : Math.min(0.05f, (now - lastFrame) / 1000f);
        lastFrame = now;
        follow();
        layout();
        scroll.step(dt);
        OverlaySettings s = settings.get();
        int x0 = getX();
        int y0 = getY();
        int w = getWidth();
        int h = getHeight();
        float right = x0 + w;
        Font ui = Fonts.ui();
        Font small = Fonts.small();
        g.enableScissor(x0 - 4, y0, x0 + w + 4, y0 + h);
        float top = scroll.value();
        for (int i = 0; i < items.size(); i++) {
            Item item = items.get(i);
            float y = y0 + item.y - top;
            if (y > y0 + h || y + item.height < y0) {
                stepHidden(item, s, dt);
                continue;
            }
            if (item instanceof Section) {
                drawSection(g, item, small, x0, right, y);
                continue;
            }
            if (item instanceof QuietLine) {
                Draw.text(g, small, item.fitted, x0, Fonts.centeredY(Fonts.Face.SMALL, y + ROW_H / 2f), Theme.ASH_400);
                continue;
            }
            boolean enabled = enabled(item, s, now);
            boolean lit = isHovered() && mouseY >= y && mouseY < y + item.height;
            boolean chosen = i == selected && keyboardFocus();
            // The reset's state shows on its button (lit, and the focus ring from the keys), never as a plate around it.
            if (!(item instanceof ResetRow) && (chosen || (lit && enabled))) {
                Draw.frame(g, Frames.ROW_HOVER, x0 - 4, y + 1, w + 8, item.height - 2, chosen ? 0xFFFFFFFF
                    : 0x99FFFFFF);
            }
            Draw.pushAlpha(enabled ? 1f : 0.45f);
            // The control sits in the middle of the whole row (words and help), as in the launcher's settings.
            float mid = y + item.height / 2f;
            if (!(item instanceof ResetRow)) {
                float labelMid = item.hintLines.isEmpty() ? mid : y + ROW_H / 2f;
                if (item instanceof BlockedRow b) {
                    Draw.text(g, ui, b.name, x0, Fonts.centeredY(Fonts.Face.UI, labelMid), Theme.BONE_100);
                } else {
                    Draw.text(g, ui, item.fitted, x0, Fonts.centeredY(Fonts.Face.UI, labelMid), Theme.BONE_100);
                }
                drawHint(g, item, small, x0, y);
            }
            if (item instanceof Toggle t) {
                drawToggle(g, t, s, right - TOGGLE_W, mid - TOGGLE_H / 2f, now, dt, chosen);
            } else if (item instanceof Slider sl) {
                drawSlider(g, sl, s, right - SLIDER_W, mid, dt, small);
            } else if (item instanceof Choice c) {
                drawChoice(g, c, s, right, mid, dt, small, mouseX, lit);
            } else if (item instanceof KeyRow k) {
                String was = k.shown;
                k.check(now);
                if (!k.shown.equals(was)) {
                    // Another key (bound in Controls): its words get the room it leaves from the next frame.
                    laidWidth = -1;
                }
                drawKey(g, k, right, mid, small, mouseX, lit);
            } else if (item instanceof BlockedRow) {
                drawUnblock(g, right, mid, small, enabled && lit && mouseX >= right - unblockWidth());
            } else if (item instanceof ResetRow) {
                boolean over = enabled && isHovered() && onResetButton(item, mouseX, mouseY);
                drawReset(g, (ResetRow) item, y, now, small, over, chosen);
            }
            Draw.popAlpha();
        }
        g.disableScissor();
        if (people != null) {
            OverlayState st = people.state();
            setNote(st == null ? null : st.personNote(System.currentTimeMillis()), now);
            drawNote(g, now);
        }
    }

    /**
     * A section's title with the hairline after it, and its quiet line under it when it has one: the secondary ink of
     * text on the panel (design.md: ash-400 on solid).
     */
    private static void drawSection(GuiGraphicsExtractor g, Item item, Font small, float x0, float right, float y) {
        float titleMid = y + SECTION_H / 2f + 2;
        Draw.text(g, small, item.label, x0, Fonts.centeredY(Fonts.Face.SMALL, titleMid), Theme.ASH_400);
        Draw.hairline(g, x0 + small.width(item.label) + 6, right, y + SECTION_H / 2f + 1.5f,
            Theme.withAlpha(0xFFFFFF, 0.07f));
        float lineMid = titleMid + HINT_LINE_H;
        for (FormattedCharSequence line : item.hintLines) {
            Draw.text(g, small, line, x0, Fonts.centeredY(Fonts.Face.SMALL, lineMid), Theme.ASH_400);
            lineMid += HINT_LINE_H;
        }
    }

    /** A row's help lines under its label: the secondary ink of text on the panel (design.md: ash-400 on solid). */
    private static void drawHint(GuiGraphicsExtractor g, Item item, Font small, float x0, float y) {
        float lineMid = y + ROW_H / 2f + HINT_LINE_H;
        for (FormattedCharSequence line : item.hintLines) {
            Draw.text(g, small, line, x0, Fonts.centeredY(Fonts.Face.SMALL, lineMid), Theme.ASH_400);
            lineMid += HINT_LINE_H;
        }
    }

    /** Rows out of view still settle their springs, so a scroll back shows the right state. */
    private void stepHidden(Item item, OverlaySettings s, float dt) {
        if (item instanceof Toggle t) {
            t.thumb.snap(t.get.test(s) ? 1f : 0f);
            t.placed = true;
        }
    }

    private void drawToggle(GuiGraphicsExtractor g, Toggle t, OverlaySettings s, float x, float y, long now,
        float dt, boolean chosen) {
        boolean on = t.get.test(s);
        float target = on ? 1f : 0f;
        if (!t.placed || reducedMotion) {
            t.thumb.snap(target);
            t.on.snap(target);
            t.placed = true;
        } else {
            t.thumb.setTarget(target);
            t.thumb.step(dt);
            t.on.animateTo(target, now, 150, Ease.OUT);
        }
        float lit = t.on.value(now);
        Draw.frame(g, Frames.TOGGLE_OFF, x, y, TOGGLE_W, TOGGLE_H);
        if (lit > 0f) {
            Draw.pushAlpha(lit);
            Draw.frame(g, Frames.TOGGLE_ON, x, y, TOGGLE_W, TOGGLE_H);
            Draw.popAlpha();
        }
        if (chosen) {
            Draw.frame(g, Frames.FOCUS_10, x, y, TOGGLE_W, TOGGLE_H);
        }
        float travel = TOGGLE_W - TOGGLE_H;
        float cx = x + TOGGLE_H / 2f + travel * t.thumb.value();
        Draw.disc(g, 8, cx, y + TOGGLE_H / 2f, Theme.mix(Theme.ASH_300, Theme.BONE_50, lit));
    }

    private void drawSlider(GuiGraphicsExtractor g, Slider sl, OverlaySettings s, float x, float mid, float dt,
        Font small) {
        int value = sl.get.apply(s);
        float target = value / (float) OverlaySettings.MAX_VOLUME;
        if (!sl.placed || reducedMotion || dragging == sl) {
            sl.shown.snap(target);
            sl.placed = true;
        } else {
            sl.shown.setTarget(target);
            sl.shown.step(dt);
        }
        float v = Math.max(0f, Math.min(1f, sl.shown.value()));
        float ty = mid - 1.5f;
        Draw.frame(g, Frames.SLIDER_TRACK, x, ty, SLIDER_W, 3);
        float fill = Math.max(3f, SLIDER_W * v);
        Draw.frame(g, Frames.SLIDER_FILL, x, ty, fill, 3);
        Draw.disc(g, 8, x + SLIDER_W * v, mid, Theme.BONE_50);
        if (value != sl.labelValue) {
            sl.labelValue = value;
            sl.labelText = Texts.percent(value);
        }
        Draw.text(g, small, sl.labelText, x - 6 - small.width(sl.labelText), Fonts.centeredY(Fonts.Face.SMALL, mid),
            Theme.ASH_300);
    }

    private void drawChoice(GuiGraphicsExtractor g, Choice c, OverlaySettings s, float right, float mid, float dt,
        Font small, int mouseX, boolean lit) {
        int chosen = c.get.apply(s);
        c.measure();
        float wellW = c.optionWidth * c.options.length + 4;
        float wx = right - wellW;
        float wy = mid - 7;
        float target = chosen * c.optionWidth;
        if (!c.placed || reducedMotion) {
            c.plate.snap(target);
            c.placed = true;
        } else {
            c.plate.setTarget(target);
            c.plate.step(dt);
        }
        Draw.frame(g, Frames.CHIP, wx, wy, wellW, 14);
        float px = wx + 2 + c.plate.value();
        Draw.frame(g, Frames.CHIP_SELECTED, px, wy, c.optionWidth, 14);
        for (int i = 0; i < c.options.length; i++) {
            float ox = wx + 2 + i * c.optionWidth;
            float overlap = Math.max(0f, Math.min(ox + c.optionWidth, px + c.optionWidth) - Math.max(ox, px))
                / c.optionWidth;
            boolean over = lit && mouseX >= ox && mouseX < ox + c.optionWidth;
            int ink = Theme.mix(over ? Theme.BONE_100 : Theme.ASH_400, Theme.BONE_50, overlap);
            Draw.text(g, small, c.options[i], ox + (c.optionWidth - c.widths[i]) / 2f,
                Fonts.centeredY(Fonts.Face.SMALL, mid), ink);
        }
    }

    private void drawKey(GuiGraphicsExtractor g, KeyRow k, float right, float mid, Font small, int mouseX,
        boolean lit) {
        float bw = changeWidth(k);
        float bx = right - bw;
        boolean over = lit && mouseX >= bx;
        Draw.frame(g, over ? Frames.CHIP_HOVER : Frames.CHIP, bx, mid - 7, bw, 14);
        Draw.text(g, small, k.changeLabel, bx + 6, Fonts.centeredY(Fonts.Face.SMALL, mid), over ? Theme.BONE_50
            : Theme.BONE_100);
        float kw = small.width(k.shown) + 6;
        float kx = bx - 6 - kw;
        if (k.bound) {
            Draw.frame(g, Frames.KEYCAP, kx, mid - 5, kw, 10);
            Draw.text(g, small, k.shown, kx + 3, Fonts.centeredY(Fonts.Face.SMALL, mid) - 0.5f, Theme.BONE_100);
        } else {
            Draw.text(g, small, k.shown, kx + 3, Fonts.centeredY(Fonts.Face.SMALL, mid), Theme.ASH_400);
        }
    }

    /** "Engeli Kaldırın": the quiet chip "Değiştirin" is, lighter under the pointer; the row's alpha says it waits. */
    private void drawUnblock(GuiGraphicsExtractor g, float right, float mid, Font small, boolean over) {
        float bw = unblockWidth();
        float bx = right - bw;
        Draw.frame(g, over ? Frames.CHIP_HOVER : Frames.CHIP, bx, mid - 7, bw, 14);
        Draw.text(g, small, unblockLabel, bx + 6, Fonts.centeredY(Fonts.Face.SMALL, mid), over ? Theme.BONE_50
            : Theme.BONE_100);
    }

    /**
     * The settings' last row, apart from the sections above by a hairline: "Varsayılana Dönün" in its middle, soft while
     * everything is at its default (the row's alpha); for a while after a reset "Varsayılanlar geri geldi." with "Geri
     * al". The button sits on whole screen pixels: half a pixel off, its thin letters ("ı", "l") drew twice as thick.
     */
    private void drawReset(GuiGraphicsExtractor g, ResetRow r, float y, long now, Font small, boolean lit,
        boolean focused) {
        Draw.hairline(g, getX(), getX() + getWidth(), y + RESET_RULE, Theme.withAlpha(0xFFFFFF, 0.07f));
        float mid = resetMid(y, r);
        boolean undoing = undoing(now);
        float[] span = resetSpan(now);
        if (undoing) {
            Draw.text(g, small, resetDone, span[2], Fonts.centeredY(Fonts.Face.SMALL, mid), Theme.ASH_300);
        }
        drawResetButton(g, undoing ? undoLabel : resetLabel, span[0], mid, span[1], small, lit || focused, focused);
    }

    /** The reset button's middle line in a row drawn at {@code y}. */
    private static float resetMid(float y, Item row) {
        return y + RESET_RULE + (row.height - RESET_RULE) / 2f;
    }

    /**
     * Where the button is now: {x, width, and the note's x while "Geri Alın" is up}, centred in the list and on whole
     * screen pixels.
     */
    private float[] resetSpan(long now) {
        Font small = Fonts.small();
        boolean undoing = undoing(now);
        float lw = small.width(undoing ? undoLabel : resetLabel) + 22;
        if (undoing) {
            float dw = small.width(resetDone);
            float sx = Draw.snap(getX() + (getWidth() - (dw + 8 + lw)) / 2f);
            return new float[] {sx + dw + 8, lw, sx};
        }
        return new float[] {Draw.snap(getX() + (getWidth() - lw) / 2f), lw, 0f};
    }

    /** The pointer is on the reset button (not just on its row). */
    private boolean onResetButton(Item row, double mouseX, double mouseY) {
        float mid = resetMid(getY() + row.y - scroll.value(), row);
        float[] span = resetSpan(now());
        return mouseX >= span[0] && mouseX < span[0] + span[1] && mouseY >= mid - 7 && mouseY < mid + 7;
    }

    private void drawResetButton(GuiGraphicsExtractor g, String label, float x, float mid, float w, Font small,
        boolean lit, boolean focused) {
        Draw.frame(g, lit ? Frames.CHIP_HOVER : Frames.CHIP, x, mid - 7, w, 14);
        Draw.icon(g, Icon.RESET, 8, x + 6, mid - 4, lit ? Theme.BONE_50 : Theme.ASH_300);
        Draw.text(g, small, label, x + 17, Fonts.centeredY(Fonts.Face.SMALL, mid), lit ? Theme.BONE_50
            : Theme.BONE_100);
        if (focused) {
            Draw.frame(g, Frames.FOCUS_14, x, mid - 7, w, 14);
        }
    }

    /**
     * How a press about someone went ("X artık engelli değil", or that it did not go), said for a moment at the list's
     * foot as the friend list says it (null: nothing to say). Its words are made only when the note changes.
     */
    private void setNote(OverlayState.PersonNote next, long now) {
        if (next == note) {
            return;
        }
        note = next;
        if (next != null) {
            Font small = Fonts.small();
            String fitted = Texts.fit(small, FriendList.noteWords(next), Math.max(40, getWidth() - 12));
            noteText = Texts.visual(fitted);
            noteWidth = small.width(fitted) + 12;
            noteError = next.error();
            noteComing = noteAlpha.value(now) < 0.5f;
            noteAlpha.animateTo(1f, now, 160, Ease.OUT);
        } else {
            noteComing = false;
            noteAlpha.animateTo(0f, now, 110, Ease.OUT);
        }
    }

    private void drawNote(GuiGraphicsExtractor g, long now) {
        float a = noteAlpha.value(now);
        if (a <= 0.01f || noteText == null) {
            return;
        }
        float rise = noteComing && !reducedMotion ? (1f - a) * 3f : 0f;
        float x = getX();
        float y = getY() + getHeight() - NOTE_H - 2 + rise;
        Draw.pushAlpha(a);
        Draw.frame(g, Frames.POPOVER, x, y, noteWidth, NOTE_H);
        Draw.text(g, Fonts.small(), noteText, x + 6, Fonts.centeredY(Fonts.Face.SMALL, y + NOTE_H / 2f),
            noteError ? Theme.FLARE_300 : Theme.BONE_100);
        Draw.popAlpha();
    }

    @Override
    protected void updateWidgetNarration(NarrationElementOutput output) {
        output.add(NarratedElementType.TITLE, getMessage());
        if (selected >= 0 && selected < items.size()) {
            Item item = items.get(selected);
            Component value = item.value(settings.get());
            // The first row under a section with a line says that line too ("Launcher'la ortak.").
            String hint = item.hint;
            if (hint == null && selected > 0 && items.get(selected - 1) instanceof Section sec) {
                hint = sec.hint;
            }
            output.add(NarratedElementType.HINT, hint == null ? Texts.tr("narration.setting", item.label, value)
                : Texts.tr("narration.setting.hint", item.label, value, hint));
            output.add(NarratedElementType.USAGE, Texts.tr("narration.settings.usage"));
        }
    }
}
