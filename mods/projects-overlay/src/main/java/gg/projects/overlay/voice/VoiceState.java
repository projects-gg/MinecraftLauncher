package gg.projects.overlay.voice;

import com.google.gson.JsonArray;
import com.google.gson.JsonElement;
import com.google.gson.JsonObject;
import gg.projects.overlay.bridge.Protocol;
import java.util.ArrayDeque;
import java.util.ArrayList;
import java.util.Base64;
import java.util.Collections;
import java.util.Deque;
import java.util.HashMap;
import java.util.HashSet;
import java.util.List;
import java.util.Map;
import java.util.Set;

/**
 * Voice chat as the launcher shows it to the game (VOICE-O; docs/tasks/ovl2-protocol.md rows V), built only from its
 * frames: whether it may be used now, the player's room with everyone in it, the call that rings at a friend, the rings
 * for the player, who speaks. The launcher keeps the real state; this is a small mirror for one game. Lives on the render
 * thread; no game classes, so it is tested on its own.
 *
 * <p>A {@code voice} frame replaces everything; {@code voice-speaking} changes only who speaks; {@code voice-notice} and
 * {@code voice-result} wait here until the game says them ({@link #takeNotice}, {@link #takeResult}). OVL-SOC:
 * {@code voice-crews} replaces the player's crews' rooms (crew chat's "Sesli").
 */
public final class VoiceState {
    /** A person's volume at most, in percent (the launcher's slider). */
    public static final int MAX_VOLUME = 200;
    /** The steps "Ses seviyesi" offers, in percent (100: as they come). */
    public static final int[] VOLUME_STEPS = {25, 50, 75, 100, 125, 150, 200};
    /** People in a room at most (the service's largest room), and names a frame carries for a ring. */
    static final int MAX_PEOPLE = 64;
    static final int MAX_WITH = 4;
    /** Notices kept until said (a burst of them says the newest few). */
    static final int MAX_NOTICES = 4;
    /** Room ids and person ids are short; anything longer is not the launcher's. */
    static final int MAX_ID = 64;
    /** Crews and rooms a crew a {@code voice-crews} frame carries at most (the service: 5 crews, 5 rooms). */
    static final int MAX_CREWS = 10;
    static final int MAX_CREW_ROOMS = 8;
    /** The player's shares a {@code voice-share} frame carries at most (the service allows up to 3). */
    static final int MAX_SHARES = 4;

    /** Someone else in the player's room. */
    public record Person(String id, String name, String role, boolean mute, boolean deaf, boolean mutedByModerator,
        String quality, boolean speaking, int volume, boolean mutedForMe, boolean canMute, boolean canKick,
        boolean canMod) {
        public boolean leader() {
            return "leader".equals(role);
        }

        public boolean moderator() {
            return "moderator".equals(role);
        }

        /** The connection is not good ("Bağlantısı zayıf"). */
        public boolean weak() {
            return !"good".equals(quality);
        }

        Person speaking(boolean now) {
            return now == speaking ? this : new Person(id, name, role, mute, deaf, mutedByModerator, quality, now,
                volume, mutedForMe, canMute, canKick, canMod);
        }
    }

    /**
     * The player in the room. {@code needsKey} (OVL-NEXT): the room takes push-to-talk only and the player has no
     * push-to-talk key, so the microphone stays closed until they pick one in the launcher.
     */
    public record Me(String role, boolean mute, boolean deaf, boolean mutedByModerator, boolean talking,
        String quality, boolean needsKey) {
        /** Nothing of the player's goes out: muted, deafened, muted by a moderator, or no key for the room. */
        public boolean micOff() {
            return mute || deaf || closed();
        }

        /** The microphone stays closed whatever the player presses here: a moderator's mute, or no key. */
        public boolean closed() {
            return mutedByModerator || needsKey;
        }

        public boolean weak() {
            return !"good".equals(quality);
        }

        Me talking(boolean now) {
            return now == talking ? this : new Me(role, mute, deaf, mutedByModerator, now, quality, needsKey);
        }
    }

    /** Someone named by id with the name the friend lists know (empty: "Bir oyuncu"). */
    public record Named(String id, String name) {
    }

