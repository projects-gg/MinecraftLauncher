package gg.projects.overlay.ui.panel;

import com.mojang.blaze3d.platform.InputConstants;
import gg.projects.overlay.compat.Compat;
import gg.projects.overlay.emoji.EmojiCatalog;
import gg.projects.overlay.motion.Ease;
import gg.projects.overlay.motion.Spring;
import gg.projects.overlay.motion.Tween;
import gg.projects.overlay.state.OverlayState;
import gg.projects.overlay.state.Presence;
import gg.projects.overlay.ui.Face;
import gg.projects.overlay.ui.Fonts;
import gg.projects.overlay.ui.LiveChip;
import gg.projects.overlay.ui.LiveTip;
import gg.projects.overlay.ui.MarkTip;
import gg.projects.overlay.ui.Marks;
import gg.projects.overlay.ui.PlayTime;
import gg.projects.overlay.ui.PresenceDot;
import gg.projects.overlay.ui.TagChip;
import gg.projects.overlay.ui.Texts;
import gg.projects.overlay.ui.Theme;
import gg.projects.overlay.ui.draw.Draw;
import gg.projects.overlay.ui.draw.Frames;
import gg.projects.overlay.ui.draw.Icon;
import gg.projects.overlay.ui.draw.MarkSprites;
import gg.projects.overlay.ui.draw.ShapeSet;
import gg.projects.overlay.voice.VoiceState;
import java.text.Collator;
import java.util.ArrayList;
import java.util.Comparator;
import java.util.List;
import java.util.Locale;
import java.util.Objects;
import java.util.function.Predicate;
import net.minecraft.client.gui.Font;
import net.minecraft.client.gui.GuiGraphicsExtractor;
import net.minecraft.client.gui.narration.NarratedElementType;
import net.minecraft.client.gui.narration.NarrationElementOutput;
import net.minecraft.client.input.KeyEvent;
import net.minecraft.client.input.MouseButtonEvent;
import net.minecraft.client.input.MouseButtonInfo;
import net.minecraft.network.chat.Component;
import net.minecraft.util.FormattedCharSequence;

/**
 * Friends, the ones in a game first, then those in the launcher, then the rest quietly: a face with the presence dot
 * (OVL-SOC, {@link PresenceDot}: bright jade in a game, the softer jade in the launcher, gold with its bar on "Rahatsız
 * etmeyin", none offline), the name and where they are, "Katılın" when the player can go to them, and a "…" at the
 * row's end.
 *
 * <p>The row opens the friend's conversation (a click, Enter; OVL-UX, the owner: "sol tık mesajı açsın"); where there is
 * none to open (chat off) it opens the friend's menu instead, as the launcher's row opens the friend's card. Their menu
 * (the launcher's person menu, FIX2-D) opens at the pointer for a right click, and under the "…" for its click, Shift+F10
 * or the menu key. The "…" shows on the row under the pointer, the row picked with the keys and the row whose menu is
 * open, as on the launcher's rows; its place is kept on every row, so nothing moves when it comes.
 *
 * <p>A friend who wears a crew tag has its chip before the name ("[GK] Ayşe", TEAM6): the name gives way, the chip
 * never does. The pointer resting on a chip, or a row with one picked with the keys, opens the tag's bubble. How a menu
 * action went is said for a moment at the list's bottom.
 *
 * <p>A friend with profile badges has the first one right of the name (BADGES-UI, {@link Marks}): the name gives way,
 * the badge never does, and it dims with an offline row. The pointer resting on it names all of them ({@link MarkTip});
 * the row's narration says them after the name.
 *
 * <p>As the launcher's list (OVL-UX2, its {@code groupFriends}): favourites lead each section and carry a small gold
 * star after the name; then, in a game, the ones the player can join; offline, the ones seen most recently; then names
 * in Turkish order.
 *
 * <p>OVL-SOC 2: "İstekler" leads the list while someone asked the player to be friends (the launcher's rows: their face,
 * "Sizi eklemek istiyor", "Kabul Edin" and the × that declines); the row's own press, Enter, a right click or Shift+F10
 * opens their two answers in the person menu. With a filter ({@link #setFilter}; the panel's "Arkadaşlarınızda arayın")
 * only the friends whose name, or real name under a nickname, has it show, at once, the requests staying; none left
 * says "Aramanıza uyan arkadaş yok.".
 */
public final class FriendList extends PanelWidget {
    private static final int ROW_H = 24;
    private static final int HEADER_H = 16;
    private static final int FACE = 16;
    private static final int JOIN_H = 14;
    /** The "…": its square, and the gap before it. */
    private static final int DOTS = 14;
    private static final int DOTS_GAP = 3;
    private static final int NOTE_H = 14;
    /** Room the star takes after a favourite's name (its gap and the 8 px sign). */
    private static final int STAR_ROOM = 11;
    private static final long DOTS_IN_MS = 120;
    private static final long DOTS_OUT_MS = 80;
    /** The name line's middle in a row. */
    private static final float NAME_MID = 8f;

    /** What a row does. */
    public interface Actions {
        /** "Katılın" on a friend. */
        void join(String friendId);

        /** SHARE-LIVE: the card on a friend's "YAYINDA" opened: asks the launcher for share {@code n}'s picture. */
        default void preview(String room, String friendId, int n) {
        }

        /** SHARE-LIVE: where the launcher's preview answers are (null: no card). */
        default VoiceState voiceState() {
            return null;
        }

        /** The row itself (a click, Enter): their conversation, or their menu under {@code dots} when none opens. */
        void primary(String friendId, PersonMenu.Anchor dots, boolean keys);

        /** Their menu: at the pointer (a right click) or under the "…" ({@code anchor}). */
        void menu(String friendId, PersonMenu.Anchor anchor, boolean keys);

        /** OVL-SOC 2: "Kabul Edin" ({@code accept}) or the × ("Reddedin") on a friend request. */
        default void answer(String requestId, String name, boolean accept) {
        }

        /** OVL-SOC 2: a request's two answers in the person menu, at the pointer or under its × ({@code anchor}). */
        default void requestMenu(String requestId, String name, PersonMenu.Anchor anchor, boolean keys) {
        }

        /** OVL-SOC2: "Arkadaş Ekleyin" ({@code crew} false) or "Ekibe Katılın" at the list's top. */
        default void add(boolean crew) {
        }

        /**
         * OVL-SOC2: the chip ({@code accept}: "Katılın", "Kabul Edin") or the × on a crew invite, a join request or a
         * request the player sent, by the row's key ({@code invite:<crew>}, {@code ask:<crew>:<id>}, {@code out:<id>}).
         */
        default void answerRow(String key, boolean accept) {
        }
    }

    /** What a row is (OVL-SOC2 adds the crews' rows, the sent requests and the top's pills). */
    private enum Kind { FRIEND, REQUEST, INVITE, ASK, OUTGOING, ADD }

