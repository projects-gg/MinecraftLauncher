package gg.projects.capes;

import java.io.ByteArrayOutputStream;
import java.io.DataInputStream;
import java.io.ByteArrayInputStream;
import java.io.DataOutputStream;
import java.io.IOException;
import java.lang.instrument.ClassFileTransformer;
import java.security.ProtectionDomain;
import java.util.ArrayList;
import java.util.List;

/**
 * Puts {@link Hook} behind the methods of Mojang's authlib that say which textures a player wears. The
 * library is not obfuscated and its methods have had two shapes since Minecraft 1.7.6, so this is the
 * same in every version and under every mod loader.
 *
 * <p>A method is renamed and a new one of its name calls it and hands the answer to the hook. The new
 * one has no branch, so it needs no stack map, and nothing else in the class is touched: no library
 * for class files is needed. A class that does not look as expected is left as it is.
 */
final class Patch implements ClassFileTransformer {
    private static final String AUTHLIB = "com/mojang/authlib/";
    private static final String PROFILE = "L" + AUTHLIB + "GameProfile;";
    private static final String PROPERTY = AUTHLIB + "properties/Property";
    private static final String TEXTURES = AUTHLIB + "minecraft/MinecraftProfileTextures";

    /** Name, descriptor and what it answers, of each method that is wrapped. */
    private static final String[][] METHODS = {
        {"getTextures", "(" + PROFILE + "Z)Ljava/util/Map;", "java/util/Map"},
        {"getPackedTextures", "(" + PROFILE + ")L" + PROPERTY + ";", PROPERTY},
        {"unpackTextures", "(L" + PROPERTY + ";)L" + TEXTURES + ";", TEXTURES},
    };

    @Override
    public byte[] transform(
            ClassLoader loader, String name, Class<?> redefined, ProtectionDomain domain, byte[] bytes) {
        if (!(AUTHLIB + "yggdrasil/YggdrasilMinecraftSessionService").equals(name)
                && !(AUTHLIB + "services/MinecraftServicesSessionService").equals(name)) {
            return null;
        }
        try {
            return patched(bytes);
        } catch (Throwable ignored) {
            return null;
        }
    }

    /** The class with its methods wrapped, or null when it has none of them. */
    static byte[] patched(byte[] bytes) throws IOException {
        DataInputStream in = new DataInputStream(new ByteArrayInputStream(bytes));
        in.readInt();
        in.readInt();
        int constants = in.readUnsignedShort();
        String[] texts = new String[constants];
        int[] classNames = new int[constants];
        for (int i = 1; i < constants; i++) {
            int tag = in.readUnsignedByte();
            switch (tag) {
                case 1:
                    texts[i] = in.readUTF();
                    break;
                case 7:
                    classNames[i] = in.readUnsignedShort();
                    break;
                case 8:
                case 16:
                case 19:
                case 20:
                    in.readShort();
                    break;
                case 15:
                    in.readByte();
                    in.readShort();
                    break;
                case 3:
                case 4:
                case 9:
                case 10:
                case 11:
                case 12:
                case 17:
                case 18:
                    in.readInt();
                    break;
                case 5:
                case 6:
                    in.readLong();
                    i++;
                    break;
                default:
                    throw new IOException("constant " + tag);
            }
        }
        int poolEnd = bytes.length - in.available();
        in.readShort();
        String self = texts[classNames[in.readUnsignedShort()]];
        in.readShort();
        int interfaces = in.readUnsignedShort();
        for (int i = 0; i < interfaces; i++) {
            in.readShort();
        }
        int fields = in.readUnsignedShort();
        for (int i = 0; i < fields; i++) {
            in.readShort();
            in.readInt();
            attributes(in);
        }
        int methodsAt = bytes.length - in.available();
        int methods = in.readUnsignedShort();

        Pool pool = new Pool(constants);
        List<int[]> renamed = new ArrayList<int[]>();
        ByteArrayOutputStream added = new ByteArrayOutputStream();
        for (int i = 0; i < methods; i++) {
            in.readShort();
            int nameAt = bytes.length - in.available();
            String name = texts[in.readUnsignedShort()];
            String descriptor = texts[in.readUnsignedShort()];
            attributes(in);
            for (String[] method : METHODS) {
                if (method[0].equals(name) && method[1].equals(descriptor)) {
                    String original = "projects$" + name;
                    renamed.add(new int[] {nameAt, pool.text(original)});
                    wrapper(new DataOutputStream(added), pool, self, original, method);
                }
            }
        }
        if (renamed.isEmpty()) {
            return null;
        }

        byte[] body = bytes.clone();
        for (int[] change : renamed) {
            short16(body, change[0], change[1]);
        }
        short16(body, 8, pool.next);
        short16(body, methodsAt, methods + renamed.size());
        int methodsEnd = bytes.length - in.available();
        ByteArrayOutputStream out = new ByteArrayOutputStream(bytes.length + 1024);
        out.write(body, 0, poolEnd);
        pool.bytes.writeTo(out);
        out.write(body, poolEnd, methodsEnd - poolEnd);
        added.writeTo(out);
        out.write(body, methodsEnd, body.length - methodsEnd);
        return out.toByteArray();
    }