    /** A call or invite ringing for the player; {@code until} in Unix milliseconds. */
    public record Ring(String room, String from, String name, List<String> with, long until) {
    }

    /** The player's room. */
    public record Room(String id, String kind, String name, boolean general, String crew, String phase, int max, Me me,
        List<Person> people, List<Named> ringing) {
        public boolean crewRoom() {
            return "crew".equals(kind);
        }

        /** Getting in ("Bağlanıyor…"). */
        public boolean joining() {
            return "joining".equals(phase);
        }

        /** The connection dropped for a while ("Yeniden bağlanıyor…"). */
        public boolean reconnecting() {
            return "reconnecting".equals(phase);
        }

        public Person person(String id) {
            for (Person p : people) {
                if (p.id.equals(id)) {
                    return p;
                }
            }
            return null;
        }

        /** No place left: the people, the player and the invites still ringing fill it (the launcher's rule). */
        public boolean full() {
            return people.size() + 1 + ringing.size() >= max;
        }
    }

    /**
     * One of a crew's voice rooms (OVL-SOC, V21): {@code name} null for the crew's "Genel" ({@code general}), who is in
     * it (the player too, when there); OVL-SOC 2 (VOICE-ROOMS): {@code max} its own people limit below the crew's (0:
     * none, the pill says no count), {@code full} nobody more fits ("Oda dolu.").
     */
    public record CrewRoom(String id, String name, boolean general, List<Named> people, int max, boolean full) {
    }

    /**
     * One of the player's crews' rooms (V21): the crew, its chat ({@code c:<crew>}), its rooms in the launcher's order
     * (with nobody in any, its "Genel" alone), and whether "Yeni oda" may show.
     */
    public record CrewRooms(String crew, String conv, List<CrewRoom> rooms, boolean add) {
    }

    /** A voice chat moment the game says (V4). */
    public record Notice(String kind, String reason, String name) {
    }

    /** How one of the player's presses went (V5). */
    public record Result(String act, boolean ok, String reason, String who) {
    }

    /**
     * One of the player's screen shares (OVL-SHARE): its number, what it shows ({@code game}, {@code window},
     * {@code screen}), whether the room took it ("Yayında"; false while it starts) and how many watch. SQOL-O: what its
     * watchers see while it is not live ({@code st}: {@code hold}, {@code min}; empty while live) and why a blank picture
     * goes ({@code hold}: {@code paused} by the player, {@code closed} source, {@code game-closed}; empty otherwise).
     */
    public record MyShare(int n, String kind, boolean live, int watchers, String st, String hold) {
        public boolean game() {
            return "game".equals(kind);
        }

        /** SQOL-O: the player paused it ("Sürdürün" brings it back). */
        public boolean paused() {
            return "paused".equals(hold);
        }
    }

    /**
     * SHARE-LIVE: someone else's share in the room as {@code voice-share} lists it: its number (what {@code voice-thumb}
     * names), what it shows ({@code game}, {@code window}, {@code screen}), how many watch and when the room last stored
     * its picture (Unix seconds, {@code 0}: none yet), so an open card asks again when it moves. SQOL-O: {@code st}
     * {@code hold} (its sharer paused it) or {@code min} (the shared window is minimized), empty while live.
     */
    public record LiveShare(String person, int n, String kind, int watchers, long th, String st) {
        /** SQOL-O: its sharer paused it: a blank picture, no sound. */
        public boolean held() {
            return "hold".equals(st);
        }

        /** SQOL-O: the shared window is minimized. */
        public boolean minimized() {
            return "min".equals(st);
        }
    }

    /**
     * SHARE-LIVE: the launcher's answer to {@code voice-thumb}: a picture ({@code image}, the PNG's bytes), none the
     * player may see ({@code locked}: the room is there, joining it is not) or none yet ({@code none}). {@code at}
     * counts answers, so a newer picture of the same person is told apart.
     */
    public record Thumb(String person, String kind, byte[] picture, int at) {
        public boolean image() {
            return "image".equals(kind) && picture != null && picture.length > 0;
        }

        public boolean locked() {
            return "locked".equals(kind);
        }
    }

