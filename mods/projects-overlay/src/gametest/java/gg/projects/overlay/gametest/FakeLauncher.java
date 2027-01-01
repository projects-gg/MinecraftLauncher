package gg.projects.overlay.gametest;

import com.google.gson.JsonObject;
import com.google.gson.JsonParser;
import java.io.BufferedReader;
import java.io.IOException;
import java.io.InputStreamReader;
import java.io.OutputStream;
import java.net.InetAddress;
import java.net.ServerSocket;
import java.net.Socket;
import java.nio.charset.StandardCharsets;
import java.util.List;
import java.util.concurrent.CopyOnWriteArrayList;

/**
 * A launcher for a test: listens where {@code -Dprojects.overlay.port} says, greets the game once it says hello and sends
 * it the frames the test gives. What the game sends back is kept. Without one the mod runs as it does while the launcher
 * is away, which is what the other tests want: open it last and close it.
 */
final class FakeLauncher implements AutoCloseable {
    private static final String WELCOME = "{\"t\":\"welcome\",\"proto\":1,\"launcher\":\"gametest\","
        + "\"me\":{\"name\":\"KumPasta\"},\"dnd\":false,\"reducedMotion\":false,\"lang\":\"tr\","
        + "\"features\":[\"friends\",\"chat\",\"calls\"]}";

    private final ServerSocket server;
    private final List<JsonObject> frames = new CopyOnWriteArrayList<>();
    private volatile Socket game;

    FakeLauncher() {
        try {
            server = new ServerSocket(Integer.getInteger("projects.overlay.port", 47652), 1,
                InetAddress.getByAddress(new byte[] {127, 0, 0, 1}));
        } catch (IOException e) {
            throw new IllegalStateException(e);
        }
        Thread thread = new Thread(this::serve, "Fake launcher");
        thread.setDaemon(true);
        thread.start();
    }

    /** The game said hello and was greeted. */
    boolean greeted() {
        return game != null;
    }

    /** What the game sent, oldest first, its hello included. */
    List<JsonObject> frames() {
        return List.copyOf(frames);
    }

    void send(String json) {
        try {
            write(game, json);
        } catch (IOException e) {
            throw new IllegalStateException(e);
        }
    }

    private void serve() {
        while (!server.isClosed()) {
            try (Socket socket = server.accept()) {
                BufferedReader lines = new BufferedReader(
                    new InputStreamReader(socket.getInputStream(), StandardCharsets.UTF_8));
                for (String line; (line = lines.readLine()) != null; ) {
                    JsonObject frame = JsonParser.parseString(line).getAsJsonObject();
                    frames.add(frame);
                    if (frame.get("t").getAsString().equals("hello")) {
                        write(socket, WELCOME);
                        game = socket;
                    }
                }
            } catch (IOException gone) {
                // The game or the test closed it.
            }
            game = null;
        }
    }

    private static void write(Socket socket, String json) throws IOException {
        OutputStream out = socket.getOutputStream();
        out.write((json + "\n").getBytes(StandardCharsets.UTF_8));
        out.flush();
    }

    @Override
    public void close() {
        try {
            Socket socket = game;
            server.close();
            if (socket != null) {
                socket.close();
            }
        } catch (IOException e) {
            throw new IllegalStateException(e);
        }
    }
}