    /**
     * <pre>
     * public R name(A a[, boolean b]) {
     *   Object[] call = {this.original(a[, b]), a[, b]};
     *   return (R) ((Function) ClassLoader.getSystemClassLoader().loadClass(HOOK).newInstance()).apply(call);
     * }
     * </pre>
     */
    private static void wrapper(
            DataOutputStream out, Pool pool, String self, String original, String[] method)
            throws IOException {
        boolean flag = method[1].contains("Z)");
        ByteArrayOutputStream bytes = new ByteArrayOutputStream();
        DataOutputStream code = new DataOutputStream(bytes);
        call(code, 0xb8, pool.method("java/lang/ClassLoader", "getSystemClassLoader", "()Ljava/lang/ClassLoader;"));
        code.writeByte(0x13); // ldc_w
        code.writeShort(pool.string("gg.projects.capes.Hook"));
        call(code, 0xb6, pool.method("java/lang/ClassLoader", "loadClass", "(Ljava/lang/String;)Ljava/lang/Class;"));
        call(code, 0xb6, pool.method("java/lang/Class", "newInstance", "()Ljava/lang/Object;"));
        code.writeByte(0xc0); // checkcast
        code.writeShort(pool.type("java/util/function/Function"));
        code.writeByte(flag ? 0x06 : 0x05); // iconst_3, iconst_2
        code.writeByte(0xbd); // anewarray
        code.writeShort(pool.type("java/lang/Object"));
        code.writeByte(0x59); // dup
        code.writeByte(0x03); // iconst_0
        code.writeByte(0x2a); // aload_0
        code.writeByte(0x2b); // aload_1
        if (flag) {
            code.writeByte(0x1c); // iload_2
        }
        call(code, 0xb6, pool.method(self, original, method[1]));
        code.writeByte(0x53); // aastore
        code.writeByte(0x59);
        code.writeByte(0x04); // iconst_1
        code.writeByte(0x2b);
        code.writeByte(0x53);
        if (flag) {
            code.writeByte(0x59);
            code.writeByte(0x05); // iconst_2
            code.writeByte(0x1c);
            call(code, 0xb8, pool.method("java/lang/Boolean", "valueOf", "(Z)Ljava/lang/Boolean;"));
            code.writeByte(0x53);
        }
        code.writeByte(0xb9); // invokeinterface
        code.writeShort(pool.interfaceMethod("java/util/function/Function", "apply", "(Ljava/lang/Object;)Ljava/lang/Object;"));
        code.writeByte(2);
        code.writeByte(0);
        code.writeByte(0xc0);
        code.writeShort(pool.type(method[2]));
        code.writeByte(0xb0); // areturn

        out.writeShort(0x0001); // public
        out.writeShort(pool.text(method[0]));
        out.writeShort(pool.text(method[1]));
        out.writeShort(1);
        out.writeShort(pool.text("Code"));
        out.writeInt(12 + bytes.size());
        out.writeShort(7); // function, array, array, index, this, a, b
        out.writeShort(flag ? 3 : 2);
        out.writeInt(bytes.size());
        bytes.writeTo(out);
        out.writeShort(0);
        out.writeShort(0);
    }

    private static void call(DataOutputStream code, int opcode, int method) throws IOException {
        code.writeByte(opcode);
        code.writeShort(method);
    }

    private static void attributes(DataInputStream in) throws IOException {
        int count = in.readUnsignedShort();
        for (int i = 0; i < count; i++) {
            in.readShort();
            int length = in.readInt();
            if (length < 0 || in.skipBytes(length) != length) {
                throw new IOException("attribute of " + length);
            }
        }
    }

    private static void short16(byte[] bytes, int at, int value) {
        bytes[at] = (byte) (value >>> 8);
        bytes[at + 1] = (byte) value;
    }

    /** The constants added after the class's own. */
    private static final class Pool {
        final ByteArrayOutputStream bytes = new ByteArrayOutputStream();
        private final DataOutputStream out = new DataOutputStream(bytes);
        int next;

        Pool(int next) {
            this.next = next;
        }

        private int added() throws IOException {
            if (next >= 65_535) {
                throw new IOException("too many constants");
            }
            return next++;
        }

        int text(String value) throws IOException {
            out.writeByte(1);
            out.writeUTF(value);
            return added();
        }

        int type(String name) throws IOException {
            return pointer(7, text(name));
        }

        int string(String value) throws IOException {
            return pointer(8, text(value));
        }

        private int pointer(int tag, int to) throws IOException {
            out.writeByte(tag);
            out.writeShort(to);
            return added();
        }

        private int pair(int tag, int first, int second) throws IOException {
            out.writeByte(tag);
            out.writeShort(first);
            out.writeShort(second);
            return added();
        }

        int method(String owner, String name, String descriptor) throws IOException {
            return pair(10, type(owner), pair(12, text(name), text(descriptor)));
        }

        int interfaceMethod(String owner, String name, String descriptor) throws IOException {
            return pair(11, type(owner), pair(12, text(name), text(descriptor)));
        }
    }
}