    /** What someone's menu offers of voice chat (the launcher's {@code callOffer}). */
    public enum Offer {
        NONE,
        /** "Arayın". */
        CALL,
        /** "Odaya Davet Edin". */
        INVITE,
        /** The player's call or invite rings at them ("Aranıyor…", off). */
        RINGING,
        /** The room has no place left ("Odaya Davet Edin", off). */
        FULL
    }

    private boolean heard;
    private boolean on;
    private Room room;
    private Named calling;
    private List<Ring> rings = List.of();
    private List<CrewRooms> crews = List.of();
    private boolean sound;
    private int volumeMax = MAX_VOLUME;
    private int revision;
    private int speakingRevision;
    private final Deque<Notice> notices = new ArrayDeque<>();
    private Result result;
    // OVL-SHARE: screen sharing in the room ({@code voice-share}).
    private String shareGame = "";
    private String shareWhy = "";
    private List<MyShare> myShares = List.of();
    /** SQOL-O: the player's live shares change here now ("Duraklatın" and "Sürdürün" may show). */
    private boolean shareEdit;
    private Set<String> sharing = Set.of();
    // SHARE-LIVE: what each sharer shows, and the preview pictures the launcher answered.
    private Map<String, LiveShare> liveShares = Map.of();
    private final Map<String, Thumb> thumbs = new HashMap<>();
    /** SHARE-LIVE: who is live in a crew room {@code voice-crews} shows, and that room. */
    private Map<String, String> crewLive = Map.of();

    /**
     * Applies a launcher frame of voice chat's ({@code voice}, {@code voice-speaking}, {@code voice-notice},
     * {@code voice-result}); false for any other frame.
     */
    public boolean apply(JsonObject frame) {
        switch (Protocol.type(frame)) {
            case "voice" -> putView(frame);
            case "voice-speaking" -> {
                // Up to ten a second: only the rings move, nothing is laid out again.
                putSpeaking(frame);
                speakingRevision++;
                return true;
            }
            case "voice-notice" -> {
                String kind = id(frame, "kind");
                if (kind.isEmpty()) {
                    return true;
                }
                if (notices.size() >= MAX_NOTICES) {
                    notices.removeFirst();
                }
                notices.addLast(new Notice(kind, id(frame, "reason"), name(frame, "name")));
            }
            case "voice-result" -> result = new Result(id(frame, "act"), Protocol.bool(frame, "ok", false),
                id(frame, "reason"), id(frame, "who"));
            case "voice-crews" -> {
                crews = crewsOf(arr(frame, "crews"));
                crewLive = crewLiveOf(arr(frame, "crews"));
            }
            case "voice-share" -> putShare(frame);
            case "voice-thumb" -> putThumb(frame);
            default -> {
                return false;
            }
        }
        revision++;
        return true;
    }

    /** The launcher went away: nothing of voice chat stays on screen until it speaks again. */
    public void clear() {
        if (!heard && room == null && rings.isEmpty() && notices.isEmpty() && result == null && crews.isEmpty()
            && shareGame.isEmpty() && myShares.isEmpty() && sharing.isEmpty()) {
            return;
        }
        shareGame = "";
        shareWhy = "";
        myShares = List.of();
        shareEdit = false;
        sharing = Set.of();
        liveShares = Map.of();
        thumbs.clear();
        crewLive = Map.of();
        heard = false;
        on = false;
        room = null;
        calling = null;
        rings = List.of();
        crews = List.of();
        sound = false;
        volumeMax = MAX_VOLUME;
        notices.clear();
        result = null;
        revision++;
    }

    /** Changes with every frame but the speakers'; the panel lays out again when it moved. */
    public int revision() {
        return revision;
    }

    /** Changes with every change of who speaks (the rings follow it without a layout). */
    public int speakingRevision() {
        return speakingRevision;
    }

    /**
     * Voice chat is something in this game: it may be used, the player is in a room or a ring rings (the settings row
     * shows). A launcher whose voice chat is off says only an empty {@code voice}: nothing of it shows.
     */
    public boolean heard() {
        return heard;
    }

