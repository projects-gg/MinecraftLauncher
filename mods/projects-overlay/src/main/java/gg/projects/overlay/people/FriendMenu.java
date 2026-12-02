package gg.projects.overlay.people;

import gg.projects.overlay.voice.VoiceState;
import java.util.ArrayList;
import java.util.Collections;
import java.util.List;

/**
 * What a person's menu offers in the overlay (OVL-UX, OVL-UX2): the launcher's person menu
 * ({@code apps/launcher/src/features/social/menus.ts}, {@code personMenu}), in its order, with the rows the game can do
 * (FIX2-D: the same menu, in the same order, wherever a player shows: a friend's row, their conversation's chip, a
 * sender's name in crew chat). The groups: being together (join, play together, message, Discord, add as a friend),
 * the friend list (favourite, online notice, category, crew invite), the crew the menu opened from (moderator,
 * leadership, remove from the crew; OVL-UX3, a sender in crew chat), the player's open world (send off), the
 * relationship (unfriend, block, report). Someone in the player's voice room (VOICE-O) gets their volume and "Kendiniz için
 * Susturun" first, then what the player's role may do to them in the room, as the launcher's menu leads with them; a
 * friend's menu leads with "Sesli Arama Başlatın" (OVL-SOC, the owner: "arkadaşlarda sağ tıklayıp sesli arama başlat"),
 * asked first, or "Odaya Davet Edin" in its place while the player's room may take them. A row shows only where the rules
 * allow it. Pure, so it is tested on its own.
 */
public final class FriendMenu {
    /** A row's action. */
    public enum Action {
        /** "Katılın": their server, or their world when they invited the player. */
        JOIN,
        /** "Birlikte Oynayın": the launcher's play-together invite to where the player plays. Soft "Davet gönderildi". */
        INVITE,
        /**
         * "Dünyanıza Çağırın": in a singleplayer world, an invite to it that opens it to friends first when it is not open
         * yet ({@link WorldInvites}; the launcher's world invite). Soft "Dünyanıza Çağrıldı" once it went.
         */
        WORLD_INVITE,
        /** "Mesaj Gönderin": their conversation in the panel. */
        MESSAGE,
        /** "Discord'dan Mesaj Atın": their Discord profile, opened by the launcher. */
        DISCORD,
        /**
         * "Arkadaş Ekleyin" on a crewmate who is not a friend (OVL-UX2; a soft "İstek gönderildi" once asked), or "İsteği
         * Kabul Edin" when they asked first.
         */
        ADD_FRIEND,
        /** "Favorilere Ekleyin" / "Favorilerden Çıkarın" (OVL-UX2). */
        FAVORITE,
        /** "Çevrimiçi Olunca Bildirim", a check (OVL-UX2). */
        ALERT,
        /** "Kategoriye Taşıyın": a list of the player's categories (OVL-UX2). */
        MOVE,
        /** "Ekibe Davet Edin": the crew, or a list of them with several (OVL-UX2). */
        CREW_INVITE,
        /** "Moderatör Yapın" in a crew the player leads (OVL-UX3); soft while it has its 4 moderators. */
        MAKE_MODERATOR,
        /** "Moderatörlükten Alın" (OVL-UX3). */
        UNMAKE_MODERATOR,
        /** "Liderliği Devredin", asked first (OVL-UX3). */
        MAKE_FOUNDER,
        /** "Ekipten Çıkarın", asked first (OVL-UX3). */
        REMOVE_MEMBER,
        /** "Dünyadan Çıkarın": a guest of the player's open world, asked first (world sharing's own words). */
        REMOVE_FROM_WORLD,
        /** "Arkadaşlıktan Çıkarın", asked first. */
        UNFRIEND,
        /** "Engelleyin", asked first. */
        BLOCK,
        /** "Rapor Edin": the report dialog. */
        REPORT,
        /** VOICE-O: "Ses seviyesi" of someone in the player's room: a list of steps, theirs checked. */
        VOLUME,
        /** VOICE-O: "Kendiniz için Susturun", a check. */
        MUTE_FOR_ME,
        /** VOICE-O: "Herkes için Susturun" (a leader's or moderator's). */
        VOICE_MUTE,
        /** VOICE-O: "Herkes için Susturmayı Kaldırın". */
        VOICE_UNMUTE,
        /**
         * VOICE-O: "Odadan Çıkarın", asked first (the launcher's 5 s "Geri Alın" has no place in the game; one sentence keeps a
         * slip of the hand from throwing someone out).
         */
        VOICE_KICK,
        /** VOICE-O: "Moderatör Yapın" in a friend room the player leads. */
        VOICE_MOD,
        /** VOICE-O: "Moderatörlükten Alın". */
        VOICE_UNMOD,
        /**
         * "Sesli Arama Başlatın" (OVL-SOC; VOICE-O's "Arayın"), asked first ("Ayşe aransın mı?": the call rings at the friend,
         * so a slip of the hand never calls anyone).
         */
        CALL,
        /** VOICE-O: "Odaya Davet Edin"; soft while it rings ("Aranıyor…", done) or the room is full. */
        CALL_INVITE,
        /** OVL-SOC 2: "Kabul Edin" on a friend request (its menu: a right click, Enter on its row). */
        ACCEPT_REQUEST,
        /** OVL-SOC 2: "Reddedin" on a friend request (no question: the launcher's × asks none either). */
        DECLINE_REQUEST,
        /** OVL-SOC2: "İsteği Geri Çekin" on a friend request the player sent. */
        CANCEL_REQUEST,
        /** OVL-SOC 2: the status switcher's "Çevrimiçi" ({@code on}: the status now). */
        STATUS_ONLINE,
        /** OVL-SOC 2: "Rahatsız etmeyin"; with SOC-NEXT a list of durations ({@code sub}). */
        STATUS_DND,
        /** OVL-SOC 2: "Görünmez"; with SOC-NEXT a list of durations ({@code sub}). */
        STATUS_INVISIBLE;

