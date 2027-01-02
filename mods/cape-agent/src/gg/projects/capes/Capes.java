package gg.projects.capes;

import java.io.BufferedReader;
import java.io.File;
import java.io.FileInputStream;
import java.io.IOException;
import java.io.InputStreamReader;
import java.lang.reflect.Method;
import java.security.MessageDigest;
import java.util.Collections;
import java.util.HashMap;
import java.util.Locale;
import java.util.Map;
import java.util.UUID;
import java.util.concurrent.ConcurrentHashMap;
import java.util.regex.Pattern;

/**
 * Who wears which cape, from the folder the launcher keeps: {@code list} has a line for every player
 * ({@code <name's digest> <cape>}), {@code <cape>.png} are the capes. The launcher reads the list
 * from the friends service; a new one is noticed here within {@link #LOOK_MS}.
 *
 * <p>The methods the game calls do no work on files or the network: a game draws every player head
 * through them.
 */
final class Capes {
    private static final long LOOK_MS = 10_000;
    private static final Pattern LINE = Pattern.compile("([0-9a-f]{16}) ([0-9a-f]{16})");
    private static final Pattern NAME = Pattern.compile("[A-Za-z0-9_]{3,16}");
    private static final String NONE = "";
    /** Between a texture property's name and the cape it was given ({@link #packed}). */
    private static final char MARK = '\n';
    /** {@code {}} in Base64: a player without any texture. */
    private static final String NO_TEXTURES = "e30=";

    private static File folder;
    private static volatile Map<String, String> who = Collections.emptyMap();
    /** Names already looked up in {@link #who}. */
    private static volatile Map<String, String> known = new ConcurrentHashMap<String, String>();

    private Capes() {}

    static void start(File in) {
        folder = in;
        Thread thread = new Thread("Projects crew capes") {
            @Override
            public void run() {
                long seen = 0;
                while (true) {
                    try {
                        File list = new File(folder, "list");
                        long now = list.lastModified() ^ (list.length() << 20);
                        if (now != seen) {
                            seen = now;
                            read(list);
                        }
                        Thread.sleep(LOOK_MS);
                    } catch (InterruptedException stop) {
                        return;
                    } catch (Throwable again) {
                        seen = 0;
                        try {
                            Thread.sleep(LOOK_MS);
                        } catch (InterruptedException stop) {
                            return;
                        }
                    }
                }
            }
        };
        thread.setDaemon(true);
        thread.setPriority(Thread.MIN_PRIORITY);
        thread.start();
    }

    private static void read(File list) throws IOException {
        Map<String, String> next = new HashMap<String, String>();
        if (list.isFile()) {
            BufferedReader in =
                    new BufferedReader(new InputStreamReader(new FileInputStream(list), "US-ASCII"));
            try {
                for (String line = in.readLine(); line != null; line = in.readLine()) {
                    java.util.regex.Matcher entry = LINE.matcher(line);
                    if (entry.matches()) {
                        next.put(entry.group(1), entry.group(2));
                    }
                }
            } finally {
                in.close();
            }
        }
        if (!next.isEmpty()) {
            Pictures.open(folder);
        }
        who = next;
        known = new ConcurrentHashMap<String, String>();
    }

    /** The cape of the player of this name, or null. */
    private static String cape(Object profile) throws Exception {
        Map<String, String> list = who;
        if (list.isEmpty()) {
            return null;
        }
        String name = (String) either(profile, "name", "getName");
        if (name == null) {
            return null;
        }
        Map<String, String> names = known;
        String cape = names.get(name);
        if (cape == null) {
            cape = NAME.matcher(name).matches() ? list.get(digest(name)) : null;
            if (cape == null) {
                cape = NONE;
            }
            names.put(name, cape);
        }
        return cape.isEmpty() ? null : cape;
    }

    /** The launcher's digest of a name ({@code pl_cape::name_key}). */
    static String digest(String name) throws Exception {
        byte[] sum =
                MessageDigest.getInstance("SHA-256")
                        .digest(("projects-cape:" + name.toLowerCase(Locale.ROOT)).getBytes("UTF-8"));
        StringBuilder text = new StringBuilder(16);
        for (int i = 0; i < 8; i++) {
            text.append(String.format("%02x", sum[i]));
        }
        return text.toString();
    }