    /** Voice chat may be used now: "Arayın" and "Odaya Davet Edin" may show. */
    public boolean on() {
        return on;
    }

    public Room room() {
        return room;
    }

    public boolean inRoom() {
        return room != null;
    }

    /** The friend the player's call rings at, or null. */
    public Named calling() {
        return calling;
    }

    /** Rings for the player still ringing at {@code now} (Unix milliseconds), oldest first. */
    public List<Ring> rings(long now) {
        if (rings.isEmpty()) {
            return rings;
        }
        List<Ring> out = new ArrayList<>(rings.size());
        for (Ring r : rings) {
            if (r.until > now) {
                out.add(r);
            }
        }
        return out;
    }

    public Ring ring(String room) {
        for (Ring r : rings) {
            if (r.room.equals(room)) {
                return r;
            }
        }
        return null;
    }

    /** The game rings for a ring: the launcher's window is away, so nothing of the launcher's rings. */
    public boolean sound() {
        return sound;
    }

    /**
     * The rooms of the crew whose chat is {@code conv} (OVL-SOC: crew chat's "Sesli"), or null: no crew chat, voice chat
     * not on, or a launcher that says nothing of crews' rooms.
     */
    public CrewRooms crewRooms(String conv) {
        if (!on || conv == null) {
            return null;
        }
        for (CrewRooms c : crews) {
            if (c.conv.equals(conv)) {
                return c;
            }
        }
        return null;
    }

    /** Whether the player is in the room {@code id} (crew chat's "Sesli" lights it). */
    public boolean inRoom(String id) {
        return room != null && id != null && room.id.equals(id);
    }

    /** Who speaks now (the people of the room, by id). */
    public Set<String> speakers() {
        if (room == null) {
            return Set.of();
        }
        Set<String> out = new HashSet<>();
        for (Person p : room.people) {
            if (p.speaking) {
                out.add(p.id);
            }
        }
        return out;
    }

    /**
     * OVL-SHARE: "Oyunu Paylaşın": {@code ready}, {@code off} (dim, {@link #shareWhy} says why), or empty while it does not
     * show (the room does not share, this computer cannot, the game is shared already).
     */
    public String shareGame() {
        return shareGame;
    }

    /** Why "Oyunu Paylaşın" is dim: {@code not-allowed}, {@code closed}, {@code full}; empty otherwise. */
    public String shareWhy() {
        return shareWhy;
    }

    /** The player's own shares, in the launcher's order. */
    public List<MyShare> myShares() {
        return myShares;
    }

    /** SQOL-O: the player's live shares change here now: "Duraklatın" and "Sürdürün" may show (a newer launcher's word). */
    public boolean shareEdit() {
        return shareEdit;
    }

    /** The player shares something the room took ("Yayında"). */
    public boolean live() {
        for (MyShare m : myShares) {
            if (m.live) {
                return true;
            }
        }
        return false;
    }

    /** How many watch the player's shares, all together. */
    public int watchers() {
        int out = 0;
        for (MyShare m : myShares) {
            out += m.watchers;
        }
        return out;
    }

    /** Whether someone else in the room shares now ("Yayında" on their row). */
    public boolean sharing(String id) {
        return id != null && sharing.contains(id);
    }

    /** SHARE-LIVE: someone's share in the room (what it shows, who watches), or null. */
    public LiveShare liveShare(String id) {
        return id == null ? null : liveShares.get(id);
    }

    /** SHARE-LIVE: the crew room {@code person} shares in ({@code voice-crews}), or null. */
    public String crewLiveRoom(String person) {
        return person == null ? null : crewLive.get(person);
    }

    /** SHARE-LIVE: a crew room {@code voice-crews} shows, by id, or null. */
    public CrewRoom crewRoom(String id) {
        for (CrewRooms entry : crews) {
            for (CrewRoom room : entry.rooms()) {
                if (room.id().equals(id)) {
                    return room;
                }
            }
        }
        return null;
    }

    /** SHARE-LIVE: the launcher's last preview answer for {@code person}, or null before one came. */
    public Thumb thumb(String person) {
        return person == null ? null : thumbs.get(person);
    }