        /** One sentence is asked before it goes. */
        public boolean asks() {
            return this == MAKE_FOUNDER || this == REMOVE_MEMBER || this == REMOVE_FROM_WORLD || this == UNFRIEND
                || this == BLOCK || this == VOICE_KICK || this == CALL;
        }

        /** Drawn in the error colour (the launcher's danger row). */
        public boolean danger() {
            return this == BLOCK;
        }
    }

    /**
     * A row. {@code disabled}: soft, cannot be picked; {@code done}: worded as what already happened ("Davet
     * gönderildi", "Dünyanıza Çağrıldı", "İstek gönderildi"); {@code on}: a mark that is set (the favourite's filled star,
     * the online notice's check); {@code sub}: it opens a list (categories, several crews); {@code accept}: "Arkadaş
     * Ekleyin" answers their request ("İsteği Kabul Edin").
     */
    public record Row(Action action, boolean disabled, boolean done, boolean on, boolean sub, boolean accept) {
        public Row(Action action, boolean disabled, boolean done) {
            this(action, disabled, done, false, false, false);
        }
    }

    /** Where the friend stands with the player's crews, the best of them (the launcher's {@code INVITE_ORDER}). */
    public enum Team {
        /** No crew to invite them to (none the player may invite to, or crews off). */
        NONE,
        /** At least one crew may take them. */
        INVITABLE,
        /** Invited to one already (none other may take them). */
        INVITED,
        /** Every crew that could take them is full. */
        FULL,
        /** In every crew the player may invite to: no row. */
        MEMBER
    }

    /** A crewmate who is not a friend, and friend requests between them (OVL-UX2). */
    public enum AddFriend {
        /** Not offered (a friend, crewmate requests off, or the launcher does not take the frame). */
        HIDDEN,
        READY,
        /** The player asked: soft "İstek gönderildi". */
        SENT,
        /** They asked: "İsteği Kabul Edin". */
        RECEIVED
    }