    private static final class Row {
        String id;
        boolean header;
        FormattedCharSequence title;
        FormattedCharSequence name;
        FormattedCharSequence where;
        /** No place line (it would only say the section's title again): the name sits in the row's middle. */
        boolean lone;
        boolean online;
        boolean inGame;
        /** Their presence dot on the face's corner (OVL-SOC). */
        Presence presence = Presence.OFFLINE;
        boolean joinable;
        /** Their face: the launcher's player head with their first letter (OVL-UX2). */
        Face face;
        /** One of the player's favourites: the star after the name (OVL-UX2). */
        boolean fav;
        /** SHARE-LIVE: they share their screen in a voice room: "YAYINDA" after the name (and its badge, star). */
        boolean live;
        float nameW;
        float y;
        float joinWidth;
        Component narration;
        /** Their conversation can be opened (the row's own press opens it). */
        boolean message;
        /** TEAM6: the tag they wear, or null. */
        TagChip chip;
        /** BADGES-UI: their profile badges the catalogue knows, the most important (the one drawn) first. */
        List<OverlayState.MarkDef> marks = List.of();
        /** OVL-SOC 2: a friend request ("Kabul Edin" and the ×), not a friend. */
        boolean request;
        /** The person's name as the list knows it (a request's answer names them). */
        String person = "";
        /** OVL-SOC2: what the row is, its chip's words ("Kabul Edin", "Katılın"; none on a sent request). */
        Kind kind = Kind.FRIEND;
        FormattedCharSequence chipText;
        /** OVL-SOC2: a top pill ("Arkadaş Ekleyin", "Ekibe Katılın"): where it starts, how wide, its sign. */
        float pillX;
        float pillW;
        Icon icon;
        /**
         * CREW-PLUS: when their game session began (Unix ms; 0: none shown), the line's words without how long, the
         * room for them, and the play time the line was last laid out with ({@link PlayTime#bucket}).
         */
        long since;
        String whereText = "";
        int whereRoom;
        long playedBucket = -1;
        /** CREW-PLUS: how long, after the clock ("25 dk"), and where the place's words end; null: none. */
        String played;
        float placeW;
    }

    /** CREW-PLUS: the clock before a friend's play time, and its room on each side. */
    private static final int PLAYED_ICON = 8;
    private static final int PLAYED_GAP = 4;

    private final Actions actions;
    /** The state the list was last laid out from (a request's answer on its way, OVL-SOC 2). */
    private OverlayState state;
    private final BadgeBubble bubble = new BadgeBubble();
    private final MarkTip markTip = new MarkTip();
    // SHARE-LIVE: "YAYINDA" and the card the pointer opens on it.
    private final LiveChip liveChip = new LiveChip();
    private final LiveTip liveTip = new LiveTip();
    private final List<Row> rows = new ArrayList<>();
    private FormattedCharSequence joinLine = FormattedCharSequence.EMPTY;
    private FormattedCharSequence emptyLine = FormattedCharSequence.EMPTY;
    private float emptyWidth;
    private int badgeRevision = -1;
    private final Spring scroll = Spring.snappy(0f);
    private int revision = -1;
    private int laidOutWidth = -1;
    private float contentHeight;
    private String selected;
    private boolean reducedMotion;
    private long lastFrame;
    private String joinLabel = "";
    private String emptyText = "";
    // OVL-SOC 2: "Kabul Edin" on a request, and the filter (folded; empty: everyone).
    private FormattedCharSequence acceptLine = FormattedCharSequence.EMPTY;
    private float acceptWidth;
    private String filter = "";
    private boolean filterChanged;
    /** The filter found no friend (requests may still show above its line). */
    private boolean noMatch;
    /** OVL-SOC2: no friend yet (the top's pills and requests may show above its line). */
    private boolean noFriends;
    /** OVL-SOC2: the top's pills. */
    private static final int PILL_H = 16;
    private static final int PILL_PAD = 6;
    private static final int PILL_SIGN = 8;
    // The "…": on which row it shows, the one it is leaving, and the row whose menu is open.
    private String dotsRow;
    private String dotsLeaving;
    private final Tween dotsIn = new Tween(0f);
    private final Tween dotsOut = new Tween(0f);
    private String menuFor;
    // The menu came from the "…" (it looks pressed then); from a right click it only stays on its row.
    private boolean menuFromDots;
    // The note at the bottom (how a menu action went).
    private OverlayState.PersonNote note;
    private FormattedCharSequence noteText;
    private float noteWidth;
    private boolean noteError;
    private boolean noteComing;
    private final Tween noteAlpha = new Tween(0f);

    public FriendList(Actions actions) {
        super(0, 0, 100, 100, Texts.tr("friends"));
        this.actions = actions;
    }

    public void setReducedMotion(boolean value) {
        reducedMotion = value;
        bubble.setReducedMotion(value);
    }

    /**
     * OVL-SOC 2: only the friends whose name (or real name under a nickname) has {@code query} show (folded as the
     * launcher's search: no case, no Turkish marks); empty shows everyone.
     */
    public void setFilter(String query) {
        String next = query == null ? "" : EmojiCatalog.fold(query.trim());
        if (!next.equals(filter)) {
            filter = next;
            filterChanged = true;
            scroll.snap(0f);
        }
    }

    /** Closes the tag's bubble and a badge's tooltip (the panel shows another page). */
    public void dismissBubble() {
        bubble.dismiss(now());
        markTip.track(null, null, 0f, 0f, now());
    }

    /** Esc: closes the tag's bubble if one is open; whether it was. */
    public boolean closeBubble() {
        return bubble.close(now());
    }

    /** The menu closed. */
    public void setMenuFor(String friendId) {
        setMenuFor(friendId, false);
    }

    /**
     * The friend whose menu is open (their row stays lit and keeps its "…"), or null; {@code fromDots}: it opened under
     * the "…" (a click on it, or the keys), which then looks pressed.
     */
    public void setMenuFor(String friendId, boolean fromDots) {
        menuFromDots = friendId != null && fromDots;
        if (!Objects.equals(menuFor, friendId)) {
            menuFor = friendId;
            if (friendId != null) {
                bubble.dismiss(now());
            }
        }
    }

    /**
     * Lays the list out again when the friends changed.
     *
     * @param canJoin whether "Katılın" makes sense for a friend now (not already on their server, connected)
     */
    public void refresh(OverlayState state, Predicate<OverlayState.Friend> canJoin) {
        if (state.revision() == revision && getWidth() == laidOutWidth && state.badgeRevision() == badgeRevision
            && !filterChanged) {
            return;
        }
        filterChanged = false;
        revision = state.revision();
        badgeRevision = state.badgeRevision();
        this.state = state;
        laidOutWidth = getWidth();
        Font small = Fonts.small();
        joinLabel = Texts.str("friend.join");
        joinLine = Texts.visual(joinLabel);
        // Not signed in (or the launcher not there yet), the panel's card above says why: the list says nothing more
        // (BETA-13's smoke: "Arkadaşlar için launcher'da giriş yapın." centred under the card's own sentence).
        emptyText = state.signedIn() ? Texts.str("friends.empty") : "";
        emptyLine = Texts.visual(emptyText);
        emptyWidth = small.width(emptyText);
        float joinWidth = small.width(joinLabel) + 14;
        String acceptLabel = Texts.str("friend.accept");
        acceptLine = Texts.visual(acceptLabel);
        acceptWidth = small.width(acceptLabel) + 14;
        rows.clear();
        float y = addRow(state, 0f);
        y = requests(state, y);
        List<OverlayState.Friend> game = new ArrayList<>();
        List<OverlayState.Friend> launcher = new ArrayList<>();
        List<OverlayState.Friend> offline = new ArrayList<>();
        int all = state.friends().size();
        for (OverlayState.Friend f : state.friends()) {
            if (!matches(state, f)) {
                continue;
            }
            if (f.inGame()) {
                game.add(f);
            } else if (f.online()) {
                launcher.add(f);
            } else {
                offline.add(f);
            }
        }
        noMatch = !filter.isEmpty() && all > 0 && game.isEmpty() && launcher.isEmpty() && offline.isEmpty();
        if (noMatch) {
            // The filter found nobody: the list says so where the friends would be.
            emptyText = Texts.str("friends.no_match");
            emptyLine = Texts.visual(emptyText);
            emptyWidth = small.width(emptyText);
        }
        y = section(state, y, "friends.in_game", game, canJoin, joinWidth);
        y = section(state, y, "friends.online", launcher, canJoin, joinWidth);
        y = section(state, y, "friends.offline", offline, canJoin, joinWidth);
        // OVL-SOC2: no friend yet, under the top's pills and the requests: the list says so where they would be.
        noFriends = state.signedIn() && all == 0;
        y = outgoing(state, y);
        contentHeight = y;
        if (selected != null && rows.stream().noneMatch(r -> !r.header && r.id.equals(selected))) {
            selected = null;
        }
        scroll.snap(Math.max(0f, Math.min(maxScroll(), scroll.target())));
    }