    /** SHARE-LIVE: a preview no longer shows: its picture is let go (nothing held while no card is open). */
    public void dropThumb(String person) {
        if (person != null) {
            thumbs.remove(person);
        }
    }

    /** The oldest notice not said yet, or null. */
    public Notice takeNotice() {
        return notices.pollFirst();
    }

    /** The newest press result not said yet, or null. */
    public Result takeResult() {
        Result r = result;
        result = null;
        return r;
    }

    /**
     * What a friend's menu offers ({@code presence}: their voice chat, {@code ready} or {@code in}; null: they cannot be
     * called). As the launcher: "Arayın" out of a room, "Odaya Davet Edin" into the player's friend room; nothing for someone
     * in the room. A crew room's invites (the crew's members) and a call that leaves it stay in the launcher, which has
     * the crew's lists.
     */
    public Offer offer(String friendId, String presence) {
        if (!on || presence == null || friendId == null) {
            return Offer.NONE;
        }
        if (calling != null && calling.id.equals(friendId)) {
            return Offer.RINGING;
        }
        if (room == null) {
            return Offer.CALL;
        }
        if (room.person(friendId) != null) {
            return Offer.NONE;
        }
        for (Named r : room.ringing) {
            if (r.id.equals(friendId)) {
                return Offer.RINGING;
            }
        }
        if (room.crewRoom()) {
            return Offer.NONE;
        }
        return room.full() ? Offer.FULL : Offer.INVITE;
    }

    /**
     * The volume steps to offer for someone at {@code current}, up to {@code max} (the voice page's top): the steps, and
     * their own value where it is none of them.
     */
    public static List<Integer> volumeChoices(int current, int max) {
        List<Integer> out = new ArrayList<>(VOLUME_STEPS.length + 1);
        boolean placed = current < 0 || current > max;
        for (int step : VOLUME_STEPS) {
            if (step > max) {
                break;
            }
            if (!placed && current < step) {
                out.add(current);
                placed = true;
            }
            if (step == current) {
                placed = true;
            }
            out.add(step);
        }
        if (!placed) {
            out.add(current);
        }
        return out;
    }

    /** A person's volume at most now (percent): 100 while the voice page plays through {@code <audio>}, else 200. */
    public int volumeMax() {
        return volumeMax;
    }

    /** The words a room's title needs, in the overlay's language. */
    public interface Words {
        /** The crew's "Genel". */
        String general();

        /** "Yalnız siz". */
        String justYou();

        /** "Bir oyuncu". */
        String someone();

        /** "A, B ve 3 kişi daha". */
        String more(String names, int count);
    }

    /** Someone's name as shown: theirs, else "Bir oyuncu". */
    public static String shown(String name, Words words) {
        return name == null || name.isEmpty() ? words.someone() : name;
    }

    /** Names in a line: "A, B, C", or "A, B ve 2 kişi daha" past three (the launcher's {@code namesLine}). */
    public static String names(List<String> names, Words words) {
        if (names.size() <= 3) {
            return String.join(", ", names);
        }
        return words.more(String.join(", ", names.subList(0, 2)), names.size() - 2);
    }

    /**
     * A room's title (the launcher's {@code roomTitle}): the crew's "Genel", its name, who is in it, the friend being
     * called while the player waits alone, else "Yalnız siz".
     */
    public static String title(Room room, Named calling, Words words) {
        if (room.general) {
            return words.general();
        }
        if (room.name != null && !room.name.isEmpty()) {
            return room.name;
        }
        if (!room.people.isEmpty()) {
            List<String> names = new ArrayList<>(room.people.size());
            for (Person p : room.people) {
                names.add(shown(p.name, words));
            }
            return names(names, words);
        }
        if (calling != null) {
            return shown(calling.name, words);
        }
        return words.justYou();
    }

    // ---- Frames -----------------------------------------------------------------------------------------