    /**
     * The crew whose chat the menu opened from, and what the player may do about them there (OVL-UX3; the launcher's
     * {@code PersonCrew}, from {@code lists.roles}). Only while the launcher takes the crew rows.
     *
     * @param roles     the player names moderators there (leads it, and the service offers roles); a crew has as many
     *                  moderators as its leader names (CREW-MODS)
     * @param leader    the player leads the crew: "Liderliği Devredin"
     * @param moderator they are a moderator: "Moderatörlükten Alın" instead of "Moderatör Yapın"
     * @param removable the player may remove them: "Ekipten Çıkarın"
     */
    public record Crew(boolean roles, boolean leader, boolean moderator, boolean removable) {
    }

    /**
     * Voice chat about them (VOICE-O; the launcher's {@code PersonInput.voice}).
     *
     * @param offer       what voice chat offers them: "Arayın" ({@code CALL}), "Odaya Davet Edin" ({@code INVITE}; soft while
     *                    it rings or the room is full), or nothing
     * @param inRoom      they are in the player's room: their volume and "Kendiniz için Susturun" lead the menu
     * @param mutedForMe  "Kendiniz için Susturun" is on for them
     * @param mutedForAll a moderator muted them for everyone ("Herkes için Susturmayı Kaldırın")
     * @param moderator   they moderate the friend room ("Moderatörlükten Alın")
     * @param canMute     the player's role may mute them for everyone
     * @param canKick     ... take them out of the room
     * @param canMod      ... make them a moderator or take it back (friend rooms, the leader)
     */
    public record Voice(VoiceState.Offer offer, boolean inRoom, boolean mutedForMe, boolean mutedForAll,
        boolean moderator, boolean canMute, boolean canKick, boolean canMod) {
    }

    /**
     * Everything a person's menu depends on.
     *
     * @param friend        they are on the player's friend list (else a crewmate from crew chat)
     * @param joinable      "Katılın" makes sense now (on a server the game is not on, or their world invite)
     * @param people        the launcher takes the menu's frames (its welcome lists {@code people})
     * @param online        the launcher's bridge is connected now
     * @param invite        "Birlikte Oynayın" can go to where the player plays (the welcome lists {@code invite})
     * @param inviteWaiting an invite to them went in the last five minutes
     * @param world         what an invite to the player's singleplayer world may do ({@code NONE}: not in one)
     * @param guest         they are a guest of the player's open world
     * @param message       their conversation can be opened from here (chat is on, and it is not the one on screen)
     * @param discord       their Discord profile is known
     * @param people2       the launcher takes the rest of the person menu (its welcome lists {@code people2})
     * @param fav           one of the player's favourites
     * @param alert         "Çevrimiçi Olunca Bildirim" is on for them
     * @param categories    the player has friend categories ("Kategoriye Taşıyın")
     * @param team          their place in the crews the player may invite to
     * @param teams         how many crews could be shown ("Ekibe Davet Edin" opens a list with more than one)
     * @param addFriend     a crewmate who is not a friend: "Arkadaş Ekleyin" and its state
     * @param crew          the crew rows of the crew chat the menu opened from (OVL-UX3), or null
     * @param voice         voice chat about them (VOICE-O), or null where the launcher says nothing of it
     */
    public record Input(boolean friend, boolean joinable, boolean people, boolean online, boolean invite,
        boolean inviteWaiting, WorldInvites.Offer world, boolean guest, boolean message, boolean discord,
        boolean people2, boolean fav, boolean alert, boolean categories, Team team, int teams, AddFriend addFriend,
        Crew crew, Voice voice) {
        /** OVL-UX3's menu (the rows before VOICE-O). */
        public Input(boolean friend, boolean joinable, boolean people, boolean online, boolean invite,
            boolean inviteWaiting, WorldInvites.Offer world, boolean guest, boolean message, boolean discord,
            boolean people2, boolean fav, boolean alert, boolean categories, Team team, int teams,
            AddFriend addFriend, Crew crew) {
            this(friend, joinable, people, online, invite, inviteWaiting, world, guest, message, discord, people2, fav,
                alert, categories, team, teams, addFriend, crew, null);
        }

        /** The same, with voice chat's rows about them (VOICE-O). */
        public Input withVoice(Voice next) {
            return new Input(friend, joinable, people, online, invite, inviteWaiting, world, guest, message, discord,
                people2, fav, alert, categories, team, teams, addFriend, crew, next);
        }

        /** OVL-UX's friend row (the rows before OVL-UX2). */
        public Input(boolean joinable, boolean people, boolean online, boolean invite, boolean inviteWaiting,
            WorldInvites.Offer world, boolean guest, boolean message, boolean discord) {
            this(true, joinable, people, online, invite, inviteWaiting, world, guest, message, discord, false, false,
                false, false, Team.NONE, 0, AddFriend.HIDDEN, null, null);
        }

        /** OVL-UX2's menu (the rows before OVL-UX3's crew rows). */
        public Input(boolean friend, boolean joinable, boolean people, boolean online, boolean invite,
            boolean inviteWaiting, WorldInvites.Offer world, boolean guest, boolean message, boolean discord,
            boolean people2, boolean fav, boolean alert, boolean categories, Team team, int teams,
            AddFriend addFriend) {
            this(friend, joinable, people, online, invite, inviteWaiting, world, guest, message, discord, people2, fav,
                alert, categories, team, teams, addFriend, null, null);
        }
    }