    /**
     * {@code getTextures(profile, requireSecure)}, Minecraft 1.7.6 to 1.20.2.
     *
     * <p>A player whose profile came without textures is asked about a second time once the game read
     * the profile from Mojang, but only while the first answer is empty: it stays empty for a real
     * account, or the player's own skin would be missing in singleplayer.
     */
    static Object textures(Map<?, ?> textures, Object profile, boolean secure) throws Exception {
        String cape = cape(profile);
        if (cape == null || textures == null) {
            return textures;
        }
        if (textures.isEmpty() && secure && !hasTextures(profile)) {
            UUID id = (UUID) either(profile, "id", "getId");
            if (id != null && id.version() == 4) {
                return textures;
            }
        }
        Class<?> type = sibling(profile, "minecraft.MinecraftProfileTexture$Type");
        Map<Object, Object> worn = new HashMap<Object, Object>(textures);
        for (Object kind : type.getEnumConstants()) {
            if (kind.toString().equals("CAPE")) {
                worn.put(kind, texture(profile, cape));
            } else if (kind.toString().equals("ELYTRA")) {
                // Without one of its own an elytra is the cape's.
                worn.remove(kind);
            }
        }
        return worn;
    }

    private static boolean hasTextures(Object profile) throws Exception {
        Object properties = either(profile, "properties", "getProperties");
        return (Boolean)
                method(properties.getClass(), "containsKey", Object.class).invoke(properties, "textures");
    }

    /**
     * {@code getPackedTextures(profile)}, Minecraft 1.20.3 on: the game keeps a player's look by this
     * property and unpacks it later without the player, so the cape goes along in its name (its value
     * is signed). Two players of one skin stay apart, and a new cape is a new look.
     */
    static Object packed(Object property, Object profile) throws Exception {
        String cape = cape(profile);
        if (cape == null) {
            return property;
        }
        Class<?> type = sibling(profile, "properties.Property");
        String name = property == null ? "textures" : (String) method(type, "name").invoke(property);
        Object value = property == null ? NO_TEXTURES : method(type, "value").invoke(property);
        Object signature = property == null ? null : method(type, "signature").invoke(property);
        return type.getConstructor(String.class, String.class, String.class)
                .newInstance(name + MARK + cape, value, signature);
    }

    /** {@code unpackTextures(property)}, with the cape {@link #packed} put into its name. */
    static Object unpacked(Object textures, Object property) throws Exception {
        String name = (String) method(property.getClass(), "name").invoke(property);
        int mark = name.indexOf(MARK);
        if (mark < 0 || textures == null) {
            return textures;
        }
        Class<?> type = textures.getClass();
        Class<?> texture = sibling(property, "minecraft.MinecraftProfileTexture");
        Object state = method(type, "signatureState").invoke(textures);
        return type.getConstructor(texture, texture, texture, state.getClass())
                .newInstance(
                        method(type, "skin").invoke(textures),
                        texture(property, name.substring(mark + 1)),
                        null,
                        state);
    }

    private static Object texture(Object near, String cape) throws Exception {
        return sibling(near, "minecraft.MinecraftProfileTexture")
                .getConstructor(String.class, Map.class)
                .newInstance(Pictures.url(cape), null);
    }

    /** A class of the authlib {@code near} is from. */
    private static Class<?> sibling(Object near, String name) throws ClassNotFoundException {
        return Class.forName("com.mojang.authlib." + name, true, near.getClass().getClassLoader());
    }

    /** What {@code of} answers by its name as a record, or by its older one. */
    private static Object either(Object of, String record, String older) throws Exception {
        Method method;
        try {
            method = method(of.getClass(), record);
        } catch (NoSuchMethodException old) {
            method = method(of.getClass(), older);
        }
        return method.invoke(of);
    }

    private static final Map<String, Method> METHODS = new ConcurrentHashMap<String, Method>();

    private static Method method(Class<?> of, String name, Class<?>... arguments)
            throws NoSuchMethodException {
        String key = of.getName() + "." + name;
        Method method = METHODS.get(key);
        if (method == null || method.getDeclaringClass().getClassLoader() != of.getClassLoader()) {
            method = of.getMethod(name, arguments);
            METHODS.put(key, method);
        }
        return method;
    }
}