    private void putView(JsonObject frame) {
        on = Protocol.bool(frame, "on", false);
        sound = Protocol.bool(frame, "sound", false);
        // At least "as they come" (100): a lower top would be no launcher's.
        volumeMax = (int) Math.max(100, Math.min(MAX_VOLUME, Protocol.num(frame, "volumeMax", MAX_VOLUME)));
        JsonObject r = obj(frame, "room");
        room = r == null ? null : roomOf(r);
        JsonObject c = obj(frame, "calling");
        calling = c == null ? null : named(c);
        List<Ring> next = new ArrayList<>();
        JsonArray list = arr(frame, "rings");
        if (list != null) {
            for (JsonElement e : list) {
                if (e.isJsonObject() && next.size() < MAX_PEOPLE) {
                    JsonObject o = e.getAsJsonObject();
                    String id = id(o, "room");
                    if (!id.isEmpty()) {
                        next.add(new Ring(id, id(o, "from"), name(o, "name"),
                            strings(arr(o, "with"), MAX_WITH, Protocol.MAX_NAME_CHARS), Protocol.num(o, "until", 0L)));
                    }
                }
            }
        }
        rings = Collections.unmodifiableList(next);
        heard = on || room != null || !rings.isEmpty();
    }

    private static Room roomOf(JsonObject r) {
        JsonObject m = obj(r, "me");
        Me me = m == null ? new Me("member", false, false, false, false, "good", false)
            : new Me(word(m, "role", "member"), Protocol.bool(m, "mute", false), Protocol.bool(m, "deaf", false),
                Protocol.bool(m, "mutedByModerator", false), Protocol.bool(m, "talking", false),
                word(m, "quality", "good"), Protocol.bool(m, "needsKey", false));
        List<Person> people = new ArrayList<>();
        JsonArray list = arr(r, "people");
        if (list != null) {
            for (JsonElement e : list) {
                if (!e.isJsonObject() || people.size() >= MAX_PEOPLE) {
                    continue;
                }
                JsonObject p = e.getAsJsonObject();
                String id = id(p, "id");
                if (id.isEmpty()) {
                    continue;
                }
                JsonObject can = obj(p, "can");
                int volume = (int) Math.max(0, Math.min(MAX_VOLUME, Protocol.num(p, "volume", 100)));
                people.add(new Person(id, name(p, "name"), word(p, "role", "member"), Protocol.bool(p, "mute", false),
                    Protocol.bool(p, "deaf", false), Protocol.bool(p, "mutedByModerator", false),
                    word(p, "quality", "good"), Protocol.bool(p, "speaking", false), volume,
                    Protocol.bool(p, "mutedForMe", false), can != null && Protocol.bool(can, "mute", false),
                    can != null && Protocol.bool(can, "kick", false), can != null && Protocol.bool(can, "mod", false)));
            }
        }
        List<Named> ringing = new ArrayList<>();
        JsonArray out = arr(r, "ringing");
        if (out != null) {
            for (JsonElement e : out) {
                if (e.isJsonObject() && ringing.size() < MAX_PEOPLE) {
                    Named n = named(e.getAsJsonObject());
                    if (!n.id.isEmpty()) {
                        ringing.add(n);
                    }
                }
            }
        }
        String name = name(r, "name");
        String crew = name(r, "crew");
        return new Room(id(r, "id"), word(r, "kind", "friend"), name.isEmpty() ? null : name,
            Protocol.bool(r, "general", false), crew.isEmpty() ? null : crew, word(r, "phase", "live"),
            (int) Math.max(2, Math.min(MAX_PEOPLE, Protocol.num(r, "max", 10))), me,
            Collections.unmodifiableList(people), Collections.unmodifiableList(ringing));
    }