    /** The filter lets {@code f} show: their name, or their real name under a nickname, has it. */
    private boolean matches(OverlayState state, OverlayState.Friend f) {
        if (filter.isEmpty()) {
            return true;
        }
        String real = state.realName(f.id());
        return EmojiCatalog.fold(f.name()).contains(filter)
            || real != null && EmojiCatalog.fold(real).contains(filter);
    }

    /**
     * OVL-SOC2: the list's top: "Arkadaş Ekleyin" and, with crews, "Ekibe Katılın", two quiet pills on one line (each its own
     * stop for the keys).
     */
    private float addRow(OverlayState state, float y) {
        if (!state.people5()) {
            return y;
        }
        Font ui = Fonts.ui();
        float x = 0f;
        for (boolean crew : state.crews2() ? new boolean[] {false, true} : new boolean[] {false}) {
            String label = Texts.str(crew ? "friends.join_crew" : "friends.add");
            Row row = new Row();
            row.kind = Kind.ADD;
            row.id = crew ? "add:crew" : "add:friend";
            row.icon = crew ? Icon.CREW : Icon.USER_PLUS;
            row.online = true;
            int room = Math.max(24, (getWidth() - 4) / 2 - PILL_PAD * 2 - PILL_SIGN - 3);
            String fitted = Texts.fit(ui, label, room);
            row.name = Texts.visual(fitted);
            row.nameW = ui.width(fitted);
            row.pillX = x;
            row.pillW = PILL_PAD + PILL_SIGN + 3 + row.nameW + PILL_PAD;
            row.y = y;
            row.narration = Component.literal(label);
            rows.add(row);
            x += row.pillW + 4;
        }
        return y + PILL_H + 8;
    }

    /** OVL-SOC2: the sent requests that wait ("Gönderilenler"), after everyone: the face, the name and the ×. */
    private float outgoing(OverlayState state, float y) {
        List<OverlayState.Request> sent = state.people5() ? state.outgoing() : List.of();
        if (sent.isEmpty()) {
            return y;
        }
        Row header = new Row();
        header.header = true;
        header.title = Texts.visual(Texts.str("friends.outgoing", sent.size()));
        header.y = y;
        rows.add(header);
        y += HEADER_H;
        Font strong = Fonts.strong();
        Font small = Fonts.small();
        int nameRoom = getWidth() - FACE - 8 - 6 - DOTS - DOTS_GAP;
        String waiting = Texts.str("friend.request_waiting");
        for (OverlayState.Request r : sent) {
            Row row = new Row();
            row.kind = Kind.OUTGOING;
            row.id = "out:" + r.id();
            row.request = true;
            row.person = r.name();
            String name = Texts.fit(strong, r.name().isEmpty() ? Texts.str("toast.someone") : r.name(), nameRoom);
            row.name = Texts.visual(name);
            row.nameW = strong.width(name);
            row.where = Texts.visual(Texts.fit(small, waiting, nameRoom));
            row.online = false;
            row.face = Face.of(r.name(), r.id());
            row.joinWidth = 0;
            row.y = y;
            row.narration = Texts.tr("narration.outgoing", name);
            rows.add(row);
            y += ROW_H;
        }
        return y + 4;
    }

    /**
     * OVL-SOC 2: "İstekler" and its rows, before everyone (the launcher's order); OVL-SOC2: crew invites and join
     * requests too, everything that waits for the player's answer in one place.
     */
    private float requests(OverlayState state, float y) {
        List<OverlayState.Request> asked = state.people4() ? state.requests() : List.of();
        List<OverlayState.Invite> invites = state.crews2() ? state.invites() : List.of();
        List<OverlayState.Ask> asks = state.crews2() ? state.asks() : List.of();
        int count = asked.size() + invites.size() + asks.size();
        if (count == 0) {
            return y;
        }
        Row header = new Row();
        header.header = true;
        header.title = Texts.visual(Texts.str("friends.requests", count));
        header.y = y;
        rows.add(header);
        y += HEADER_H;
        Font strong = Fonts.strong();
        Font small = Fonts.small();
        // "Kabul Edin" and the × keep their places on every request row.
        int nameRoom = getWidth() - FACE - 8 - (int) acceptWidth - 6 - DOTS - DOTS_GAP;
        String wants = Texts.str("friend.wants_to_add");
        for (OverlayState.Request r : asked) {
            Row row = new Row();
            row.id = r.id();
            row.request = true;
            row.person = r.name();
            String name = Texts.fit(strong, r.name().isEmpty() ? Texts.str("toast.someone") : r.name(), nameRoom);
            row.name = Texts.visual(name);
            row.nameW = strong.width(name);
            row.where = Texts.visual(Texts.fit(small, wants, nameRoom));
            row.online = true;
            row.face = Face.of(r.name(), r.id());
            row.joinWidth = acceptWidth;
            row.kind = Kind.REQUEST;
            row.chipText = acceptLine;
            row.y = y;
            row.narration = Texts.tr("narration.request", name);
            rows.add(row);
            y += ROW_H;
        }
        // OVL-SOC2: an invite to a crew: who invited, "Sizi Gece Kuşları ekibine davet etti", "Katılın" and the ×.
        String joinWord = Texts.str("friend.crew_join");
        float joinW = small.width(joinWord) + 14;
        for (OverlayState.Invite i : invites) {
            Row row = new Row();
            row.kind = Kind.INVITE;
            row.id = "invite:" + i.crew();
            row.request = true;
            row.person = i.name();
            int room = getWidth() - FACE - 8 - (int) joinW - 6 - DOTS - DOTS_GAP;
            String from = i.from().isEmpty() ? Texts.str("toast.someone") : i.from();
            String name = Texts.fit(strong, from, room);
            row.name = Texts.visual(name);
            row.nameW = strong.width(name);
            row.where = Texts.visual(Texts.fit(small, Texts.str("friend.crew_invite", i.name()), room));
            row.online = true;
            row.face = Face.of(from, i.by());
            row.joinWidth = joinW;
            row.chipText = Texts.visual(joinWord);
            row.y = y;
            row.narration = Texts.tr("narration.crew_invite", from, i.name());
            rows.add(row);
            y += ROW_H;
        }
        // OVL-SOC2: someone asks to join one of the player's crews: their face, "Gece Kuşları ekibine katılmak
        // istiyor", "Kabul Edin" and the ×.
        for (OverlayState.Ask a : asks) {
            Row row = new Row();
            row.kind = Kind.ASK;
            row.id = "ask:" + a.crew() + ":" + a.id();
            row.request = true;
            row.person = a.name();
            String name = Texts.fit(strong, a.name().isEmpty() ? Texts.str("toast.someone") : a.name(), nameRoom);
            row.name = Texts.visual(name);
            row.nameW = strong.width(name);
            row.where = Texts.visual(Texts.fit(small, Texts.str("friend.crew_ask", a.crewName()), nameRoom));
            row.online = true;
            row.face = Face.of(a.name(), a.id());
            row.joinWidth = acceptWidth;
            row.chipText = acceptLine;
            row.y = y;
            row.narration = Texts.tr("narration.crew_ask", name, a.crewName());
            rows.add(row);
            y += ROW_H;
        }
        return y + 4;
    }

