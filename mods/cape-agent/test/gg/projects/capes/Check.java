package gg.projects.capes;

import java.io.ByteArrayOutputStream;
import java.io.File;
import java.io.FileOutputStream;
import java.io.InputStream;
import java.lang.reflect.Constructor;
import java.net.HttpURLConnection;
import java.net.Proxy;
import java.net.URL;
import java.net.URLClassLoader;
import java.nio.charset.Charset;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.Base64;
import java.util.List;
import java.util.Map;
import java.util.UUID;

/**
 * The agent in front of one of Mojang's authlibs (scripts/release/cape-agent.mjs test): started with
 * {@code -javaagent}, the library loaded by a class loader of its own, as the mod loaders do, and
 * asked what the game asks. The agent's folder holds the capes of Tilki_42 and Kurt.
 *
 * <p>{@code java -javaagent:<folder>/agent.jar -cp <tests> gg.projects.capes.Check <folder> <library>...}
 */
public final class Check {
    private static final String FOX = "00000000000000aa";
    private static final String WOLF = "00000000000000bb";
    private static final String SKIN = "http://textures.minecraft.net/texture/abc123";
    private static final UUID OFFLINE = UUID.nameUUIDFromBytes(new byte[] {1});
    private static final UUID REAL = new UUID(0x0000000000004000L, 0x8000000000000000L);

    private static ClassLoader library;
    private static Object service;
    private static File folder;
    private static int checks;

    public static void main(String[] args) throws Exception {
        folder = new File(args[0]);
        List<URL> urls = new ArrayList<URL>();
        for (String path : Arrays.asList(args).subList(1, args.length)) {
            urls.add(new File(path).toURI().toURL());
        }
        library = new URLClassLoader(urls.toArray(new URL[0]), ClassLoader.getSystemClassLoader().getParent());
        service = service();
        // The list is read beside the game's start.
        Thread.sleep(500);

        // A skin set by a server's plugin is signed for another player: the cape follows the name.
        String shared = textures("BaskaBiri");
        Object fox = profile(OFFLINE, "Tilki_42", shared);
        same(SKIN, url(fox, "SKIN"));
        cape(FOX, fox);
        cape(WOLF, profile(OFFLINE, "KURT", shared));
        Object nobody = profile(OFFLINE, "Baskasi", shared);
        same(SKIN, url(nobody, "SKIN"));
        same(null, url(nobody, "CAPE"));

        // No textures at all.
        cape(FOX, profile(OFFLINE, "Tilki_42", null));
        same(null, url(profile(OFFLINE, "Tilki_42", null), "SKIN"));
        same(null, url(profile(OFFLINE, "Baskasi", null), "CAPE"));
        // Names other servers give their figures.
        same(null, url(profile(OFFLINE, "§6Tilki 42", null), "CAPE"));
        same(null, url(profile(OFFLINE, "", null), "CAPE"));

        // A cape and an elytra of Mojang's give way to the crew's cape.
        String own = textures("Tilki_42", "CAPE", "ELYTRA");
        cape(FOX, profile(OFFLINE, "Tilki_42", own));
        same(null, url(profile(OFFLINE, "Tilki_42", own), "ELYTRA"));
        same(SKIN + "CAPE", url(profile(OFFLINE, "Baskasi", own), "CAPE"));

        if (older()) {
            // The game reads a real account's profile itself while the first answer is empty.
            Object self = profile(REAL, "Tilki_42", null);
            same(true, asked(self, true).isEmpty());
            same(1, asked(self, false).size());
        } else {
            // A property without a cape is the game's own, and a cape is a look of its own.
            same("textures", call(packed(nobody), "name"));
            same(false, packed(fox).equals(packed(profile(OFFLINE, "KURT", shared))));
            same(true, packed(fox).equals(packed(profile(OFFLINE, "Tilki_42", shared))));
            same("SIGNED", state(profile(OFFLINE, "Tilki_42", null)));
            same(state(nobody), state(fox));
        }

        // The launcher wrote a new list: the fox left the crew, the other player joined it.
        if (Boolean.getBoolean("check.newList")) {
            FileOutputStream out = new FileOutputStream(new File(folder, "list"));
            out.write((Capes.digest("Baskasi") + " " + FOX + "\n").getBytes("US-ASCII"));
            out.close();
            Thread.sleep(11_000);
            same(null, url(profile(OFFLINE, "Tilki_42", shared), "CAPE"));
            cape(FOX, profile(OFFLINE, "Baskasi", shared));
        }
        System.out.println(checks + " checks");
    }

    private static boolean older() {
        try {
            Class.forName("com.mojang.authlib.minecraft.MinecraftProfileTextures", false, library);
            return false;
        } catch (ClassNotFoundException old) {
            return true;
        }
    }