    /** OVL-SHARE: {@code voice-share}, whole. */
    private void putShare(JsonObject frame) {
        String game = id(frame, "game");
        shareGame = game.equals("ready") || game.equals("off") ? game : "";
        shareWhy = shareGame.equals("off") ? id(frame, "why") : "";
        shareEdit = Protocol.bool(frame, "edit", false);
        List<MyShare> mine = new ArrayList<>();
        JsonArray list = arr(frame, "mine");
        if (list != null) {
            for (JsonElement e : list) {
                if (e.isJsonObject() && mine.size() < MAX_SHARES) {
                    JsonObject o = e.getAsJsonObject();
                    int n = (int) Protocol.num(o, "n", 0);
                    if (n > 0 && n < 256) {
                        mine.add(new MyShare(n, word(o, "kind", "window"), Protocol.bool(o, "live", false),
                            (int) Math.max(0, Math.min(999, Protocol.num(o, "watchers", 0))), stOf(o),
                            holdOf(o)));
                    }
                }
            }
        }
        myShares = Collections.unmodifiableList(mine);
        Set<String> live = new HashSet<>();
        Map<String, LiveShare> shown = new HashMap<>();
        JsonArray others = arr(frame, "live");
        if (others != null) {
            for (JsonElement e : others) {
                if (e.isJsonObject() && live.size() < MAX_PEOPLE) {
                    JsonObject o = e.getAsJsonObject();
                    String person = id(o, "person");
                    if (!person.isEmpty()) {
                        live.add(person);
                        // SHARE-LIVE: the first share of each person (the card shows that one).
                        int n = (int) Protocol.num(o, "n", 1);
                        shown.putIfAbsent(person, new LiveShare(person, n > 0 && n < 256 ? n : 1,
                            word(o, "kind", "window"), (int) Math.max(0, Math.min(999, Protocol.num(o, "watchers", 0))),
                            Math.max(0L, Protocol.num(o, "th", 0L)), stOf(o)));
                    }
                }
            }
        }
        sharing = Collections.unmodifiableSet(live);
        liveShares = Collections.unmodifiableMap(shown);
    }

    /** SQOL-O: what a share's watchers see while it is not live ({@code hold}, {@code min}), else empty. */
    private static String stOf(JsonObject o) {
        String st = id(o, "st");
        return st.equals("hold") || st.equals("min") ? st : "";
    }

    /** SQOL-O: why the player's share holds a blank picture ({@code paused}, {@code closed}, {@code game-closed}). */
    private static String holdOf(JsonObject o) {
        String hold = id(o, "hold");
        return hold.equals("paused") || hold.equals("closed") || hold.equals("game-closed") ? hold : "";
    }

    /** The PNG's base64 at most (320 px on its long side; the bridge's frames stay under 256 KB). */
    static final int MAX_THUMB_CHARS = 240_000;
    private int thumbAnswers;

    /** SHARE-LIVE: {@code voice-thumb}, the launcher's answer to the card's request. */
    private void putThumb(JsonObject frame) {
        String person = id(frame, "u");
        if (person.isEmpty()) {
            return;
        }
        String kind = word(frame, "kind", "none");
        byte[] picture = null;
        if (kind.equals("image")) {
            String data = Protocol.str(frame, "png", "");
            if (data.isEmpty() || data.length() > MAX_THUMB_CHARS) {
                kind = "none";
            } else {
                try {
                    picture = Base64.getDecoder().decode(data);
                } catch (IllegalArgumentException e) {
                    kind = "none";
                }
            }
        } else if (!kind.equals("locked")) {
            kind = "none";
        }
        thumbs.put(person, new Thumb(person, kind, picture, ++thumbAnswers));
    }

    /** SHARE-LIVE: who is live in each crew room of {@code voice-crews} (their {@code live}), and that room. */
    private static Map<String, String> crewLiveOf(JsonArray list) {
        if (list == null) {
            return Map.of();
        }
        Map<String, String> out = new HashMap<>();
        for (JsonElement e : list) {
            JsonArray rooms = e.isJsonObject() ? arr(e.getAsJsonObject(), "rooms") : null;
            if (rooms == null) {
                continue;
            }
            for (JsonElement r : rooms) {
                if (!r.isJsonObject()) {
                    continue;
                }
                String room = id(r.getAsJsonObject(), "id");
                JsonArray who = arr(r.getAsJsonObject(), "people");
                if (room.isEmpty() || who == null) {
                    continue;
                }
                for (JsonElement p : who) {
                    if (p.isJsonObject() && Protocol.bool(p.getAsJsonObject(), "live", false)
                        && out.size() < MAX_PEOPLE) {
                        String person = id(p.getAsJsonObject(), "id");
                        if (!person.isEmpty()) {
                            out.putIfAbsent(person, room);
                        }
                    }
                }
            }
        }
        return Collections.unmodifiableMap(out);
    }