    /** The most a friend category's name keeps (the launcher's {@code GROUP_NAME_MAX}; OVL-UX3). */
    public static final int CATEGORY_NAME_MAX = 24;

    private FriendMenu() {
    }

    /**
     * A new category's name as the launcher keeps it ({@code cleanGroupName}; "Yeni kategori…", OVL-UX3): spaces
     * folded and trimmed, at most {@link #CATEGORY_NAME_MAX} characters. Empty: no name.
     */
    public static String cleanCategoryName(String typed) {
        String folded = typed == null ? "" : typed.replaceAll("(?U)\\s+", " ").strip();
        int[] points = folded.codePoints().limit(CATEGORY_NAME_MAX).toArray();
        return new String(points, 0, points.length);
    }

    /** The rows, a {@code null} between groups (never first, last or twice). */
    public static List<Row> plan(Input in) {
        List<Row> out = new ArrayList<>();
        boolean launcher = in.people();
        boolean live = launcher && in.online();
        boolean more = in.people2() && launcher;
        WorldInvites.Offer world = in.world() == null ? WorldInvites.Offer.NONE : in.world();
        Voice voice = in.voice();
        // Voice chat: someone in the player's room (their volume first, then what the player's role may do there).
        if (voice != null && voice.inRoom()) {
            out.add(new Row(Action.VOLUME, !in.online(), false, false, true, false));
            out.add(new Row(Action.MUTE_FOR_ME, !in.online(), false, voice.mutedForMe(), false, false));
            out.add(null);
            if (voice.canMute()) {
                out.add(new Row(voice.mutedForAll() ? Action.VOICE_UNMUTE : Action.VOICE_MUTE, !in.online(), false));
            }
            if (voice.canKick()) {
                out.add(new Row(Action.VOICE_KICK, !in.online(), false));
            }
            if (voice.canMod()) {
                out.add(new Row(voice.moderator() ? Action.VOICE_UNMOD : Action.VOICE_MOD, !in.online(), false));
            }
            out.add(null);
        }
        // Being together, led by voice chat's row for a friend (OVL-SOC): "Sesli Arama Başlatın", or "Odaya Davet Edin"
        // while the player's room may take them (soft while it rings or the room is full).
        if (in.friend()) {
            VoiceState.Offer offer = voice == null || voice.offer() == null ? VoiceState.Offer.NONE : voice.offer();
            switch (offer) {
                case CALL -> out.add(new Row(Action.CALL, !in.online(), false));
                case INVITE -> out.add(new Row(Action.CALL_INVITE, !in.online(), false));
                case RINGING -> out.add(new Row(Action.CALL_INVITE, true, true));
                case FULL -> out.add(new Row(Action.CALL_INVITE, true, false));
                case NONE -> {
                }
            }
        }
        if (in.joinable()) {
            out.add(new Row(Action.JOIN, false, false));
        }
        if (in.friend()) {
            if (world != WorldInvites.Offer.NONE) {
                // In a singleplayer world the invite goes there (the world opens to friends first).
                boolean invited = world == WorldInvites.Offer.INVITED;
                out.add(new Row(Action.WORLD_INVITE, !in.online() || world != WorldInvites.Offer.READY, invited));
            } else if (launcher && in.invite()) {
                out.add(new Row(Action.INVITE, !in.online() || in.inviteWaiting(), in.inviteWaiting()));
            }
            if (in.message()) {
                // Opens even while the launcher is away: the conversation says why it cannot be written to.
                out.add(new Row(Action.MESSAGE, false, false));
            }
        }
        if (launcher && in.discord()) {
            out.add(new Row(Action.DISCORD, !in.online(), false));
        }
        AddFriend add = in.addFriend() == null ? AddFriend.HIDDEN : in.addFriend();
        if (!in.friend() && more && add != AddFriend.HIDDEN) {
            boolean sent = add == AddFriend.SENT;
            out.add(new Row(Action.ADD_FRIEND, !live || sent, sent, false, false, add == AddFriend.RECEIVED));
        }
        out.add(null);
        // The friend list.
        if (in.friend() && more) {
            out.add(new Row(Action.FAVORITE, !in.online(), false, in.fav(), false, false));
            out.add(new Row(Action.ALERT, !in.online(), false, in.alert(), false, false));
            if (in.categories()) {
                out.add(new Row(Action.MOVE, !live, false, false, true, false));
            }
            Team team = in.team() == null ? Team.NONE : in.team();
            if (team != Team.NONE && team != Team.MEMBER) {
                boolean list = in.teams() > 1;
                boolean soft = !live || (!list && team != Team.INVITABLE);
                out.add(new Row(Action.CREW_INVITE, soft, !list && team == Team.INVITED, false, list, false));
            }
        }
        out.add(null);
        // The crew the menu opened from (OVL-UX3): the launcher's crew rows, in its order.
        Crew crew = in.crew();
        if (crew != null && launcher) {
            if (crew.leader() && crew.roles()) {
                out.add(new Row(crew.moderator() ? Action.UNMAKE_MODERATOR : Action.MAKE_MODERATOR, !live, false));
            }
            if (crew.leader()) {
                out.add(new Row(Action.MAKE_FOUNDER, !live, false));
            }
            if (crew.removable()) {
                out.add(new Row(Action.REMOVE_MEMBER, !live, false));
            }
        }
        out.add(null);
        // The player's open world (HOST1): its guest leaves it.
        if (in.guest()) {
            out.add(new Row(Action.REMOVE_FROM_WORLD, !in.online(), false));
        }
        out.add(null);
        // The relationship.
        if (in.friend() && launcher) {
            out.add(new Row(Action.UNFRIEND, !live, false));
        }
        if (launcher && (in.friend() || more)) {
            // A crewmate from crew chat is blocked and reported as the launcher does (OVL-UX2).
            out.add(new Row(Action.BLOCK, !live, false));
            out.add(new Row(Action.REPORT, !live, false));
        }
        return tidy(out);
    }