    private static Object service() throws Exception {
        try {
            Class<?> discovery = type("services.MinecraftServicesDiscoveryService");
            Object made;
            try {
                made = discovery.getMethod("create", Proxy.class, String.class).invoke(null, Proxy.NO_PROXY, "26.4");
            } catch (NoSuchMethodException first) {
                made = discovery.getMethod("create", Proxy.class).invoke(null, Proxy.NO_PROXY);
            }
            return call(made, "createMinecraftSessionService");
        } catch (ClassNotFoundException older) {
            Class<?> authentication = type("yggdrasil.YggdrasilAuthenticationService");
            Object made;
            try {
                made = authentication.getConstructor(Proxy.class).newInstance(Proxy.NO_PROXY);
            } catch (NoSuchMethodException oldest) {
                made = authentication.getConstructor(Proxy.class, String.class).newInstance(Proxy.NO_PROXY, "x");
            }
            return call(made, "createMinecraftSessionService");
        }
    }

    private static Class<?> type(String name) throws ClassNotFoundException {
        return Class.forName("com.mojang.authlib." + name, true, library);
    }

    private static Object call(Object on, String name) throws Exception {
        return on.getClass().getMethod(name).invoke(on);
    }

    private static String textures(String owner, String... more) {
        StringBuilder json = new StringBuilder("{\"timestamp\":1,\"profileId\":\"00000000000040008000000000000001\",");
        json.append("\"profileName\":\"").append(owner).append("\",\"textures\":{\"SKIN\":{\"url\":\"").append(SKIN);
        json.append("\"}");
        for (String kind : more) {
            json.append(",\"").append(kind).append("\":{\"url\":\"").append(SKIN).append(kind).append("\"}");
        }
        return Base64.getEncoder().encodeToString(json.append("}}").toString().getBytes(Charset.forName("UTF-8")));
    }

    private static Object profile(UUID id, String name, String textures) throws Exception {
        Class<?> type = type("GameProfile");
        Class<?> property = type("properties.Property");
        Object worn = textures == null
                ? null
                : property.getConstructor(String.class, String.class).newInstance("textures", textures);
        try {
            Class<?> map = type("properties.PropertyMap");
            Class<?> multimap = Class.forName("com.google.common.collect.Multimap", true, library);
            Constructor<?> maker = type.getConstructor(UUID.class, String.class, map);
            Object some = Class.forName("com.google.common.collect.HashMultimap", true, library).getMethod("create").invoke(null);
            if (worn != null) {
                multimap.getMethod("put", Object.class, Object.class).invoke(some, "textures", worn);
            }
            return maker.newInstance(id, name, map.getConstructor(multimap).newInstance(some));
        } catch (NoSuchMethodException older) {
            Object profile = type.getConstructor(UUID.class, String.class).newInstance(id, name);
            if (worn != null) {
                Object properties = call(profile, "getProperties");
                properties.getClass().getMethod("put", Object.class, Object.class).invoke(properties, "textures", worn);
            }
            return profile;
        }
    }

    private static Map<?, ?> asked(Object profile, boolean secure) throws Exception {
        return (Map<?, ?>) service.getClass().getMethod("getTextures", type("GameProfile"), boolean.class)
                .invoke(service, profile, secure);
    }

    private static Object packed(Object profile) throws Exception {
        return service.getClass().getMethod("getPackedTextures", type("GameProfile")).invoke(service, profile);
    }

    private static Object unpacked(Object profile) throws Exception {
        Object property = packed(profile);
        return property == null
                ? null
                : service.getClass().getMethod("unpackTextures", type("properties.Property")).invoke(service, property);
    }

    private static String state(Object profile) throws Exception {
        return String.valueOf(call(unpacked(profile), "signatureState"));
    }

    /** The address of a player's skin, cape or elytra as the game gets it. */
    private static String url(Object profile, String kind) throws Exception {
        Object texture = null;
        if (older()) {
            for (Map.Entry<?, ?> entry : asked(profile, false).entrySet()) {
                // An authlib from before the elytra reads its texture without a kind.
                if (kind.equals(String.valueOf(entry.getKey()))) {
                    texture = entry.getValue();
                }
            }
        } else {
            Object textures = unpacked(profile);
            texture = textures == null ? null : call(textures, kind.toLowerCase(java.util.Locale.ROOT));
        }
        return texture == null ? null : (String) call(texture, "getUrl");
    }

    private static void cape(String cape, Object profile) throws Exception {
        String url = url(profile, "CAPE");
        same(true, url != null && url.matches("http://127\\.0\\.0\\.1:[0-9]+/" + cape + "\\.png"));
        HttpURLConnection connection = (HttpURLConnection) new URL(url).openConnection(Proxy.NO_PROXY);
        same(200, connection.getResponseCode());
        ByteArrayOutputStream read = new ByteArrayOutputStream();
        InputStream in = connection.getInputStream();
        for (int next = in.read(); next >= 0; next = in.read()) {
            read.write(next);
        }
        same(cape, read.toString("US-ASCII"));
        HttpURLConnection other =
                (HttpURLConnection) new URL(url.replace(cape + ".png", "list")).openConnection(Proxy.NO_PROXY);
        same(404, other.getResponseCode());
    }

    private static void same(Object wanted, Object got) {
        checks++;
        if (wanted == null ? got != null : !wanted.equals(got)) {
            throw new AssertionError("check " + checks + ": wanted " + wanted + ", got " + got);
        }
    }
}