    /**
     * CREW-PLUS: a row's line with how long they have been playing, as the launcher's: the place, a small clock, "25 dk"
     * (the clock says "for", where a bare time could read as "ago"). Laid out again only when that changes (each five
     * minutes under an hour, then each hour; drawn only while the panel is open), the place fitted first so the time
     * always shows.
     */
    private static void layoutPlayed(Row row, Font small) {
        long bucket = row.since > 0 ? PlayTime.bucket(row.since, System.currentTimeMillis()) : -1;
        if (bucket == row.playedBucket) {
            return;
        }
        row.playedBucket = bucket;
        row.played = PlayTime.text(bucket);
        int tail = row.played == null ? 0 : PLAYED_GAP + PLAYED_ICON + 2 + small.width(row.played);
        String place = Texts.fit(small, row.whereText, Math.max(0, row.whereRoom - tail));
        row.where = Texts.visual(place);
        row.placeW = small.width(place);
    }

    /** An answer row whose answer is on its way: its chip and × wait. */
    private boolean waiting(Row row) {
        if (state == null) {
            return false;
        }
        return switch (row.kind) {
            case REQUEST -> state.answering(row.id);
            case INVITE -> state.pressing("crew-answer", row.id.substring("invite:".length()));
            case ASK -> state.pressing("crew-ask", row.id.substring("ask:".length()));
            case OUTGOING -> state.pressing("cancel-request", row.id.substring("out:".length()));
            default -> false;
        };
    }

    private float section(OverlayState state, float y, String titleKey, List<OverlayState.Friend> friends,
        Predicate<OverlayState.Friend> canJoin, float joinWidth) {
        if (friends.isEmpty()) {
            return y;
        }
        Row header = new Row();
        header.header = true;
        header.title = Texts.visual(Texts.str(titleKey, friends.size()));
        header.y = y;
        rows.add(header);
        y += HEADER_H;
        Font strong = Fonts.strong();
        Font small = Fonts.small();
        // The "…" keeps its place on every row (OVL-UX): names and places end before it and "Katılın".
        int nameRoom = getWidth() - FACE - 8 - (int) joinWidth - 6 - DOTS - DOTS_GAP;
        friends.sort(order(titleKey, canJoin));
        for (OverlayState.Friend f : friends) {
            Row row = new Row();
            row.id = f.id();
            row.person = f.name();
            OverlayState.Badge badge = state.badge(f.badge());
            row.chip = TagChip.of(badge, TagChip.ROW);
            row.fav = f.fav();
            row.marks = state.marks(f.marks());
            row.live = state.live(f.id());
            String name = Texts.fit(strong, f.name().isEmpty() ? Texts.str("toast.someone") : f.name(),
                Math.round(nameRoom - TagChip.room(row.chip) - Marks.room(row.marks) - (row.fav ? STAR_ROOM : 0)
                    - liveChip.room(row.live)));
            row.name = Texts.visual(name);
            row.nameW = strong.width(name);
            row.online = f.online();
            row.inGame = f.inGame();
            row.presence = f.presence();
            row.joinable = f.joinable() && canJoin.test(f);
            row.message = state.dm(f.id()) != null;
            String where = Texts.str("friend.where." + whereKey(f.where()));
            if (f.where().equals("server") && f.host() != null && !state.streamer()) {
                // Streamer mode (SOC-NEXT §3.4): "Başka sunucuda", the address never on screen.
                where = Texts.str("friend.where.server_at", f.host());
            } else if (!f.online() && f.seen() != null) {
                // OVL-UX2: as the launcher's list, when they were last seen rather than the section's word again.
                where = Texts.str("friend.seen." + f.seen());
            }
            OverlayState.WorldMark world = state.world(f.id());
            if (world != null) {
                // They invited the player to their open world (H13): "Dünyasında · 2/8" (the host counts).
                where = Texts.str("friend.where.world", (world.guests() + 1) + "/" + (world.max() + 1));
            }
            // A line says only what its section's title does not: "Oyunda" under "Oyunda", "Çevrimdışı" under
            // "Çevrimdışı" would be the title again, so the name stands alone in the middle of its row.
            row.lone = world == null && (f.where().equals("game") && f.inGame()
                || f.where().equals("offline") && !f.online() && f.seen() == null);
            row.where = Texts.visual(row.lone ? "" : Texts.fit(small, where, nameRoom));
            // CREW-PLUS: a line with a place says how long they have been playing too (a lone row stays lone: its name
            // never moves when the time comes).
            row.since = !row.lone && world == null && f.inGame() ? f.since() : 0;
            row.whereText = where;
            row.whereRoom = nameRoom;
            String played = row.since > 0 ? PlayTime.spoken(row.since, System.currentTimeMillis()) : null;
            if (played != null) {
                where = where + ", " + played;
            }
            row.face = Face.of(f.name(), f.id());
            row.joinWidth = joinWidth;
            row.y = y;
            // "Ayşe, Projects yöneticisi, etiket GK, Projects'te": the badge and the chip are drawn, the row says every
            // badge and the tag (and the star: "Favori").
            String marked = Marks.spoken(name, row.marks, Texts.current());
            String said = badge == null ? marked : Texts.str("row.badge", marked, badge.tag());
            if (row.fav) {
                said += ", " + Texts.str("people.list.star");
            }
            if (row.live) {
                said += ", " + Texts.str("share.live");
            }
            // The gold dot's meaning is said too (never colour alone).
            String heard = PresenceDot.spoken(row.presence);
            row.narration = Texts.tr("narration.friend", said, heard == null ? where : where + ", " + heard);
            rows.add(row);
            y += ROW_H;
        }
        return y + 4;
    }

    /** Turkish order for names, as the launcher's list sorts them. */
    private static final Collator NAMES = Collator.getInstance(Locale.forLanguageTag("tr"));

    /** The launcher's order inside a section ({@code groupFriends}): favourites first, then as the section wants. */
    private static Comparator<OverlayState.Friend> order(String section, Predicate<OverlayState.Friend> canJoin) {
        Comparator<OverlayState.Friend> favorites = Comparator.comparing(f -> !f.fav());
        Comparator<OverlayState.Friend> names = (a, b) -> NAMES.compare(a.name(), b.name());
        return switch (section) {
            case "friends.in_game" -> favorites.thenComparing(f -> !(f.joinable() && canJoin.test(f))).thenComparing(
                names);
            case "friends.offline" -> favorites.thenComparingInt(FriendList::seenOrder).thenComparing(names);
            default -> favorites.thenComparing(names);
        };
    }