    /** Whether the plan has a row that can be picked. */
    public static boolean anyEnabled(List<Row> plan) {
        for (Row row : plan) {
            if (row != null && !row.disabled()) {
                return true;
            }
        }
        return false;
    }

    /**
     * The best place among the crews (the launcher's {@code INVITE_ORDER}: invitable, invited, full, member), or
     * {@link Team#NONE} without any.
     */
    public static Team best(List<Team> places) {
        Team best = Team.NONE;
        for (Team place : places) {
            if (best == Team.NONE || rank(place) < rank(best)) {
                best = place;
            }
        }
        return best;
    }

    private static int rank(Team team) {
        return switch (team) {
            case INVITABLE -> 0;
            case INVITED -> 1;
            case FULL -> 2;
            case MEMBER -> 3;
            case NONE -> 4;
        };
    }

    /** Separators only between groups that have rows. */
    static List<Row> tidy(List<Row> plan) {
        List<Row> out = new ArrayList<>(plan.size());
        for (Row row : plan) {
            if (row == null && (out.isEmpty() || out.get(out.size() - 1) == null)) {
                continue;
            }
            out.add(row);
        }
        if (!out.isEmpty() && out.get(out.size() - 1) == null) {
            out.remove(out.size() - 1);
        }
        return Collections.unmodifiableList(out);
    }
}
