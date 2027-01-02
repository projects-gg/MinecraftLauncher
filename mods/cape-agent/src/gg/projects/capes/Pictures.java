package gg.projects.capes;

import java.io.ByteArrayOutputStream;
import java.io.File;
import java.io.FileInputStream;
import java.io.IOException;
import java.io.InputStream;
import java.io.OutputStream;
import java.net.InetAddress;
import java.net.ServerSocket;
import java.net.Socket;
import java.util.regex.Matcher;
import java.util.regex.Pattern;

/**
 * Hands the game the capes' pictures: it reads a texture by its address, over HTTP only. Answers on
 * this computer alone, and nothing but {@code /<cape>.png} from the launcher's folder. The game keeps
 * what it read by the address's last part, so each cape is asked for once.
 */
final class Pictures {
    private static final Pattern REQUEST = Pattern.compile("GET /([0-9a-f]{16})\\.png HTTP/1\\.[01]");
    private static final int MAX_BYTES = 64 * 1024;

    private static volatile int port;

    private Pictures() {}

    static synchronized void open(final File folder) throws IOException {
        if (port != 0) {
            return;
        }
        final ServerSocket server = new ServerSocket(0, 50, InetAddress.getByName("127.0.0.1"));
        Thread thread = new Thread("Projects crew cape pictures") {
            @Override
            public void run() {
                while (!server.isClosed()) {
                    try {
                        Socket socket = server.accept();
                        try {
                            socket.setSoTimeout(2_000);
                            answer(socket, folder);
                        } finally {
                            socket.close();
                        }
                    } catch (IOException next) {
                        // That picture is missing; the next one may not be.
                    }
                }
            }
        };
        thread.setDaemon(true);
        thread.start();
        port = server.getLocalPort();
    }

    static String url(String cape) {
        return "http://127.0.0.1:" + port + "/" + cape + ".png";
    }

    private static void answer(Socket socket, File folder) throws IOException {
        InputStream in = socket.getInputStream();
        StringBuilder head = new StringBuilder();
        // The whole head is read: closing a socket with unread bytes resets it.
        while (head.length() < 8_192 && head.indexOf("\r\n\r\n") < 0) {
            int next = in.read();
            if (next < 0) {
                break;
            }
            head.append((char) next);
        }
        int line = head.indexOf("\r\n");
        Matcher request = REQUEST.matcher(line < 0 ? "" : head.substring(0, line));
        byte[] picture = request.matches() ? read(new File(folder, request.group(1) + ".png")) : null;
        OutputStream out = socket.getOutputStream();
        String status = picture == null ? "404 Not Found" : "200 OK";
        int length = picture == null ? 0 : picture.length;
        out.write(
                ("HTTP/1.1 " + status + "\r\nContent-Type: image/png\r\nContent-Length: " + length
                                + "\r\nConnection: close\r\n\r\n")
                        .getBytes("US-ASCII"));
        if (picture != null) {
            out.write(picture);
        }
        out.flush();
    }

    private static byte[] read(File file) throws IOException {
        if (!file.isFile() || file.length() > MAX_BYTES) {
            return null;
        }
        InputStream in = new FileInputStream(file);
        try {
            ByteArrayOutputStream bytes = new ByteArrayOutputStream();
            byte[] part = new byte[4_096];
            for (int read = in.read(part); read >= 0; read = in.read(part)) {
                bytes.write(part, 0, read);
            }
            return bytes.toByteArray();
        } finally {
            in.close();
        }
    }
}