    /** Seen most recently first; never seen (or not shared) last. */
    private static int seenOrder(OverlayState.Friend f) {
        if (f.seen() == null) {
            return 9;
        }
        return switch (f.seen()) {
            case "today" -> 0;
            case "yesterday" -> 1;
            case "week" -> 2;
            default -> 3;
        };
    }

    private static String whereKey(String where) {
        return switch (where) {
            case "projects", "launcher", "single", "server", "game", "offline" -> where;
            default -> "game";
        };
    }

    private float maxScroll() {
        return Math.max(0f, contentHeight - getHeight());
    }

    private int selectedIndex() {
        for (int i = 0; i < rows.size(); i++) {
            if (!rows.get(i).header && rows.get(i).id.equals(selected)) {
                return i;
            }
        }
        return -1;
    }

    private void move(int direction) {
        int i = selectedIndex();
        int next = i;
        do {
            next += direction;
        } while (next >= 0 && next < rows.size() && rows.get(next).header);
        if (next < 0 || next >= rows.size()) {
            if (i < 0) {
                for (Row r : rows) {
                    if (!r.header) {
                        selected = r.id;
                        reveal(r);
                        return;
                    }
                }
            }
            return;
        }
        selected = rows.get(next).id;
        reveal(rows.get(next));
    }

    private void reveal(Row row) {
        float target = scroll.target();
        if (row.y < target) {
            target = row.y - HEADER_H;
        } else if (row.y + ROW_H > target + getHeight()) {
            target = row.y + ROW_H - getHeight();
        }
        target = Math.max(0f, Math.min(maxScroll(), target));
        if (reducedMotion) {
            scroll.snap(target);
        } else {
            scroll.setTarget(target);
        }
    }

    /** The "…" of a row on screen (scrolled), as a menu's anchor. */
    /** The "…" across its row's height: a menu opened from it stands under the row, clear of its frame and focus ring. */
    private PersonMenu.Anchor dotsAnchor(Row row) {
        float y = getY() + row.y - scroll.value();
        return new PersonMenu.Anchor(dotsX(), y + 1, DOTS, ROW_H - 2, false);
    }

    private float dotsX() {
        return getX() + getWidth() - DOTS;
    }

    private float joinX(Row row) {
        return dotsX() - DOTS_GAP - row.joinWidth;
    }

    /** The "…" of {@code friendId}'s row as a menu's anchor (the scenario driver opens it as a click would), or null. */
    public PersonMenu.Anchor dotsOf(String friendId) {
        for (Row row : rows) {
            if (!row.header && row.id.equals(friendId)) {
                return dotsAnchor(row);
            }
        }
        return null;
    }

    /** The middle of a friend's row on screen (the scenario driver points at it), or null. */
    public float[] rowCenter(String friendId) {
        for (Row row : rows) {
            if (!row.header && row.id.equals(friendId)) {
                float y = getY() + row.y - scroll.value();
                return new float[] {getX() + FACE + 8 + 30, y + ROW_H / 2f};
            }
        }
        return null;
    }

    /** SHARE-LIVE: the middle of a friend's "YAYINDA" (the scenario driver points at it), or null without one. */
    public float[] liveChipCenter(String friendId) {
        for (Row row : rows) {
            if (!row.header && row.live && row.id.equals(friendId)) {
                float y = getY() + row.y - scroll.value();
                float x = liveX(row, getX() + FACE + 8 + TagChip.room(row.chip));
                return new float[] {x + liveChip.width() / 2f, y + (row.lone ? ROW_H / 2f : NAME_MID)};
            }
        }
        return null;
    }

    /** The keyboard's pick on the first friend the filter left (Enter or ↓ from it, OVL-SOC 2), else the first row. */
    public void selectFirst() {
        for (Row row : rows) {
            if (!row.header && !row.request && row.kind == Kind.FRIEND) {
                selected = row.id;
                reveal(row);
                return;
            }
        }
        selected = null;
        move(1);
    }

    /** Puts the keyboard's pick on a friend's row (the scenario driver uses it). */
    public void select(String friendId) {
        for (Row row : rows) {
            if (!row.header && row.id.equals(friendId)) {
                selected = row.id;
                reveal(row);
                return;
            }
        }
    }