    private void putSpeaking(JsonObject frame) {
        if (room == null) {
            return;
        }
        Set<String> ids = new HashSet<>(strings(arr(frame, "ids"), MAX_PEOPLE, MAX_ID));
        List<Person> people = new ArrayList<>(room.people.size());
        for (Person p : room.people) {
            people.add(p.speaking(ids.contains(p.id)));
        }
        room = new Room(room.id, room.kind, room.name, room.general, room.crew, room.phase, room.max,
            room.me.talking(Protocol.bool(frame, "me", false)), Collections.unmodifiableList(people), room.ringing);
    }

    private static Named named(JsonObject o) {
        return new Named(id(o, "id"), name(o, "name"));
    }

    /** {@code voice-crews}' list (V21): crews with an id and a chat, rooms with an id, people with an id. */
    private static List<CrewRooms> crewsOf(JsonArray list) {
        if (list == null) {
            return List.of();
        }
        List<CrewRooms> out = new ArrayList<>();
        for (JsonElement e : list) {
            if (!e.isJsonObject() || out.size() >= MAX_CREWS) {
                continue;
            }
            JsonObject c = e.getAsJsonObject();
            String crew = id(c, "crew");
            String conv = id(c, "conv");
            if (crew.isEmpty() || conv.isEmpty()) {
                continue;
            }
            List<CrewRoom> rooms = new ArrayList<>();
            JsonArray roomList = arr(c, "rooms");
            if (roomList != null) {
                for (JsonElement r : roomList) {
                    if (!r.isJsonObject() || rooms.size() >= MAX_CREW_ROOMS) {
                        continue;
                    }
                    JsonObject o = r.getAsJsonObject();
                    String id = id(o, "id");
                    if (id.isEmpty()) {
                        continue;
                    }
                    List<Named> people = new ArrayList<>();
                    JsonArray who = arr(o, "people");
                    if (who != null) {
                        for (JsonElement p : who) {
                            if (p.isJsonObject() && people.size() < MAX_PEOPLE) {
                                Named n = named(p.getAsJsonObject());
                                if (!n.id.isEmpty()) {
                                    people.add(n);
                                }
                            }
                        }
                    }
                    boolean general = Protocol.bool(o, "general", false);
                    String name = name(o, "name");
                    int max = (int) Math.max(0, Math.min(99, Protocol.num(o, "max", 0)));
                    rooms.add(new CrewRoom(id, general || name.isEmpty() ? null : name, general,
                        Collections.unmodifiableList(people), max, Protocol.bool(o, "full", false)));
                }
            }
            out.add(new CrewRooms(crew, conv, Collections.unmodifiableList(rooms), Protocol.bool(c, "add", false)));
        }
        return Collections.unmodifiableList(out);
    }

    /** At most {@code max} strings of a list, each plain and at most {@code chars} long. */
    private static List<String> strings(JsonArray list, int max, int chars) {
        if (list == null) {
            return List.of();
        }
        List<String> out = new ArrayList<>();
        for (JsonElement e : list) {
            if (out.size() >= max) {
                break;
            }
            if (e.isJsonPrimitive() && e.getAsJsonPrimitive().isString()) {
                out.add(Protocol.plain(e.getAsString(), chars));
            }
        }
        return List.copyOf(out);
    }

    private static String name(JsonObject o, String key) {
        return Protocol.plain(Protocol.str(o, key, ""), Protocol.MAX_NAME_CHARS);
    }

    /** An id or a code word: plain, short. */
    private static String id(JsonObject o, String key) {
        return Protocol.plain(Protocol.str(o, key, ""), MAX_ID);
    }

    private static String word(JsonObject o, String key, String fallback) {
        String v = id(o, key);
        return v.isEmpty() ? fallback : v;
    }

    private static JsonObject obj(JsonObject o, String key) {
        JsonElement e = o.get(key);
        return e != null && e.isJsonObject() ? e.getAsJsonObject() : null;
    }

    private static JsonArray arr(JsonObject o, String key) {
        JsonElement e = o.get(key);
        return e != null && e.isJsonArray() ? e.getAsJsonArray() : null;
    }
}