    @Override
    public boolean keyPressed(KeyEvent event) {
        if (event.isUp()) {
            PanelInput.usedKeyboard();
            move(-1);
            return true;
        }
        if (event.isDown()) {
            PanelInput.usedKeyboard();
            move(1);
            return true;
        }
        int i = selectedIndex();
        Row row = i < 0 ? null : rows.get(i);
        if (row != null && row.kind == Kind.ADD && (event.isSelection() || event.isConfirmation())) {
            // OVL-SOC2: the top's pills.
            PanelInput.usedKeyboard();
            actions.add(row.id.equals("add:crew"));
            return true;
        }
        if (row != null && row.kind == Kind.ADD) {
            return false;
        }
        if (row != null && row.request && (event.isSelection() || event.isConfirmation()
            || event.key() == Compat.KEY_MENU || (event.key() == InputConstants.KEY_F10 && event.hasShiftDown()))) {
            // A request: its two answers under its ×, "Kabul Edin" lit.
            PanelInput.usedKeyboard();
            actions.requestMenu(row.id, row.person, dotsAnchor(row), true);
            return true;
        }
        if (row != null && (event.key() == Compat.KEY_MENU || (event.key() == InputConstants.KEY_F10
            && event.hasShiftDown()))) {
            // Shift+F10 or the menu key: the row's menu, its first row lit.
            PanelInput.usedKeyboard();
            actions.menu(row.id, dotsAnchor(row), true);
            return true;
        }
        if (row != null && (event.isSelection() || event.isConfirmation())) {
            PanelInput.usedKeyboard();
            actions.primary(row.id, dotsAnchor(row), true);
            return true;
        }
        if (event.key() == InputConstants.KEY_HOME || event.key() == InputConstants.KEY_END) {
            PanelInput.usedKeyboard();
            selected = null;
            move(event.key() == InputConstants.KEY_HOME ? 1 : -1);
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

    /** A right click opens a row's menu too. */
    @Override
    protected boolean isValidClickButton(MouseButtonInfo info) {
        return info.button() == InputConstants.MOUSE_BUTTON_LEFT || info.button() == InputConstants.MOUSE_BUTTON_RIGHT;
    }

    @Override
    public void onClick(MouseButtonEvent event, boolean doubleClick) {
        PanelInput.usedMouse();
        float cy = (float) event.y() - getY() + scroll.value();
        for (Row row : rows) {
            if (row.header || cy < row.y || cy >= row.y + ROW_H) {
                continue;
            }
            if (row.kind == Kind.ADD) {
                // OVL-SOC2: a top pill (both share the line).
                float px = (float) event.x() - getX();
                if (px >= row.pillX && px < row.pillX + row.pillW && !doubleClick
                    && event.button() == InputConstants.MOUSE_BUTTON_LEFT) {
                    selected = row.id;
                    actions.add(row.id.equals("add:crew"));
                    return;
                }
                continue;
            }
            selected = row.id;
            if (row.request) {
                if (doubleClick || waiting(row)) {
                    // A double click answers once; an answer on its way takes no second one.
                    return;
                }
                boolean friendRequest = row.kind == Kind.REQUEST;
                if (event.button() == InputConstants.MOUSE_BUTTON_RIGHT) {
                    actions.requestMenu(row.id, row.person, PersonMenu.Anchor.at(event.x(), event.y()), false);
                } else if (event.x() >= dotsX() - 1) {
                    if (friendRequest) {
                        actions.answer(row.id, row.person, false);
                    } else {
                        actions.answerRow(row.id, false);
                    }
                } else if (row.joinWidth > 0 && event.x() >= joinX(row)) {
                    if (friendRequest) {
                        actions.answer(row.id, row.person, true);
                    } else {
                        actions.answerRow(row.id, true);
                    }
                } else if (!doubleClick) {
                    actions.requestMenu(row.id, row.person, dotsAnchor(row), false);
                }
                return;
            }
            if (event.button() == InputConstants.MOUSE_BUTTON_RIGHT) {
                actions.menu(row.id, PersonMenu.Anchor.at(event.x(), event.y()), false);
            } else if (event.x() >= dotsX() - 1) {
                actions.menu(row.id, dotsAnchor(row), false);
            } else if (row.joinable && event.x() >= joinX(row)) {
                actions.join(row.id);
            } else if (!doubleClick) {
                actions.primary(row.id, dotsAnchor(row), false);
            }
            return;
        }
    }

    /** A person note's words: its own line, or {@code people.note.<key>} with the name and what else it names. */
    static String noteWords(OverlayState.PersonNote note) {
        if (note.text() != null) {
            return note.text();
        }
        if (note.name().isEmpty() && note.key().equals("invite_queued")) {
            return Texts.str("people.note.invited");
        }
        return Texts.str("people.note." + note.key(), note.name(), note.detail());
    }

    /** How a friend menu action went, said under the list for a moment (null: nothing to say). */
    public void setNote(OverlayState.PersonNote next, long now) {
        if (next == note) {
            return;
        }
        note = next;
        if (next != null) {
            String words = noteWords(next);
            Font small = Fonts.small();
            String fitted = Texts.fit(small, words, Math.max(40, getWidth() - 12));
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

    @Override
    protected void draw(GuiGraphicsExtractor g, int mouseX, int mouseY, long now) {
        float dt = lastFrame == 0 ? 0f : Math.min(0.05f, (now - lastFrame) / 1000f);
        lastFrame = now;
        scroll.step(dt);
        int x0 = getX();
        int y0 = getY();
        int w = getWidth();
        int h = getHeight();
        Font strong = Fonts.strong();
        Font small = Fonts.small();
        if (rows.isEmpty()) {
            if (!emptyText.isEmpty()) {
                Draw.text(g, small, emptyLine, x0 + (w - emptyWidth) / 2f,
                    Fonts.centeredY(Fonts.Face.SMALL, y0 + h / 2f), Theme.ASH_400);
            }
            bubble.track(null, false, now);
            markTip.track(null, null, 0f, 0f, now);
            liveTip.track(actions.voiceState(), null, null, null, null, null, 0, null, 0L, 0f, 0f, 0f, now,
                actions::preview);
            drawNote(g, now);
            return;
        }
        float top = scroll.value();
        trackBubble(mouseX, mouseY, top, now);
        trackDots(mouseX, mouseY, top, now);
        trackMarks(mouseX, mouseY, top, now);
        trackLive(mouseX, mouseY, top, now);
        float dotsX = dotsX();
        g.enableScissor(x0 - 2, y0, x0 + w + 2, y0 + h);
        for (Row row : rows) {
            float y = y0 + row.y - top;
            if (y > y0 + h || y + ROW_H < y0) {
                continue;
            }
            if (row.header) {
                Draw.text(g, small, row.title, x0 + 1, Fonts.centeredY(Fonts.Face.SMALL, y + HEADER_H / 2f + 1),
                    Theme.ASH_400);
                continue;
            }
            if (row.kind == Kind.ADD) {
                drawPill(g, row, x0, y, mouseX, mouseY);
                continue;
            }
            boolean lit = isHovered() && mouseY >= y && mouseY < y + ROW_H && menuFor == null;
            boolean chosen = row.id.equals(selected) && keyboardFocus();
            boolean open = row.id.equals(menuFor);
            // Behind a dialog about this friend (a report, a question): the quiet plate says whom it is about, never
            // the gold ring (BETA-FB: one gold, and the keys are the dialog's).
            boolean about = PanelInput.behind() && row.id.equals(selected);
            if (lit || chosen || open || about) {
                Draw.frame(g, Frames.ROW_HOVER, x0 - 2, y + 1, w + 4, ROW_H - 2, 0x99FFFFFF);
            }
            if (chosen && !open) {
                // While its menu is open the focus is in the menu: the row keeps only its fill.
                Draw.frame(g, Frames.FOCUS_ROW, x0 - 2, y + 1, w + 4, ROW_H - 2);
            }
            float cx = x0 + FACE / 2f + 1;
            float cy = y + ROW_H / 2f;
            Draw.pushAlpha(row.online ? 1f : 0.55f);
            row.face.draw(g, FACE, cx, cy);
            Draw.popAlpha();
            // Every state a filled disc (docs/design.md, Friends; the owner, 3 Nov: "çember yerine daire").
            if (!row.request) {
                PresenceDot.onFace(g, row.presence, cx + 6, cy + 6, Theme.OBSIDIAN_900);
            }
            float tx = x0 + FACE + 8;
            // A name without a place line sits in the middle of its row (the face's middle).
            float nameMid = row.lone ? ROW_H / 2f : NAME_MID;
            if (row.chip != null) {
                // An offline friend's chip rests quieter, as their name does.
                Draw.pushAlpha(row.online ? 1f : 0.7f);
                row.chip.draw(g, tx, y + nameMid);
                Draw.popAlpha();
            }
            float nameX = tx + TagChip.room(row.chip);
            Draw.text(g, strong, row.name, nameX, Fonts.centeredY(Fonts.Face.STRONG, y + nameMid),
                row.online ? Theme.BONE_100 : Theme.ASH_400);
            if (!row.marks.isEmpty()) {
                // Their first badge right of the name, dimmer offline as the name is (the launcher's 70 %).
                Draw.pushAlpha(row.online ? 1f : 0.7f);
                Marks.draw(g, row.marks, nameX + row.nameW, y + nameMid);
                Draw.popAlpha();
            }
            if (row.fav) {
                // The launcher's star after a favourite's name (and its badge): small, filled, gold (dimmer offline, as
                // the name).
                Draw.pushAlpha(row.online ? 1f : 0.7f);
                Draw.icon(g, Icon.STAR_FILL, 8, Draw.snap(nameX + row.nameW + Marks.room(row.marks) + 3),
                    Draw.snap(y + nameMid - 4.5f), Theme.GOLD_300);
                Draw.popAlpha();
            }
            if (row.live) {
                liveChip.draw(g, liveX(row, nameX), y + nameMid);
            }
            if (!row.lone) {
                layoutPlayed(row, small);
                float ly = Fonts.centeredY(Fonts.Face.SMALL, y + 17);
                Draw.text(g, small, row.where, tx, ly, row.inGame ? Theme.ASH_300 : Theme.ASH_400);
                if (row.played != null) {
                    float ix = tx + row.placeW + PLAYED_GAP;
                    Draw.icon(g, Icon.CLOCK, PLAYED_ICON, Draw.snap(ix), Draw.snap(y + 17 - PLAYED_ICON / 2f),
                        Theme.ASH_400);
                    Draw.text(g, small, row.played, ix + PLAYED_ICON + 2, ly, Theme.ASH_400);
                }
            }
            if (row.request) {
                // OVL-SOC 2: "Kabul Edin" (gold words while lit, as "Katılın") and the × that declines, always there;
                // quiet while its answer is on its way. OVL-SOC2: a crew invite's "Katılın"; a sent request only its ×.
                boolean waiting = waiting(row);
                if (waiting) {
                    lit = false;
                    Draw.pushAlpha(0.45f);
                }
                if (row.joinWidth > 0) {
                    float jx = joinX(row);
                    float jy = y + (ROW_H - JOIN_H) / 2f;
                    boolean acceptLit = lit && mouseX >= jx && mouseX < jx + row.joinWidth;
                    Draw.frame(g, acceptLit ? Frames.CHIP_SELECTED : Frames.CHIP, jx, jy, row.joinWidth, JOIN_H);
                    Draw.text(g, small, row.chipText == null ? acceptLine : row.chipText, jx + 7,
                        Fonts.centeredY(Fonts.Face.SMALL, jy + JOIN_H / 2f), acceptLit ? Theme.GOLD_200
                            : Theme.BONE_100);
                }
                float dy = y + (ROW_H - DOTS) / 2f;
                boolean declineLit = lit && mouseX >= dotsX - 1;
                if (declineLit) {
                    Draw.frame(g, Frames.CHIP_HOVER, dotsX, dy, DOTS, DOTS);
                }
                Draw.icon(g, Icon.CLOSE, 10, dotsX + (DOTS - 10) / 2f, dy + (DOTS - 10) / 2f,
                    declineLit ? Theme.BONE_100 : Theme.ASH_300);
                if (waiting) {
                    Draw.popAlpha();
                }
                if (lit) {
                    g.requestCursor(com.mojang.blaze3d.platform.cursor.CursorTypes.POINTING_HAND);
                }
                continue;
            }
            if (row.joinable) {
                float jx = joinX(row);
                float jy = y + (ROW_H - JOIN_H) / 2f;
                boolean joinLit = lit && mouseX >= jx && mouseX < jx + row.joinWidth;
                Draw.frame(g, joinLit ? Frames.CHIP_SELECTED : Frames.CHIP, jx, jy, row.joinWidth, JOIN_H);
                Draw.text(g, small, joinLine, jx + 7, Fonts.centeredY(Fonts.Face.SMALL, jy + JOIN_H / 2f),
                    joinLit ? Theme.GOLD_200 : Theme.BONE_100);
            }
            float dots = row.id.equals(dotsRow) ? dotsIn.value(now) : row.id.equals(dotsLeaving) ? dotsOut.value(now)
                : 0f;
            if (dots > 0.01f) {
                float dy = y + (ROW_H - DOTS) / 2f;
                boolean pressed = open && menuFromDots;
                boolean dotsLit = pressed || (lit && mouseX >= dotsX - 1);
                Draw.pushAlpha(dots);
                if (dotsLit) {
                    Draw.frame(g, pressed ? Frames.CHIP_SELECTED : Frames.CHIP_HOVER, dotsX, dy, DOTS, DOTS);
                }
                Draw.icon(g, Icon.DOTS, 10, dotsX + (DOTS - 10) / 2f, dy + (DOTS - 10) / 2f, dotsLit ? Theme.BONE_100
                    : Theme.ASH_300);
                Draw.popAlpha();
            }
        }
        // The edges fade into the panel while there is more beyond them (the strength follows the scroll): no row is
        // cut through its letters at the list's bottom.
        float above = Math.min(1f, Math.max(0f, top / ShapeSet.LIST_FADE));
        float below = Math.min(1f, Math.max(0f, (maxScroll() - top) / ShapeSet.LIST_FADE));
        if (above > 0.01f) {
            Draw.pushAlpha(above);
            Draw.column(g, ShapeSet.FADE_TOP, x0 - 2, y0, w + 4, ShapeSet.LIST_FADE);
            Draw.popAlpha();
        }
        if (below > 0.01f) {
            Draw.pushAlpha(below);
            Draw.column(g, ShapeSet.FADE_BOTTOM, x0 - 2, y0 + h - ShapeSet.LIST_FADE, w + 4, ShapeSet.LIST_FADE);
            Draw.popAlpha();
        }
        if (noMatch || noFriends && !emptyText.isEmpty()) {
            // Requests above, no friend for the filter (or none yet, OVL-SOC2): its line under them.
            Draw.text(g, small, emptyLine, x0 + (w - emptyWidth) / 2f,
                Fonts.centeredY(Fonts.Face.SMALL, y0 + contentHeight - top + 14), Theme.ASH_400);
        }
        g.disableScissor();
        drawNote(g, now);
        if (markTip.active()) {
            Draw.stratum(g);
            markTip.draw(g, now, x0 - 2, y0, x0 + w + 2);
        }
        if (liveTip.active()) {
            Draw.stratum(g);
            liveTip.draw(g, now, x0 - 2, y0, x0 + w + 2, y0 + h);
        }
    }

    /** SHARE-LIVE: where a row's "YAYINDA" starts (after the name, its badge and the star). */
    private float liveX(Row row, float nameX) {
        return nameX + row.nameW + Marks.room(row.marks) + (row.fav ? STAR_ROOM : 0) + LiveChip.GAP;
    }

    /**
     * SHARE-LIVE: the pointer resting on a friend's "YAYINDA" opens their stream's card (only a row in view, and none
     * while a friend's menu is open: one popover at a time).
     */
    private void trackLive(int mouseX, int mouseY, float top, long now) {
        VoiceState voice = actions.voiceState();
        if (voice != null && isHovered() && menuFor == null) {
            float tx = getX() + FACE + 8;
            for (Row row : rows) {
                if (row.header || !row.live) {
                    continue;
                }
                float y = getY() + row.y - top;
                float mid = y + (row.lone ? ROW_H / 2f : NAME_MID);
                float x = liveX(row, tx + TagChip.room(row.chip));
                if (y >= getY() && y + ROW_H <= getY() + getHeight() && liveChip.contains(mouseX, mouseY, x, mid)) {
                    trackFriend(voice, row, x, y, now);
                    return;
                }
            }
        }
        liveTip.track(voice, null, null, null, null, null, 0, null, 0L, 0f, 0f, 0f, now, actions::preview);
    }

    /**
     * A friend's card: in the player's room, the room's share (what it shows, who watches); in a crew room the player's
     * crews show, that room ({@code n} 1; full: locked here); anywhere else a call of their own: locked, nothing asked.
     */
    private void trackFriend(VoiceState voice, Row row, float x, float y, long now) {
        VoiceState.Room room = voice.room();
        VoiceState.LiveShare share = voice.liveShare(row.id);
        if (room != null && share != null && room.person(row.id) != null) {
            String meta = Texts.str("share.kind." + share.kind());
            if (share.watchers() > 0) {
                meta = meta + ", " + Texts.str("share.watchers", share.watchers());
            }
            liveTip.track(voice, row.id, row.face, row.person, meta, room.id(), share.n(), null, share.th(), x, y + 1,
                y + ROW_H - 1, now, actions::preview);
            return;
        }
        String crewRoom = voice.crewLiveRoom(row.id);
        VoiceState.CrewRoom found = crewRoom == null ? null : voice.crewRoom(crewRoom);
        if (found != null && !found.full()) {
            liveTip.track(voice, row.id, row.face, row.person,
                found.general() || found.name() == null ? VoicePanel.WORDS.general() : found.name(),
                crewRoom, 1, null, 0L, x, y + 1, y + ROW_H - 1, now, actions::preview);
            return;
        }
        liveTip.track(voice, row.id, row.face, row.person, "", null, 0, found != null ? "full" : "private", 0L, x,
            y + 1, y + ROW_H - 1, now, actions::preview);
    }

    /** SHARE-LIVE: the panel closed: its card and picture go. */
    public void releaseLive() {
        liveTip.release();
    }

    /**
     * The badge under the pointer names every badge of its friend ({@link MarkTip}): only badges whose row is in view,
     * and none while a friend's menu is open (one popover at a time).
     */
    private void trackMarks(int mouseX, int mouseY, float top, long now) {
        if (isHovered() && menuFor == null) {
            float tx = getX() + FACE + 8;
            for (Row row : rows) {
                if (row.header || row.marks.isEmpty()) {
                    continue;
                }
                float y = getY() + row.y - top;
                float mx = Marks.left(tx + TagChip.room(row.chip) + row.nameW);
                float my = Marks.top(y + (row.lone ? ROW_H / 2f : NAME_MID));
                if (Marks.over(mouseX, mouseY, mx, my) && my >= getY()
                    && my + MarkSprites.SIZE <= getY() + getHeight()) {
                    markTip.track(row.id, row.marks, mx, my, now);
                    return;
                }
            }
        }
        markTip.track(null, null, 0f, 0f, now);
    }

    /** The "…" comes on the row under the pointer, the one picked with the keys and the one whose menu is open. */
    private void trackDots(int mouseX, int mouseY, float top, long now) {
        String want = menuFor;
        if (want == null && isHovered()) {
            for (Row row : rows) {
                float y = getY() + row.y - top;
                // A request has its × in the "…"'s place (always there).
                if (!row.header && !row.request && mouseY >= y && mouseY < y + ROW_H) {
                    want = row.id;
                    break;
                }
            }
        }
        if (want == null && keyboardFocus()) {
            want = selected;
        }
        if (Objects.equals(want, dotsRow)) {
            return;
        }
        if (dotsRow != null) {
            dotsLeaving = dotsRow;
            dotsOut.snap(dotsIn.value(now));
            dotsOut.animateTo(0f, now, reducedMotion ? 0 : DOTS_OUT_MS, Ease.OUT);
        }
        dotsRow = want;
        if (want != null) {
            if (want.equals(dotsLeaving)) {
                dotsLeaving = null;
            }
            dotsIn.snap(0f);
            dotsIn.animateTo(1f, now, DOTS_IN_MS, Ease.OUT);
        }
    }

    /** How a menu action went: a plate over the list's bottom for a moment (it floats; nothing moves). */
    /** OVL-SOC2: a top pill: the quiet chip, its sign and words (bone while lit, never gold: no primary action). */
    private void drawPill(GuiGraphicsExtractor g, Row row, int x0, float y, int mouseX, int mouseY) {
        float px = x0 + row.pillX;
        float py = y + 1;
        boolean lit = isHovered() && mouseY >= py && mouseY < py + PILL_H && mouseX >= px && mouseX < px + row.pillW
            && menuFor == null;
        boolean chosen = row.id.equals(selected) && keyboardFocus();
        Draw.frame(g, lit ? Frames.CHIP_HOVER : Frames.CHIP, px, py, row.pillW, PILL_H);
        if (chosen) {
            Draw.frame(g, Frames.FOCUS_14, px, py, row.pillW, PILL_H);
        }
        int ink = lit || chosen ? Theme.BONE_50 : Theme.ASH_300;
        Draw.icon(g, row.icon, PILL_SIGN, px + PILL_PAD, py + (PILL_H - PILL_SIGN) / 2f, lit || chosen ? Theme.BONE_100
            : Theme.ASH_400);
        Draw.text(g, Fonts.ui(), row.name, px + PILL_PAD + PILL_SIGN + 3, Fonts.centeredY(Fonts.Face.UI,
            py + PILL_H / 2f), ink);
        if (lit) {
            g.requestCursor(com.mojang.blaze3d.platform.cursor.CursorTypes.POINTING_HAND);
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

    /**
     * The chip under the pointer opens its bubble; with none there, the row picked with the keys does (TEAM6 §6.3).
     * Only chips whose row is in view count, and none while a friend's menu is open (one popover at a time).
     */
    private void trackBubble(int mouseX, int mouseY, float top, long now) {
        BadgeBubble.Target target = null;
        float tx = getX() + FACE + 8;
        if (isHovered() && menuFor == null) {
            for (Row row : rows) {
                if (row.header || row.chip == null) {
                    continue;
                }
                float y = getY() + row.y - top;
                float cy = row.chip.top(y + NAME_MID);
                if (mouseX >= tx && mouseX < tx + row.chip.width && mouseY >= cy && mouseY < cy + row.chip.height
                    && cy >= getY() && cy + row.chip.height <= getY() + getHeight()) {
                    target = new BadgeBubble.Target(row.id, row.chip.badge, tx, cy, row.chip.width, row.chip.height,
                        y, y + ROW_H, false);
                    break;
                }
            }
        }
        if (target == null && keyboardFocus() && menuFor == null) {
            int i = selectedIndex();
            Row row = i < 0 ? null : rows.get(i);
            if (row != null && row.chip != null) {
                float y = getY() + row.y - top;
                if (y >= getY() - 2 && y + ROW_H <= getY() + getHeight() + 2) {
                    float cy = row.chip.top(y + NAME_MID);
                    target = new BadgeBubble.Target(row.id, row.chip.badge, tx, cy, row.chip.width, row.chip.height,
                        y, y + ROW_H, true);
                }
            }
        }
        bubble.track(target, bubble.contains(mouseX, mouseY), now);
    }

    /** The middle of a friend's tag chip on screen, or null (the scenario driver points at it). */
    public float[] chipCenter(String friendId) {
        for (Row row : rows) {
            if (!row.header && row.chip != null && row.id.equals(friendId)) {
                float y = getY() + row.y - scroll.value();
                return new float[] {getX() + FACE + 8 + row.chip.width / 2f, y + NAME_MID};
            }
        }
        return null;
    }

    /** Draws the tag's bubble beside the panel (or inside {@code left..right} and {@code top..bottom}). */
    public void drawBubble(GuiGraphicsExtractor g, long now, float panelLeft, float left, float top, float right,
        float bottom) {
        if (visible) {
            bubble.draw(g, now, panelLeft, left, top, right, bottom);
        }
    }

    /** Whether {@code (mx, my)} is on the tag's bubble (a press there stays in the panel). */
    public boolean bubbleContains(double mx, double my) {
        return visible && bubble.contains(mx, my);
    }

    @Override
    protected void updateWidgetNarration(NarrationElementOutput output) {
        output.add(NarratedElementType.TITLE, getMessage());
        int i = selectedIndex();
        if (i >= 0) {
            output.add(NarratedElementType.HINT, rows.get(i).narration);
            output.add(NarratedElementType.USAGE, Texts.tr(rows.get(i).request ? "narration.request.usage"
                : rows.get(i).message ? "narration.friend.usage" : "narration.friend.usage.menu"));
        }
    }
}
