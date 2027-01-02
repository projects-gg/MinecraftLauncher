package gg.projects.overlay;

import com.google.gson.JsonObject;
import com.mojang.blaze3d.platform.InputConstants;
import com.mojang.blaze3d.platform.cursor.CursorTypes;
import gg.projects.overlay.bridge.BridgeClient;
import gg.projects.overlay.bridge.BridgeConfig;
import gg.projects.overlay.bridge.Protocol;
import gg.projects.overlay.capes.Capes;
import gg.projects.overlay.chat.ChatEmojiBar;
import gg.projects.overlay.compat.Compat;
import gg.projects.overlay.compat.GuiCompat;
import gg.projects.overlay.connect.Connector;
import gg.projects.overlay.connect.MinecraftGame;
import gg.projects.overlay.connect.Route;
import gg.projects.overlay.connect.RouteMessages;
import gg.projects.overlay.connect.RoutePayload;
import gg.projects.overlay.connect.ServerTarget;
import gg.projects.overlay.connect.WorldResume;
import gg.projects.overlay.emoji.EmojiState;
import gg.projects.overlay.host.HostController;
import gg.projects.overlay.host.HostGate;
import gg.projects.overlay.keys.KeyHint;
import gg.projects.overlay.keys.Laptop;
import gg.projects.overlay.keys.PressLatch;
import gg.projects.overlay.keys.TextFocus;
import gg.projects.overlay.keys.TextFocusGuard;
import gg.projects.overlay.lang.Language;
import gg.projects.overlay.lang.LanguageChoice;
import gg.projects.overlay.link.CodelessLink;
import gg.projects.overlay.link.LinkMessages;
import gg.projects.overlay.link.LinkPayload;
import gg.projects.overlay.settings.OverlaySettings;
import gg.projects.overlay.settings.SettingsStore;
import gg.projects.overlay.state.OverlayState;
import gg.projects.overlay.stickers.StickerArt;
import gg.projects.overlay.toast.ToastCard;
import gg.projects.overlay.toast.ToastLayer;
import gg.projects.overlay.ui.Avatars;
import gg.projects.overlay.ui.Fonts;
import gg.projects.overlay.ui.Sounds;
import gg.projects.overlay.ui.Texts;
import gg.projects.overlay.ui.draw.Shapes;
import gg.projects.overlay.ui.panel.DiscordLinkScreen;
import gg.projects.overlay.ui.panel.HostPauseButton;
import gg.projects.overlay.ui.panel.JoinScreen;
import gg.projects.overlay.ui.panel.OverlayScreen;
import gg.projects.overlay.ui.panel.SettingsList;
import gg.projects.overlay.voice.VoiceHud;
import gg.projects.overlay.voice.VoiceState;
import gg.projects.overlay.voice.VoiceWords;
import java.util.HashMap;
import java.util.HashSet;
import java.util.List;
import java.util.Locale;
import java.util.Map;
import java.util.Objects;
import java.util.Set;
import java.util.function.Consumer;
import java.util.function.UnaryOperator;
import net.fabricmc.api.ClientModInitializer;
import net.fabricmc.fabric.api.client.event.lifecycle.v1.ClientLifecycleEvents;
import net.fabricmc.fabric.api.client.event.lifecycle.v1.ClientTickEvents;
import net.fabricmc.fabric.api.client.keymapping.v1.KeyMappingHelper;
import net.fabricmc.fabric.api.client.networking.v1.ClientPlayConnectionEvents;
import net.fabricmc.fabric.api.client.screen.v1.ScreenEvents;
import net.fabricmc.fabric.api.client.screen.v1.ScreenKeyboardEvents;
import net.fabricmc.fabric.api.client.screen.v1.ScreenMouseEvents;
import net.fabricmc.fabric.api.event.lifecycle.v1.ServerLifecycleEvents;
import net.fabricmc.fabric.api.networking.v1.ServerPlayConnectionEvents;
import net.fabricmc.loader.api.FabricLoader;
import net.minecraft.client.KeyMapping;
import net.minecraft.client.Minecraft;
import net.minecraft.client.gui.screens.ChatScreen;
import net.minecraft.client.gui.screens.PauseScreen;
import net.minecraft.client.gui.screens.Screen;
import net.minecraft.client.gui.screens.TitleScreen;
import net.minecraft.client.gui.screens.inventory.AbstractContainerScreen;
import net.minecraft.client.gui.screens.multiplayer.JoinMultiplayerScreen;
import net.minecraft.client.gui.screens.worldselection.SelectWorldScreen;
import net.minecraft.client.input.KeyEvent;
import net.minecraft.client.input.MouseButtonEvent;
import net.minecraft.client.multiplayer.ClientPacketListener;
import net.minecraft.resources.Identifier;
import org.slf4j.Logger;
import org.slf4j.LoggerFactory;

/**
 * Entry point. Without the launcher's bridge properties (another launcher, or an old Projects Launcher) the
 * mod registers nothing at all: no key, no threads, no HUD layer. With "Oyun içi katman" off and "Sohbette emoji seçici"
 * on (CHAT-EMOJI: {@code -Dprojects.overlay.panel=off}) it runs the chat's emoji picker alone ({@link #startPickerOnly}).
 * The client tweaks the launcher switched on (DIALOG-FOCUS, their own property) start first, bridge or not.
 */
public final class OverlayClient implements ClientModInitializer, ChatEmojiBar.Host {
    public static final String MOD_ID = "projects_overlay";
    /** {@code off} while the launcher's overlay switch is off and the jar is there for the emoji picker alone. */
    public static final String PANEL_PROPERTY = "projects.overlay.panel";
    /** Where "Katılın" goes for a friend on Projects. */
    public static final String PROJECTS_HOST = ServerTarget.PROJECTS_HOST;
    private static final Logger LOG = LoggerFactory.getLogger("Projects Overlay");
    /** A toast this recent decides which conversation the panel opens on. */
    private static final long RECENT_TOAST_MS = 30_000;
    /** Characters baked into the fonts' glyph pages a few at a time after a world opens. */
    private static final String WARM =
        "abcçdefgğhıijklmnoöprsştuüvyzqwxABCÇDEFGĞHIİJKLMNOÖPRSŞTUÜVYZQWX0123456789 .,:;!?'\"()-/%+…";
    private static final int WARM_PER_TICK = 18;
    /** "Yazıyor…" goes at most this often (CHAT2 §4; the launcher and the service pace it too). */
    private static final long TYPING_EVERY_MS = 4_000;

    private static volatile OverlayClient instance;

    private OverlayKey key;
    /** The chat emoji picker's key (F9 by default; CHAT-EMOJI), in both modes. */
    private EmojiKey emojiKey;
    private OverlayState state;
    private BridgeClient bridge;
    private SettingsStore settings;
    private ToastLayer toasts;
    private MinecraftGame game;
    private Connector connector;
    /** Codeless Discord linking with a Projects server (SKIN1-O). */
    private CodelessLink link;
    /** Opening the player's singleplayer world to friends (HOST1). */
    private HostController host;
    /** The launcher's "Devam et" world, opened once the title screen drew a frame (OVL-FIX); null: none. */
    private WorldResume resume;
    /**
     * The Projects sub-server the game goes on to after the lobby, until it is done; null: none. The one picked beside
     * "Doğrudan Sunucuya Bağlanın" (AUTOJOIN) at the start, later the one a crew call the player joins waits on.
     */
    private Route route;
    /** {@code projects:route} is listened to: only while a route waits. */
    private boolean hearingLobby;
    /** The friend whose world "Katılın" was pressed for, and when (the launcher's {@code connect} follows). */
    private String pendingWorld;
    private long pendingWorldAt;
    /** The friend's world the game went to with a label, and where that is (its "Katılın" hides while there). */
    private String worldFriend;
    private ServerTarget worldTarget;
    private OverlayScreen.Page lastPage = OverlayScreen.Page.CHATS;
    /** The chat picker's tab last used in this game (OVL-SOC: it opens there again; "Emoji" first). */
    private int pickerTab;
    private String lastConversation;
    private String lastToastConversation;
    private long lastToastAt;
    /** OVL-SOC2: the page a recent social card opens the panel on (its crew chat, or the friends page), and when. */
    private OverlayScreen.Page lastToastPage;
    private long lastToastPageAt;
    private boolean hadLevel;
    private int warmIndex = -1;
    private int warmScale = -1;
    private String typedIn;
    private long typedAt;
    /** The HUD draws inside the area beside the open panel this frame (render thread). */
    private boolean hudClipped;
    /** The chat's emoji picker: its switch and the server's emojis (CHAT-EMOJI). */
    private EmojiState emojis;
    /** The panel runs (else the emoji picker alone). */
    private boolean panel = true;
    /** One toggle per press of the overlay key: its held repeats neither close nor reopen the panel (F7-OPEN). */
    private final PressLatch keyLatch = new PressLatch();
    /** The keyboard may give F1 to F12 only with Fn (a laptop or a Mac; F7-OPEN): looked at once after the start. */
    private volatile boolean laptop;
    /** A Mac: its top row gives media first, and fn reaches the game (KEY-HINT, {@link KeyHint}). */
    private boolean mac = System.getProperty("os.name", "").toLowerCase(Locale.ROOT).startsWith("mac");
    /** When macOS's fn key last moved while a key hint was on screen (KEY-HINT). */
    private long macFnAt = Long.MIN_VALUE / 2;
    // ---- Voice chat (VOICE-O) ----
    /** Voice chat as the launcher shows it. */
    private final VoiceState voice = new VoiceState();
    /** The HUD's corner of who speaks. */
    private VoiceHud voiceHud;
    /** The ring whose card is up (its room), or null. */
    private String ringShown;
    /** Rings the open panel showed: their card does not come back when it closes, nor do they ring again. */
    private final Set<String> ringsSeen = new HashSet<>();
    /** When the ring's sound last played (monotonic ms; 0: at once). */
    private long ringSoundAt;
    /** The names of the people a voice press was about, for the note that says how it went. */
    private final Map<String, String> voiceNames = new HashMap<>();
    private static final String RING_KEY = "voice-ring:";
    /** A ring sounds again this often while its card is up and nothing of the launcher's rings. */
    private static final long RING_EVERY_MS = 4_000;

    @Override
    public void onInitializeClient() {
        // FREEZE: first, so that a freeze while the game loads is seen too; like the tweaks it needs nothing of the mod.
        gg.projects.overlay.freeze.FreezeWatch.start();
        // DIALOG-FOCUS: the client tweaks need nothing else of the mod (no bridge, no panel) and never stop it.
        gg.projects.overlay.tweaks.ClientTweaks.start();
        BridgeConfig config = BridgeConfig.fromSystemProperties();
        if (config == null) {
            LOG.info("Not started by Projects Launcher; the overlay stays off.");
            return;
        }
        // The overlay speaks the launcher's language from its first frame (OVL-LANG): the game starts with it, every
        // welcome names it again; an older launcher names none and the game's own language stays.
        Texts.speak(new LanguageChoice(System.getProperty(LanguageChoice.PROPERTY), Texts::gameLanguage));
        state = new OverlayState();
        resume = WorldResume.fromSystemProperty();
        // The Projects sub-server picked for this launch (AUTOJOIN), in both modes; its channel is heard only while it
        // waits for the lobby (startRoute).
        route = Route.fromSystemProperty();
        RoutePayload.registerType();
        settings = new SettingsStore(FabricLoader.getInstance().getGameDir());
        emojis = new EmojiState(EmojiState.onAtStart(System.getProperty(EmojiState.SWITCH_PROPERTY)));
        panel = !"off".equalsIgnoreCase(String.valueOf(System.getProperty(PANEL_PROPERTY)).strip());
        // One "Projects" category in the game's Controls for both keys; the emoji picker's is there in both modes.
        KeyMapping.Category category = KeyMapping.Category.register(Identifier.fromNamespaceAndPath(MOD_ID, "main"));
        emojiKey = new EmojiKey(category);
        KeyMappingHelper.registerKeyMapping(emojiKey);
        if (!panel) {
            startPickerOnly(config);
            return;
        }
        key = new OverlayKey(category);
        KeyMappingHelper.registerKeyMapping(key);
        toasts = new ToastLayer();
        GuiCompat.hudLast(Identifier.fromNamespaceAndPath(MOD_ID, "toasts"), toasts::drawHud);
        // Voice chat's corner (VOICE-O): who speaks in the player's room, top left; nothing out of a room.
        voiceHud = new VoiceHud(() -> voice, () -> settings.get().showSpeakers());
        GuiCompat.hudLast(Identifier.fromNamespaceAndPath(MOD_ID, "voice"), voiceHud::drawHud);
        // While the panel is open the game's HUD draws only beside it: the aim mark and the hotbar showed through the
        // panel at a high GUI scale (CHAT2-O2 follow-up). Everything else of the HUD stays where it is.
        GuiCompat.hudFirst(Identifier.fromNamespaceAndPath(MOD_ID, "panel_clip"), g -> {
            Minecraft mc = Minecraft.getInstance();
            int right = OverlayScreen.hudRightOf(Compat.screen(mc));
            if (right > 0) {
                g.enableScissor(0, 0, right, mc.getWindow().getGuiScaledHeight());
                hudClipped = true;
            }
        });
        GuiCompat.hudLast(Identifier.fromNamespaceAndPath(MOD_ID, "panel_clip_end"), g -> {
            if (hudClipped) {
                g.disableScissor();
                hudClipped = false;
            }
        });
        // The aim mark means nothing while the pointer is out, and a tag's bubble opens beside the panel, often right
        // over the middle of the screen where the mark sits (TEAM6-O).
        GuiCompat.crosshairWhile(() -> {
            // Nor under the codeless link question (SKIN1-O), whose card sits on the middle of the screen.
            Screen on = Compat.screen(Minecraft.getInstance());
            return OverlayScreen.hudRightOf(on) == 0 && !(on instanceof DiscordLinkScreen);
        });
        // The travel toast stays above the saving, connecting and loading screens (and the pause menu).
        ScreenEvents.AFTER_INIT.register((mc, screen, width, height) -> {
            GuiCompat.afterDraw(screen, (g, mouseX, mouseY) -> toasts.extractOverScreen(g));
            // "Devam et" (OVL-FIX): the world waits for the title screen and a frame after it, when every mod has had
            // its first frame.
            WorldResume waiting = resume;
            if (waiting != null && screen instanceof TitleScreen) {
                waiting.titleScreen(WorldResume.frames(), monotonicMs());
                GuiCompat.afterDraw(screen, (g, mouseX, mouseY) -> waiting.titleFrame());
            }
            // "Arkadaşlarınızı Çağırın" in the pause menu of a singleplayer world (HOST1, host1.md §4.8).
            if (screen instanceof PauseScreen pause && pause.showsPauseMenu()) {
                HostPauseButton.attach(this, pause);
            }
            // The chat's emoji button and its picker (CHAT-EMOJI).
            ChatEmojiBar.attach(this, screen);
            // SQOL-O: a chat (or any text box) that opens with the keyboard says so at once, before the first letters.
            lookTextFocus();
        });
        game = new MinecraftGame(this);
        connector = new Connector(game, frame -> bridge.send(frame));
        ClientTickEvents.END_CLIENT_TICK.register(this::tick);
        startRoute();

        bridge = new BridgeClient(config, version(MOD_ID), version("minecraft"),
            () -> Texts.language().helloCode(), new BridgeClient.Listener() {
                @Override
                public void onStatus(BridgeClient.Status status, String reason) {
                    Minecraft.getInstance().execute(() -> onBridgeStatus(status, reason));
                }

                @Override
                public void onFrame(JsonObject frame) {
                    Minecraft.getInstance().execute(() -> handleFrame(frame));
                }
            });
        host = new HostController(this, new HostController.View() {
            @Override
            public void changed() {
                if (Compat.screen(Minecraft.getInstance()) instanceof OverlayScreen screen) {
                    screen.hostChanged();
                }
            }

            @Override
            public void guest(String label, boolean in) {
                showHostNote(label, Texts.str(in ? "host.joined" : "host.left"), false, null, "host-guest:" + label);
            }
        });
        // The gate's key comes from the bridge token (PROTOCOL.md §7.1); the world's server reaches the session there.
        HostGate.init(config.gateKey(), host);
        ServerPlayConnectionEvents.JOIN.register((handler, sender, server) -> HostGate.joined(server, handler.player));
        ServerLifecycleEvents.SERVER_STOPPING.register(HostGate::serverStopping);
        ServerLifecycleEvents.SERVER_STOPPED.register(HostGate::serverStopped);
        link = new CodelessLink(new CodelessLink.Out() {
            @Override
            public void toServer(String json) {
                LinkPayload.send(json);
            }

            @Override
            public void toLauncher(JsonObject frame) {
                bridge.send(frame);
            }
        });
        LinkPayload.register(this::onLinkMessage);
        // The pause menu's Projects button in its bottom right corner (OVL-UX; world sharing's "Arkadaşlarınızı Çağırın"
        // takes the top right one); the overlay key and a press on a toast where the panel may open (F7-OPEN).
        ScreenEvents.AFTER_INIT.register((mc, screen, width, height) -> {
            gg.projects.overlay.ui.panel.PausePanelButton.attach(this, screen);
            attachKey(screen);
        });
        // A new connection (or the proxy moving the game to another of its servers) starts over; leaving ends the
        // question: its token means nothing anywhere else.
        ClientPlayConnectionEvents.JOIN.register((handler, sender, mc) -> mc.execute(() -> {
            leftServer();
            // A new server (a proxy's move too, Lobi to Survival) may bring its resource pack or take it away.
            ChatEmojiBar.serverChanged();
        }));
        ClientPlayConnectionEvents.DISCONNECT.register((handler, mc) -> mc.execute(this::leftServer));
        ClientLifecycleEvents.CLIENT_STARTED.register(mc -> {
            bridge.start();
            Shapes.prepare();
            // F7-OPEN: whether F1 to F12 may need Fn here, off the game's thread (a system call or a file read).
            Thread look = new Thread(() -> laptop = Laptop.detect(), "Projects Overlay keyboard");
            look.setDaemon(true);
            look.start();
        });
        ClientLifecycleEvents.CLIENT_STOPPING.register(mc -> {
            bridge.stop();
            settings.close();
        });
        instance = this;
        LOG.info("Overlay on; launcher bridge at 127.0.0.1:{}", config.port());
    }

    /**
     * The launcher's overlay switch is off and its emoji picker on (CHAT-EMOJI, E2): the mod runs the chat's emoji picker
     * alone, with what the launcher's "Devam et" needs of it (the world opened after the title screen, and its note when the
     * world is gone). No key, panel, friends' toasts, pause menu button, world sharing or linking; the launcher counts the
     * game as not connected and tells it only its words, the emojis and the crew capes players wear (CREW-CAPE). With the
     * picker off as well the launcher passes the jar for its client tweaks alone (DIALOG-FOCUS): the same, the picker
     * hidden.
     */
    private void startPickerOnly(BridgeConfig config) {
        toasts = new ToastLayer();
        GuiCompat.hudLast(Identifier.fromNamespaceAndPath(MOD_ID, "toasts"), toasts::drawHud);
        ScreenEvents.AFTER_INIT.register((mc, screen, width, height) -> {
            GuiCompat.afterDraw(screen, (g, mouseX, mouseY) -> toasts.extractOverScreen(g));
            WorldResume waiting = resume;
            if (waiting != null && screen instanceof TitleScreen) {
                waiting.titleScreen(WorldResume.frames(), monotonicMs());
                GuiCompat.afterDraw(screen, (g, mouseX, mouseY) -> waiting.titleFrame());
            }
            ChatEmojiBar.attach(this, screen);
        });
        game = new MinecraftGame(this);
        startRoute();
        ClientTickEvents.END_CLIENT_TICK.register(mc -> {
            emojiKeyTick(mc);
            if (resume != null) {
                resume.tick(game, WorldResume.frames(), monotonicMs());
                if (resume.pending() == null) {
                    resume = null;
                }
            }
            Shapes.prepare();
            Capes.tick(mc, this, bridge);
        });
        bridge = new BridgeClient(config, version(MOD_ID), version("minecraft"),
            () -> Texts.language().helloCode(), false, new BridgeClient.Listener() {
                @Override
                public void onStatus(BridgeClient.Status status, String reason) {
                    Minecraft.getInstance().execute(() -> {
                        state.setStatus(status, reason);
                        if (status != BridgeClient.Status.ONLINE) {
                            Texts.language().offline();
                            Capes.off();
                        }
                        // Both switches went off during the game: nothing is left for it.
                        if (status == BridgeClient.Status.ENDED && "disabled".equals(reason)) {
                            emojis.endedByLauncher();
                        }
                    });
                }

                @Override
                public void onFrame(JsonObject frame) {
                    Minecraft.getInstance().execute(() -> handleFrame(frame));
                }
            });
        ClientPlayConnectionEvents.JOIN.register((handler, sender, mc) -> mc.execute(ChatEmojiBar::serverChanged));
        ClientLifecycleEvents.CLIENT_STARTED.register(mc -> {
            bridge.start();
            Shapes.prepare();
        });
        ClientLifecycleEvents.CLIENT_STOPPING.register(mc -> {
            bridge.stop();
            settings.close();
        });
        instance = this;
        LOG.info("Overlay's chat emoji picker on (the overlay itself is off); launcher bridge at 127.0.0.1:{}",
            config.port());
    }

    /**
     * AUTOJOIN, in both modes, when the launcher passed a pick: the lobby's {@code ready} on {@code projects:route}
     * sends the pick's command once; the game's joins and leaves end the route ({@link Route}), and the channel goes
     * with it. With the panel a crew call may bring a route later ({@link #routeTo}), so its steps are always followed;
     * the channel is registered only while one waits. The emoji picker alone follows nothing without a pick.
     */
    private void startRoute() {
        if (route == null && !panel) {
            return;
        }
        ClientPlayConnectionEvents.JOIN.register((handler, sender, mc) ->
            mc.execute(() -> withRoute(r -> r.joined(routeGame))));
        ClientPlayConnectionEvents.DISCONNECT.register((handler, mc) ->
            mc.execute(() -> withRoute(r -> r.disconnected(routeGame))));
        ClientTickEvents.END_CLIENT_TICK.register(mc -> withRoute(r -> r.tick(routeGame, monotonicMs())));
        if (route != null) {
            hearLobby(true);
            LOG.info("Waiting for the lobby to switch to {}", route.name());
        }
    }

    /**
     * The game just left for a server ({@link gg.projects.overlay.connect.Connector}): the sub-server a crew call from
     * one of our games waits on, or null. Either way a route from before is over: it was for another connect.
     */
    public void routeTo(Route.Pick pick) {
        route = pick == null ? null : Route.to(pick, monotonicMs());
        hearLobby(route != null);
        if (route != null) {
            LOG.info("Going on to {} after the lobby", route.name());
        }
    }

    /** Listening is what tells the lobby this player will switch: on only while a route waits. */
    private void hearLobby(boolean on) {
        if (on == hearingLobby) {
            return;
        }
        hearingLobby = on;
        if (!on) {
            RoutePayload.stopListening();
            return;
        }
        RoutePayload.listen(json -> {
            if (RouteMessages.ready(json)) {
                withRoute(r -> r.ready(routeGame, monotonicMs()));
            }
        });
    }

    private void withRoute(Consumer<Route> step) {
        Route current = route;
        if (current == null) {
            return;
        }
        step.accept(current);
        if (current.finished()) {
            route = null;
            hearLobby(false);
        }
    }

    /** The game side of {@link Route}: the command goes as the player's own, the toast only with the panel. */
    private final Route.Game routeGame = new Route.Game() {
        @Override
        public boolean onProjects() {
            return OverlayClient.this.onProjects();
        }

        @Override
        public void sendCommand(String command) {
            ClientPacketListener connection = Minecraft.getInstance().getConnection();
            if (connection != null) {
                connection.sendCommand(command);
            }
        }

        @Override
        public void showTravel(String name) {
            if (panel && toasts != null) {
                toasts.travel(ToastCard.travel(Texts.str("route.travel", name)), reducedMotion());
            }
        }

        @Override
        public void endTravel() {
            if (panel && toasts != null) {
                toasts.endTravel();
            }
        }
    };

    /** The running overlay, or null when the game was not started by Projects Launcher. */
    public static OverlayClient get() {
        return instance;
    }

    /** The overlay runs its panel (else the chat's emoji picker alone, CHAT-EMOJI). */
    public boolean panel() {
        return panel;
    }

    /** The chat's emoji picker: the launcher's switch and the server's emojis (CHAT-EMOJI). */
    @Override
    public EmojiState emojis() {
        return emojis;
    }

    @Override
    public String serverHost() {
        ServerTarget here = game.currentServer();
        return here == null ? null : here.host();
    }

    /** The chat emoji picker's key (F9 by default), in the game's Controls under "Projects" (CHAT-EMOJI). */
    @Override
    public EmojiKey emojiKey() {
        return emojiKey;
    }

    /**
     * The emoji key in the game with no screen open (CHAT-EMOJI): the chat opens the way T opens it (the game's own
     * checks for a chat that is off), with the picker open. On the chat screen the bar takes the key itself.
     */
    private void emojiKeyTick(Minecraft mc) {
        while (emojiKey.consumeClick()) {
            if (Compat.screen(mc) == null && mc.player != null && emojis.on()) {
                // The chat's first frame opens the picker (a chat the game keeps closed lets the wish lapse).
                ChatEmojiBar.openPickerOnNextChat();
                Compat.openChat(mc);
            }
        }
    }

    /**
     * The settings' "Sohbette emoji seçici" row (CHAT-EMOJI): the launcher's switch, shown in the game too; it takes a flip
     * while the launcher listens (it keeps it and answers with {@code emojis}).
     */
    public SettingsList.EmojiSwitch emojiSwitch() {
        return new SettingsList.EmojiSwitch() {
            @Override
            public boolean on() {
                return emojis.on();
            }

            @Override
            public boolean editable() {
                return emojis.heard() && state.online();
            }

            @Override
            public void set(boolean on) {
                if (emojis.heard() && bridge.send(Protocol.emoji(on))) {
                    emojis.switchTo(on);
                    refreshScreen();
                }
            }
        };
    }

    public OverlayState state() {
        return state;
    }

    public OverlayKey key() {
        return key;
    }

    public BridgeClient bridge() {
        return bridge;
    }

    public ToastLayer toasts() {
        return toasts;
    }

    /** Codeless Discord linking with a Projects server (SKIN1-O). */
    public CodelessLink link() {
        return link;
    }

    /** Opening the player's singleplayer world to friends (HOST1). */
    public HostController host() {
        return host;
    }

    /** The pause menu's "Arkadaşlarınızı Çağırın": the panel opens on world sharing and goes back to the menu. */
    public void openWorldSharing(Screen from) {
        if (bridge.status() == BridgeClient.Status.OFFLINE) {
            bridge.retryNow();
        }
        Compat.setScreen(Minecraft.getInstance(), new OverlayScreen(this, OverlayScreen.Page.WORLD, from));
    }

    /**
     * "Katılın" on a friend's world invite, confirmed (H15): the launcher prepares the matching install and then moves
     * the game ({@code connect} with the world's label) or restarts it. A short note says it is on its way.
     */
    public void joinWorld(String friendId) {
        if (!bridge.send(Protocol.join(friendId))) {
            return;
        }
        pendingWorld = friendId;
        pendingWorldAt = monotonicMs();
        toasts.notice(ToastCard.travel(Texts.str("world.join.preparing")), settings.get(), reducedMotion());
    }

    /**
     * "Projects'te buluşun", confirmed: the picked friends get a "Birlikte Oynayın" invite once the player is on Projects
     * (the launcher's part), and the game goes to Projects now (a singleplayer world is saved first).
     */
    public void meetOnProjects(List<String> friends) {
        bridge.send(Protocol.hostMeet(friends));
        connect(new JoinScreen.Target(null, "Projects", PROJECTS_HOST, true));
    }

    /** The game is in this friend's world now (it went there with their invite). */
    public boolean inWorldOf(String friendId) {
        if (friendId == null || !friendId.equals(worldFriend) || worldTarget == null) {
            return false;
        }
        ServerTarget here = game.currentServer();
        return here != null && here.sameServer(worldTarget);
    }

    /**
     * A note of world sharing for the host (the world opened, a friend came in or left); public for the scenario
     * driver, which shows them as a session would.
     */
    public void showHostNote(String title, String body, boolean sprite, String hintKey, String toastKey) {
        if (Compat.screen(Minecraft.getInstance()) instanceof OverlayScreen panel
            && panel.page() == OverlayScreen.Page.WORLD) {
            // The page shows it already.
            return;
        }
        ToastCard card = ToastCard.host(title, body, sprite, hintKey, key.keyName(), hintLine());
        toasts.host(card, toastKey, settings.get(), reducedMotion());
    }

    /**
     * A failed opening of the player's world (HOST1): one short line as a note while the panel is closed; the panel's
     * card and world page say it themselves.
     */
    public void showHostFailure(String line) {
        if (Compat.screen(Minecraft.getInstance()) instanceof OverlayScreen) {
            return;
        }
        showHostNote(line, null, true, null, "host-failed");
    }

    @Override
    public OverlaySettings settings() {
        return settings.get();
    }

    @Override
    public void updateSettings(UnaryOperator<OverlaySettings> change) {
        OverlaySettings before = settings.get();
        settings.set(change.apply(before));
        // OVL-SOC2: the launcher hears the card kinds turned off (it keeps its own notifications for them).
        if (!before.offGroups().equals(settings.get().offGroups())) {
            sendCards();
        }
    }

    /** The player's "Animasyonlar Azaltılsın" here or the launcher's switch of the same name. */
    @Override
    public boolean reducedMotion() {
        return settings.get().reduceMotion() || state.reducedMotion();
    }

    public OverlayScreen.Page lastPage() {
        return lastPage;
    }

    public void rememberPage(OverlayScreen.Page page) {
        lastPage = page;
    }

    public int pickerTab() {
        return pickerTab;
    }

    public void rememberPickerTab(int tab) {
        pickerTab = tab;
    }

    public void rememberConversation(String id) {
        lastConversation = id;
    }

    /**
     * OVL-SOC2: the page the panel opens on for a recent social card (a request, a crew invite, a friend online, a missed
     * call: the friends page; a plan, "Ekibe katıldınız": its crew chat), else null (where it was last).
     */
    public OverlayScreen.Page toastPage() {
        return lastToastPage != null && System.currentTimeMillis() - lastToastPageAt < RECENT_TOAST_MS
            ? lastToastPage : null;
    }

    /** The conversation the panel should open on: a recent toast's, else the last one looked at. */
    public String preferredConversation() {
        long now = System.currentTimeMillis();
        if (lastToastConversation != null && now - lastToastAt < RECENT_TOAST_MS) {
            return lastToastConversation;
        }
        return lastConversation;
    }

    private void tick(Minecraft mc) {
        // One toggle per press (F7-OPEN): the press that last toggled stays held until the key is seen up.
        if (keyLatch.held() && !key.heldNow()) {
            keyLatch.released();
        }
        // SQOL-O: a text field's keyboard, as it moves (and said again while it lasts).
        lookTextFocus();
        while (key.consumeClick()) {
            keyInGame();
        }
        emojiKeyTick(mc);
        boolean hasLevel = mc.level != null;
        if (hadLevel != hasLevel) {
            // OVL-SOC2: cards show only in a world; the launcher hears it (its own notifications meanwhile).
            sendCards();
        }
        if (hadLevel && !hasLevel) {
            toasts.reset();
            StickerArt.releaseAll();
            Avatars.releaseAll();
            // The ring's card went with the world's toasts: it comes back above the menus.
            ringShown = null;
        }
        if (!hadLevel && hasLevel) {
            warmIndex = 0;
        }
        hadLevel = hasLevel;
        if (resume != null) {
            resume.tick(game, WorldResume.frames(), monotonicMs());
            if (resume.pending() == null) {
                resume = null;
            }
        }
        connector.tick(monotonicMs());
        host.tick(mc);
        // A ring's card and its sound (VOICE-O); nothing to do while nothing rings.
        if (ringShown != null || !voice.rings(System.currentTimeMillis()).isEmpty()) {
            syncRing();
        }
        tickLink(mc);
        Shapes.prepare();
        StickerArt.tick(monotonicMs());
        // OVL-AVATARS: the faces' asks go out, unseen pictures give their textures back (nothing while none shows).
        Avatars.tick(bridge);
        Capes.tick(mc, this, bridge);
        warmFonts(mc);
    }

    /** Codeless linking: an unanswered ask runs out; the server's question comes up once the game is free for it. */
    private void tickLink(Minecraft mc) {
        long now = monotonicMs();
        link.tick(now);
        if (!link.waitingForScreen()) {
            // Nearly always: nothing to look at.
            return;
        }
        boolean free = Compat.screen(mc) == null && mc.level != null && mc.player != null
            && !Compat.overlayShowing(mc) && onProjects();
        LinkMessages.Question question = link.takeQuestion(now, free);
        if (question != null) {
            Compat.setScreen(mc, new DiscordLinkScreen(this, question));
        }
    }

    /** A message from the server on {@code projects:link} (the game's thread). Only Projects is ever answered. */
    private void onLinkMessage(String json) {
        long now = monotonicMs();
        switch (LinkMessages.read(json)) {
            case LinkMessages.Ask ask -> link.onAsk(now, onProjects(), Minecraft.getInstance().getUser().getName(),
                state.online() && state.has("link"));
            case LinkMessages.Question question -> link.onQuestion(now, question, onProjects());
            case LinkMessages.Other other -> {
            }
        }
    }

    /** The game left its server (or the proxy moved it): that connection's ask and question end. */
    private void leftServer() {
        link.onLeave();
        if (Compat.screen(Minecraft.getInstance()) instanceof DiscordLinkScreen screen) {
            screen.withdraw();
        }
    }

    /** "Eşleyin" ({@code yes}) or "Hayır" on the codeless link question. */
    public void answerLink(LinkMessages.Question question, boolean yes) {
        link.answer(question, yes);
    }

    /** The codeless link question closed without an answer: "not now". */
    public void dismissLink(LinkMessages.Question question) {
        link.dismissed(question);
    }

    /**
     * Bakes the bundled fonts' common glyphs for the current GUI scale a few per tick after a world opens,
     * so the first toast does not pay for them in its frame.
     */
    private void warmFonts(Minecraft mc) {
        int scale = mc.getWindow().getGuiScale();
        if (scale != warmScale) {
            warmScale = scale;
            warmIndex = mc.level != null ? 0 : -1;
        }
        if (warmIndex < 0 || mc.level == null) {
            return;
        }
        int end = Math.min(WARM.length(), warmIndex + WARM_PER_TICK);
        String chunk = WARM.substring(warmIndex, end);
        for (Fonts.Face face : Fonts.Face.values()) {
            Fonts.get(face).width(chunk);
        }
        warmIndex = end >= WARM.length() ? -1 : end;
    }

    /** Opens the panel from the game (never over another screen) or closes it. */
    public void togglePanel() {
        Minecraft mc = Minecraft.getInstance();
        if (Compat.screen(mc) instanceof OverlayScreen screen) {
            screen.close();
            return;
        }
        if (Compat.screen(mc) != null) {
            return;
        }
        openPanel();
    }

    /** Opens the panel where it was last (over the game, or in the place of the screen that is open). */
    private void openPanel() {
        // A background retry is pending: try now. After the launcher's goodbye only "Yeniden Deneyin" retries,
        // so the panel keeps saying why it is offline.
        if (bridge.status() == BridgeClient.Status.OFFLINE) {
            bridge.retryNow();
        }
        Compat.setScreen(Minecraft.getInstance(), new OverlayScreen(this));
    }

    // ---- The overlay key and the toasts' press (F7-OPEN) -----------------------------------------------------

    /**
     * The overlay key in the game (the game counts a press only while no screen is open): opens the panel, or closes
     * it; a held press's repeats do neither.
     */
    private void keyInGame() {
        if (!keyLatch.accepts()) {
            return;
        }
        Screen on = Compat.screen(Minecraft.getInstance());
        if (on instanceof OverlayScreen screen) {
            screen.close();
            keyLatch.toggled(key.heldNow());
        } else if (on == null) {
            openPanel();
            keyOpenedPanel();
        }
    }

    /**
     * The overlay key pressed in the open panel: it closes, unless the press is the held one that opened it (its repeat
     * comes here once the panel is open).
     */
    public void keyInPanel(OverlayScreen screen) {
        if (keyLatch.accepts()) {
            screen.close();
            keyLatch.toggled(key.heldNow());
        }
    }

    /** The overlay key was let go of on a screen: its next press toggles the panel again. */
    public void keyReleased() {
        keyLatch.released();
    }

    /**
     * The key opened the panel: its press is held now, and the key reaches the game here. KEY-HINT: the hint learns no
     * more; it stays the Fn line where the top row was seen sending something else first, or (a Mac) fn went down with
     * the key; else the key works as it is, and the hint says it alone.
     */
    private void keyOpenedPanel() {
        keyLatch.toggled(key.heldNow());
        if (!settings.get().keyUsed()) {
            boolean withFn = KeyHint.openedWithFn(mac, macFnAt, monotonicMs());
            updateSettings(s -> s.withKeyUsed(true).withFnNeeded(s.fnNeeded() || withFn));
        }
    }

    /**
     * The overlay key and the toasts on a screen that just opened. The game hands a key to the open screen and never to
     * the key mappings, so F7 in the pause menu, the chat or an inventory did nothing while a toast there said to press
     * it (and the old rule "only from the game" was Shift+Tab's, which those screens use to move the focus). There it
     * opens the panel now; every other screen keeps its keys: the options, Controls while a key is being picked, a sign
     * or a book, the death screen, a mod's own screen. In the chat, where the pointer is free, a toast is pressed too.
     * OVL-RPC (the owner, 10 Nov 2026: the panel should open anywhere in the game, not only in a world): the title
     * screen and the game's server and world lists open it too, and closing it goes back there.
     */
    private void attachKey(Screen screen) {
        if (screen instanceof PauseScreen || screen instanceof ChatScreen
            || screen instanceof AbstractContainerScreen<?> || isMenu(screen)) {
            ScreenKeyboardEvents.allowKeyPress(screen).register((s, event) -> !keyOnScreen(s, event));
        }
        if (screen instanceof ChatScreen) {
            ScreenMouseEvents.allowMouseClick(screen).register((s, event) -> !toastPressed(event));
            GuiCompat.afterDraw(screen, (g, mouseX, mouseY) -> {
                if (toasts.pointing(mouseX, mouseY)) {
                    g.requestCursor(CursorTypes.POINTING_HAND);
                }
            });
        }
    }

    /**
     * The game's menus outside a world where the overlay key opens the panel (OVL-RPC): the title screen, the server
     * list and the world list. Their only text field (the world list's search) takes no function key.
     */
    private static boolean isMenu(Screen screen) {
        return screen instanceof TitleScreen || screen instanceof JoinMultiplayerScreen
            || screen instanceof SelectWorldScreen;
    }

    /** The overlay key on the pause menu, the chat or an inventory: true when it opened the panel (or was its repeat). */
    private boolean keyOnScreen(Screen screen, KeyEvent event) {
        if (!key.opensFrom(event)) {
            return false;
        }
        if (!keyLatch.accepts()) {
            // The held press that closed the panel back to the pause menu, repeating.
            return true;
        }
        if (screen instanceof PauseScreen || isMenu(screen)) {
            // Closing goes back to the pause menu, the game paused as it was: the menu's Projects button does the same.
            // From the game's menus, back to that menu.
            openPanelFrom(screen);
        } else {
            if (screen instanceof AbstractContainerScreen<?>) {
                // Closed the way E closes it, so the server hears the container closed.
                screen.onClose();
            }
            // The chat gives way: the game keeps what was typed as the chat's draft.
            openPanel();
        }
        keyOpenedPanel();
        return true;
    }

    /**
     * A left press in the chat on a toast: the panel opens as the key opens it, on that toast's conversation (a message,
     * a call), in the chat's place. False when the press was not on a toast.
     */
    private boolean toastPressed(MouseButtonEvent event) {
        if (event.button() != InputConstants.MOUSE_BUTTON_LEFT) {
            return false;
        }
        ToastCard card = toasts.cardAt(event.x(), event.y());
        if (card == null) {
            return false;
        }
        if (card.conversation() != null) {
            lastToastConversation = card.conversation();
            lastToastAt = System.currentTimeMillis();
            if (card.kind() == ToastCard.Kind.MESSAGE || card.kind() == ToastCard.Kind.CALL) {
                lastPage = OverlayScreen.Page.CHATS;
            }
        }
        if (card.kind() == ToastCard.Kind.SOCIAL) {
            lastToastPage = card.conversation() != null ? OverlayScreen.Page.CHATS : OverlayScreen.Page.FRIENDS;
            lastToastPageAt = System.currentTimeMillis();
        }
        openPanel();
        return true;
    }

    public void panelOpened() {
        if (swappingPanel) {
            return;
        }
        toasts.clear();
        bridge.send(Protocol.panel(true));
    }

    public void panelClosed() {
        if (swappingPanel) {
            return;
        }
        bridge.send(Protocol.panel(false));
        // No "yazıyor…" comes while the panel is closed: what was shown would only go stale.
        state.clearTyping();
        typedIn = null;
    }

    /**
     * The open panel left its chat page (for the friends, the settings or world sharing): no conversation is on
     * screen any more, so the launcher must neither count new messages as read (nor tell the friend "Görüldü") nor
     * keep their toasts back. Said the way the panel's closing is, which every launcher knows; back on the chat page
     * {@link #openConversation} opens the conversation again (GAME-BATCH).
     */
    public void conversationHidden() {
        bridge.send(Protocol.panel(false));
        // No "yazıyor…" comes meanwhile: what was shown would only go stale.
        state.clearTyping();
    }

    // ---- The overlay's language (OVL-LANG) ----------------------------------------------------------------

    /** The panel is being built anew in another language: it neither closes nor opens for the launcher. */
    private boolean swappingPanel;

    /** The open panel gives way to {@code next}, the same panel in the overlay's new language. */
    public void swapPanel(OverlayScreen next) {
        swappingPanel = true;
        try {
            Compat.setScreen(Minecraft.getInstance(), next);
        } finally {
            swappingPanel = false;
        }
    }

    /** The settings' "Dil" row: the overlay's language, kept by the launcher. */
    public SettingsList.Languages languages() {
        return new SettingsList.Languages() {
            @Override
            public Language current() {
                return Texts.current();
            }

            @Override
            public boolean editable() {
                return Texts.language().editable() && state.online();
            }

            @Override
            public void pick(Language language) {
                pickLanguage(language);
            }
        };
    }

    /**
     * The player picked the overlay's language in its settings: the launcher keeps it and answers with a welcome in it,
     * which is when the panel changes (never before: its words and the launcher's stay one language).
     */
    public void pickLanguage(Language language) {
        String code = Texts.language().pick(language, monotonicMs());
        if (code != null) {
            bridge.send(Protocol.lang(code));
        }
    }

    public void openConversation(String conversation) {
        lastConversation = conversation;
        bridge.send(Protocol.openConversation(conversation));
    }

    public void sendChat(String conversation, String text) {
        sendChat(conversation, text, null);
    }

    /** The player's message, as a reply to the message {@code quote} stands for when not null (CHAT2). */
    public void sendChat(String conversation, String text, OverlayState.Reply quote) {
        long reply = quote == null ? 0 : quote.sid();
        String clientId = state.addPending(conversation, text, null, reply > 0 ? quote : null,
            System.currentTimeMillis());
        if (!bridge.send(Protocol.send(clientId, conversation, text, reply))) {
            state.markFailed(clientId, "offline");
        }
        typedIn = null;
        refreshScreen();
    }

    /** A Projects sticker ({@code pl1/gg}), maybe as a reply (CHAT2 §8). */
    public void sendSticker(String conversation, String sticker, OverlayState.Reply quote) {
        long reply = quote == null ? 0 : quote.sid();
        String clientId = state.addPending(conversation, "", sticker, reply > 0 ? quote : null,
            System.currentTimeMillis());
        if (!bridge.send(Protocol.sendSticker(clientId, conversation, sticker, reply))) {
            state.markFailed(clientId, "offline");
        }
        updateSettings(s -> s.withStickerUsed(sticker));
        refreshScreen();
    }

    /**
     * Gives ({@code on}) or takes back the player's reaction (CHAT2 §7): the launcher shows it at once and
     * sends the message back with it. The limits the panel knows are told without asking.
     */
    public void react(String conversation, OverlayState.ChatLine line, String emoji, String shown, boolean on) {
        long now = System.currentTimeMillis();
        if (on && line.reaction(shown) == null && line.reactions.size() >= OverlayState.REACTION_KINDS) {
            state.note(conversation, "react.kinds", now);
        } else if (on && line.ownReactions() >= OverlayState.REACTIONS_PER_PLAYER) {
            state.note(conversation, "react.full", now);
        } else if (!bridge.send(Protocol.react(conversation, line.sid, emoji, on))) {
            state.note(conversation, "react.failed", now);
        }
        refreshScreen();
    }

    /** The player writes in the panel's field: "yazıyor…" at most every 4 s (CHAT2 §4). */
    public void typing(String conversation) {
        long now = monotonicMs();
        if (conversation.equals(typedIn) && now - typedAt < TYPING_EVERY_MS) {
            return;
        }
        if (bridge.send(Protocol.typing(conversation))) {
            typedIn = conversation;
            typedAt = now;
        }
    }

    public void answer(String call, String answer) {
        bridge.send(Protocol.answer(call, answer));
    }

    // ---- The friend menu (OVL-UX) ------------------------------------------------------------------------

    /** "Birlikte Oynayın" to a friend (the launcher's play-together invite; on a server only). */
    public void inviteFriend(String friendId) {
        friendAction(friendId, Protocol.invite(friendId), "invite_failed");
    }

    /** "Discord'dan Mesaj Atın": the launcher opens their profile (the Discord app when it is installed). */
    public void openDiscord(String friendId) {
        friendAction(friendId, Protocol.discord(friendId), "failed");
    }

    /** "Discord'dan Mesaj Atın" on a crewmate who is not a friend (OVL-UX2, Q15): the name crew chat showed. */
    public void openDiscord(String id, String name) {
        personAction(id, name, null, Protocol.discord(id), "failed");
    }

    /** "Arkadaşlıktan Çıkarın", after the panel's question. */
    public void unfriend(String friendId) {
        friendAction(friendId, Protocol.unfriend(friendId), "failed");
    }

    /** "Engelleyin", after the panel's question. */
    public void block(String friendId) {
        friendAction(friendId, Protocol.block(friendId), "failed");
    }

    /** "Engelleyin" on someone the panel names (a crewmate from crew chat, OVL-UX2), after the panel's question. */
    public void block(String id, String name) {
        personAction(id, name, null, Protocol.block(id), "failed");
    }

    /** "Rapor Edin": a player's reason, a note for moderators, maybe a block too. */
    public void report(String friendId, String reason, String note, boolean alsoBlock) {
        state.reportSent(friendId, alsoBlock);
        OverlayState.Friend friend = state.friend(friendId);
        personAction(friendId, friend == null ? reportName(friendId) : friend.name(), null,
            Protocol.report(friendId, reason, note, alsoBlock), "report_failed");
    }

    /** Sends a friend menu frame; when it cannot go at all the panel says so at once. */
    private void friendAction(String friendId, JsonObject frame, String failedKey) {
        OverlayState.Friend friend = state.friend(friendId);
        personAction(friendId, friend == null ? "" : friend.name(), null, frame, failedKey);
    }

    /**
     * Sends a person menu frame about {@code id} (a friend, or a crewmate from crew chat), keeping their {@code name}
     * and what the answer's words name besides them ({@code detail}); when it cannot go at all the panel says so at
     * once.
     */
    private void personAction(String id, String name, String detail, JsonObject frame, String failedKey) {
        state.actionSent(id, name, detail);
        if (!bridge.send(frame)) {
            state.personNote(failedKey, name, true, System.currentTimeMillis());
        }
        refreshScreen();
    }

    // ---- The rest of the launcher's person menu (OVL-UX2) -------------------------------------------------

    /** Whom the report dialog is about while it is not a friend (a crewmate from crew chat), and their name. */
    private String reportedId;
    private String reportedName = "";

    /** The report dialog opens about someone who is not on the friend list (a crewmate): their name for the note. */
    public void reportingAbout(String id, String name) {
        reportedId = id;
        reportedName = name == null ? "" : name;
    }

    private String reportName(String id) {
        return id.equals(reportedId) ? reportedName : "";
    }

    /** "Favorilere Ekleyin" ({@code on}) or "Favorilerden Çıkarın": the launcher keeps it; the row's star follows. */
    public void favorite(String friendId, boolean on) {
        markAction(friendId, Protocol.favorite(friendId, on), on ? "favorited" : "unfavorited");
    }

    /** "Çevrimiçi Olunca Bildirim" on or off for a friend. */
    public void alert(String friendId, boolean on) {
        markAction(friendId, Protocol.alert(friendId, on), on ? "alert_on" : "alert_off");
    }

    /** A favourite or an online notice: said under the list at once (the launcher answers only a refusal). */
    private void markAction(String friendId, JsonObject frame, String doneKey) {
        OverlayState.Friend friend = state.friend(friendId);
        String name = friend == null ? "" : friend.name();
        state.actionSent(friendId, name, null);
        boolean sent = bridge.send(frame);
        state.personNote(sent ? doneKey : "failed", name, !sent, System.currentTimeMillis());
        refreshScreen();
    }

    /** "Kategoriye Taşıyın": a category by id ({@code ""} for "Arkadaşlar"), and its name for the note. */
    public void moveFriend(String friendId, String group, String groupName) {
        OverlayState.Friend friend = state.friend(friendId);
        personAction(friendId, friend == null ? "" : friend.name(), groupName, Protocol.move(friendId, group),
            "failed");
    }

    /** "Ekibe Davet Edin" to one crew, and its name for the note. */
    public void crewInvite(String friendId, String crew, String crewName) {
        OverlayState.Friend friend = state.friend(friendId);
        personAction(friendId, friend == null ? "" : friend.name(), crewName, Protocol.crewInvite(friendId, crew),
            "failed");
    }

    /** "Arkadaş Ekleyin" or "İsteği Kabul Edin" on a crewmate from crew chat. */
    public void addCrewmate(String id, String name) {
        personAction(id, name, null, Protocol.addFriend(id), "failed");
    }

    /**
     * "Yeni kategori…" (OVL-UX3): a new category of that name with the friend in it; the launcher keeps the name as its
     * own list does, and the note names it.
     */
    public void moveToNewCategory(String friendId, String name) {
        OverlayState.Friend friend = state.friend(friendId);
        personAction(friendId, friend == null ? "" : friend.name(), name, Protocol.moveToNew(friendId, name),
            "failed");
    }

    /** "Moderatör Yapın" ({@code on}) or "Moderatörlükten Alın" on a crewmate of a crew the player leads (OVL-UX3). */
    public void crewModerator(String crew, String id, String name, boolean on) {
        personAction(id, name, on ? "on" : "off", Protocol.crewModerator(crew, id, on), "failed");
    }

    /** "Liderliği Devredin" (OVL-UX3; after its question). */
    public void crewLead(String crew, String id, String name) {
        personAction(id, name, null, Protocol.crewLead(crew, id), "failed");
    }

    /** "Ekipten Çıkarın" (OVL-UX3; after its question). */
    public void crewRemove(String crew, String id, String name) {
        personAction(id, name, null, Protocol.crewRemove(crew, id), "failed");
    }

    /** "Kabul Edin" ({@code accept}) or "Reddedin" on a friend request in the list (OVL-SOC 2). */
    public void answerRequest(String id, String name, boolean accept) {
        if (state.answering(id)) {
            // One answer at a time (a double click): the first one's answer settles it.
            return;
        }
        state.answered(id);
        personAction(id, name, null, Protocol.request(id, accept), "failed");
    }

    /**
     * The status switcher (OVL-SOC 2): {@code online}, {@code dnd} or {@code invisible}, with SOC-NEXT for one of the
     * crew mute's durations ({@code preset}, null: none). The header shows it when the launcher says it is so (a
     * status the service refused never shows).
     */
    public void chooseStatus(String status, String preset) {
        if (!bridge.send(Protocol.status(status, preset))) {
            state.personNoteText(Texts.str("people.note.failed"), true, System.currentTimeMillis());
        }
        refreshScreen();
    }

    /**
     * The pause menu's Projects button (OVL-UX): opens the panel where it was last, as F7 does; closing it goes back to
     * the pause menu and the game stays paused.
     */
    public void openPanelFrom(Screen from) {
        if (bridge.status() == BridgeClient.Status.OFFLINE) {
            bridge.retryNow();
        }
        Compat.setScreen(Minecraft.getInstance(), new OverlayScreen(this, null, from));
    }

    public void retry() {
        state.setStatus(BridgeClient.Status.CONNECTING, null);
        bridge.retryNow();
        refreshScreen();
    }

    /** Whether the game is on Projects now. */
    public boolean onProjects() {
        ServerTarget here = game.currentServer();
        return here != null && here.projects();
    }

    /** Whether the game is on {@code host} now. */
    public boolean onServer(String host) {
        ServerTarget here = game.currentServer();
        return here != null && here.sameServer(ServerTarget.parse(host));
    }

    /**
     * Goes to a friend's (or a caller's) server after the player confirmed in the overlay: the travel toast,
     * then the current game is left the way the pause menu does (a singleplayer world is saved).
     */
    public void connect(JoinScreen.Target target) {
        ServerTarget to = ServerTarget.parse(target.host());
        if (to == null) {
            LOG.warn("Not joining: the address is not valid");
            return;
        }
        if (!connector.go(to, target.route(), monotonicMs())) {
            LOG.info("Not joining now: the game is loading, saving or connecting");
            return;
        }
        if (target.friendId() != null) {
            bridge.send(Protocol.join(target.friendId()));
        }
    }

    public Connector connector() {
        return connector;
    }

    /** Applies a launcher frame on the render thread. Public for the scenario driver, which replays frames. */
    public void handleFrame(JsonObject frame) {
        // The chat's emoji picker (CHAT-EMOJI, E3): its switch and the server's emojis.
        if ("emojis".equals(Protocol.type(frame))) {
            emojis.apply(frame);
            refreshScreen();
            return;
        }
        // CREW-CAPE: who wears their crew's cape, with the panel and without.
        if ("welcome".equals(Protocol.type(frame))) {
            Capes.welcome(frame);
        }
        if (Capes.onFrame(frame)) {
            return;
        }
        if (!panel) {
            // The picker alone hears only its words (and the reduced-motion choice) besides.
            if ("welcome".equals(Protocol.type(frame))) {
                Texts.language().welcome(Protocol.str(frame, "lang", null));
                state.apply(frame, System.currentTimeMillis());
            }
            return;
        }
        // SQOL-O: the launcher keeps its single-key voice shortcuts quiet while a text field here has the keyboard.
        if ("keys-guard".equals(Protocol.type(frame))) {
            textFocus.ask();
            lookTextFocus();
            return;
        }
        // Voice chat (VOICE-O): its state, who speaks, a notice, how a press went.
        if (voice.apply(frame)) {
            onVoice();
            refreshScreen();
            return;
        }
        // World sharing's commands (HOST1): opening, closing, sending a guest off.
        if (host.onFrame(frame)) {
            return;
        }
        switch (Protocol.type(frame)) {
            case "connect" -> {
                noteWorldConnect(frame);
                connector.request(frame, monotonicMs());
                return;
            }
            // Codeless linking (SKIN1-O): the permit goes straight on to the server that asked, never into state.
            case "link-offer" -> {
                link.onOffer(Protocol.str(frame, "nonce", ""), Protocol.str(frame, "name", ""),
                    Protocol.num(frame, "expiresAt", 0L), System.currentTimeMillis());
                return;
            }
            case "link-clear" -> {
                link.onClear();
                return;
            }
            // OVL-AVATARS: someone's picture for their face.
            case "avatar" -> {
                Avatars.onFrame(frame);
                return;
            }
            default -> {
            }
        }
        if ("welcome".equals(Protocol.type(frame))) {
            // The overlay's language (G3): the open panel builds itself anew in another one on its next tick.
            Texts.language().welcome(Protocol.str(frame, "lang", null));
        }
        OverlayState.HostView before = state.host();
        OverlayState.ToastRequest toast = state.apply(frame, System.currentTimeMillis());
        if (toast != null) {
            showToast(toast);
        }
        host.mirrorChanged(before, state.host());
        if ("welcome".equals(Protocol.type(frame))) {
            // OVL-SOC2: the card kinds the player turned off here, for every greeting (a new account, a new launcher).
            sendCards();
        }
        refreshScreen();
    }

    // ---- OVL-SOC2: social management in game ----------------------------------------------------------------

    /**
     * Sends a management press once ({@code act} about {@code id}; a second press waits for the first one's answer):
     * {@code name} is what its note names, {@code okKey} its words when it goes (null: the screen shows it),
     * {@code conversation} the crew chat it came from. When it cannot go at all the note says so at once.
     */
    private void press(String act, String id, String name, String conversation, String okKey, JsonObject frame) {
        if (!state.pressed(act, id, name, conversation, okKey)) {
            return;
        }
        if (!bridge.send(frame)) {
            state.pressFailed(act, id, System.currentTimeMillis());
        }
        refreshScreen();
    }

    /** "İsteği Geri Çekin" on a request the player sent. */
    public void cancelRequest(String id, String name) {
        press("cancel-request", id, name, null, "request_canceled", Protocol.cancelRequest(id));
    }

    /** "Engeli Kaldırın". */
    public void unblock(String id, String name) {
        press("unblock", id, name, null, "unblocked", Protocol.unblock(id));
    }

    /** "Bulun" in "Ekle": the answer ({@code found}) replaces the last one. */
    public void find(String code) {
        state.clearFound();
        if (!bridge.send(Protocol.find(code))) {
            state.personNote("failed", "", true, System.currentTimeMillis());
        }
        refreshScreen();
    }

    /** "İstek Gönderin" to the friend a code found. */
    public void addCode(String code, String name) {
        press("add-code", code, name, null, "now_friends", Protocol.addCode(code));
    }

    /** "Katılın" ({@code accept}) or "Reddedin" on a crew invite. */
    public void answerInvite(String crew, String crewName, boolean accept) {
        press("crew-answer", crew, crewName, null, accept ? "crew_joined" : null, Protocol.crewAnswer(crew, accept));
    }

    /** "Kabul Edin" ({@code accept}) or "Reddedin" on a request to join one of the player's crews. */
    public void answerAsk(String crew, String id, String name, boolean accept) {
        // Keyed by the crew too: the same player may ask to join two of the player's crews.
        press("crew-ask", crew + ":" + id, name, null, accept ? "crew_ask_taken" : null,
            Protocol.crewAsk(crew, id, accept));
    }

    /** "Ekibe Katılın" or "Katılma İsteği Gönderin" with the code or link "Bulun" found. */
    public void joinCrew(String code, String crewName) {
        press("crew-join", code, crewName, null, "crew_joined", Protocol.crewJoin(code));
    }

    /** "Ekibi Çağırın" from crew chat. */
    public void callCrew(String crew, String crewName, String conversation) {
        press("crew-call", crew, crewName, conversation, "crew_called", Protocol.crewCall(crew));
    }

    /** "Geliyorum", "Belki" or "Gelemem" to a plan (the chip shows it when the launcher says so). */
    public void answerPlan(String plan, String answer) {
        press("plan-answer", plan, "", null, null, Protocol.planAnswer(plan, answer));
    }

    /** A new plan: {@code when} is its time as the note says it. */
    public void makePlan(String crew, long at, String note, String when) {
        press("plan-make", crew, when, null, "plan_made", Protocol.planMake(crew, at, note));
    }

    /** The player's own message {@code sid} with new words (the message itself comes back edited). */
    public void editMessage(String conversation, long sid, String text) {
        press("edit", Long.toString(sid), "", conversation, null, Protocol.edit(conversation, sid, text));
    }

    /** The player's own message {@code sid} deleted for everyone. */
    public void deleteMessage(String conversation, long sid) {
        press("delete", Long.toString(sid), "", conversation, null, Protocol.delete(conversation, sid));
    }

    // ---- SQOL-O: the voice room's own chat ---------------------------------------------------------------------

    /** "Silin" on the player's own message in the voice room's chat (it comes back as a quiet mark). */
    public void deleteRoomMessage(String conversation, String id) {
        press("room-delete", id, "", conversation, null, Protocol.roomDelete(conversation, id));
    }

    /** "Rapor Edin" on someone else's message in the voice room's chat; the chat's line says how it went. */
    public void reportRoomMessage(String conversation, String id, String reason, String note) {
        press("room-report", id, "", conversation, "reported", Protocol.roomReport(conversation, id, reason, note));
    }

    /** "Kopyalayın": a message's words to the clipboard, and a short note that they went. */
    public void copyMessage(OverlayState.ChatLine line) {
        if (line == null || line.deleted || line.sticker != null || line.text == null || line.text.isBlank()) {
            return;
        }
        Minecraft.getInstance().keyboardHandler.setClipboard(line.text);
        state.personNote("copied", "", false, System.currentTimeMillis());
        refreshScreen();
    }

    /** One of the launcher's notification switches, from the overlay's settings. */
    public void setNotify(String key, boolean on) {
        state.setPref(key, on);
        bridge.send(Protocol.notifySet(key, on));
        refreshScreen();
    }

    /**
     * The card kinds the player turned off here, to a launcher that keeps its own notifications for them. Without a
     * world (the title screen, the server list) no card can show: every kind goes to the launcher then.
     */
    public void sendCards() {
        if (state.cards2()) {
            boolean world = Minecraft.getInstance().level != null;
            bridge.send(Protocol.cards(world ? settings.get().offGroups() : OverlaySettings.ALL_CARDS));
        }
    }

    /** The player's own friend code to the clipboard ("Kopyalayın"). */
    public void copyCode() {
        String code = state.myCode();
        if (!code.isEmpty()) {
            Minecraft.getInstance().keyboardHandler.setClipboard(code);
            state.personNote("code_copied", "", false, System.currentTimeMillis());
            refreshScreen();
        }
    }

    /** A {@code connect} with a label right after the player's "Katılın" on a world invite: that friend's world. */
    private void noteWorldConnect(JsonObject frame) {
        String label = Protocol.str(frame, "label", "");
        if (label.isEmpty() || pendingWorld == null || monotonicMs() - pendingWorldAt > 15 * 60_000L) {
            return;
        }
        worldFriend = pendingWorld;
        worldTarget = ServerTarget.of(Protocol.str(frame, "host", null), Protocol.num(frame, "port", -1));
        pendingWorld = null;
    }

    private void onBridgeStatus(BridgeClient.Status status, String reason) {
        host.onBridgeStatus(status);
        state.setStatus(status, reason);
        if (status != BridgeClient.Status.ONLINE) {
            // No launcher keeps a language pick until the next welcome.
            Texts.language().offline();
            toasts.clear();
            // Nothing of voice chat stays without the launcher (it says it all again when it comes back).
            voice.clear();
            voiceHud.clear();
            ringShown = null;
            ringsSeen.clear();
            // No permit can come now: a server waiting for one hears there is none.
            link.onClear();
            // Every face asks for its picture again once the launcher is back.
            Avatars.offline();
            Capes.off();
            // SQOL-O: the launcher forgets a text field's keyboard with the connection; a new one asks again.
            textFocus.reset();
        }
        refreshScreen();
    }

    private void showToast(OverlayState.ToastRequest t) {
        Minecraft mc = Minecraft.getInstance();
        OverlayScreen panel = Compat.screen(mc) instanceof OverlayScreen s ? s : null;
        OverlayState.Conversation conv = state.conversation(t.conversation());
        if (t.conversation() != null) {
            lastToastConversation = t.conversation();
            lastToastAt = System.currentTimeMillis();
        }
        // OVL-SOC2: the key opens the panel where a social card's answer is (only when that card went up).
        lastToastPage = null;
        if (ToastCard.kindOf(t.kind()) == ToastCard.Kind.SOCIAL && settings.get().showsKind(t.kind())) {
            lastToastPage = t.conversation() != null ? OverlayScreen.Page.CHATS : OverlayScreen.Page.FRIENDS;
            lastToastPageAt = System.currentTimeMillis();
        }
        // SQOL-O: a card of the voice room's chat counts what waits there (the launcher gathered them for four seconds).
        toasts.show(t, conv != null && conv.crew(), panel == null ? null : panel.openConversation(), panel != null,
            settings.get(), key.keyName(), hintLine(), reducedMotion(), state.roomUnread(t.conversation()));
    }

    // ---- Voice chat (VOICE-O) -------------------------------------------------------------------------------

    /** Voice chat as the launcher shows it. */
    public VoiceState voice() {
        return voice;
    }

    /** After a voice chat frame: the HUD's corner, the notices and press results, the ring's card. */
    private void onVoice() {
        long now = monotonicMs();
        VoiceState.Room room = voice.room();
        voiceHud.speaking(room, voice.speakers(), now);
        voiceHud.me(room == null ? null : room.me(), now);
        if (room == null) {
            voiceHud.clear();
        }
        for (VoiceState.Notice notice = voice.takeNotice(); notice != null; notice = voice.takeNotice()) {
            String text = VoiceWords.notice(notice);
            if (text != null) {
                voiceNote(text, VoiceWords.noticeError(notice));
            }
        }
        VoiceState.Result result = voice.takeResult();
        if (result != null) {
            String name = voiceNames.getOrDefault(result.who(), "");
            if (result.ok() && result.act().equals("kick")) {
                voiceNote(Texts.str("voice.person.kicked", VoiceState.shown(name, VoiceWords.WORDS)), false);
            } else if (!result.ok() && result.act().equals("share-hold")) {
                // SQOL-O: "Duraklatın" / "Sürdürün" did not go (the share is still starting, or its source closed).
                voiceNote(Texts.str(holdAsked ? "share.note.pause_failed" : "share.note.resume_failed"), true);
            } else if (!result.ok()) {
                String text = VoiceWords.refusal(result.reason(), name);
                if (text != null) {
                    voiceNote(text, true);
                }
            }
        }
        syncRing();
    }

    /**
     * A voice chat sentence: under the panel's lists while it is open, else a short note in the toasts' corner (above
     * the screen while no world is open: voice chat goes on from the title screen).
     */
    private void voiceNote(String text, boolean error) {
        if (Compat.screen(Minecraft.getInstance()) instanceof OverlayScreen) {
            state.personNoteText(text, error, System.currentTimeMillis());
        } else {
            toasts.voiceNote(ToastCard.note(text), settings.get(), reducedMotion());
        }
    }

    /**
     * The ring's card: up while a ring rings that the open panel has not shown (its card shows the oldest ring on every
     * page; another one comes up here once the panel closes), down when it stops; while it is up and nothing of the
     * launcher's rings (its window is away), the call's cue sounds every few seconds.
     */
    private void syncRing() {
        long wall = System.currentTimeMillis();
        List<VoiceState.Ring> rings = voice.rings(wall);
        OverlayScreen panel = Compat.screen(Minecraft.getInstance()) instanceof OverlayScreen s ? s : null;
        boolean panelOpen = panel != null;
        String inPanel = panelOpen ? panel.shownRing() : null;
        if (inPanel != null && ringsSeen.add(inPanel) && !inPanel.equals(ringShown) && voice.sound()) {
            // A new ring on the panel's card: the call's cue once, as a message the panel shows still sounds.
            Sounds.play(Sounds.Cue.CALL, settings.get(), monotonicMs());
        }
        ringsSeen.removeIf(room -> voice.ring(room) == null);
        VoiceState.Ring want = null;
        if (!panelOpen) {
            for (VoiceState.Ring ring : rings) {
                if (!ringsSeen.contains(ring.room())) {
                    want = ring;
                    break;
                }
            }
        }
        String wantRoom = want == null ? null : want.room();
        if (!Objects.equals(wantRoom, ringShown)) {
            if (ringShown != null) {
                toasts.endRing(RING_KEY + ringShown);
            }
            ringShown = null;
            if (want != null && toasts.ringable()) {
                ToastCard card = ToastCard.ring(want.name(), want.from(), want.with().isEmpty() ? null
                    : VoiceWords.names(want.with()), key.keyName(), hintLine());
                if (toasts.ring(card, RING_KEY + want.room(), want.until() - wall, settings.get(), reducedMotion())) {
                    ringShown = want.room();
                    ringSoundAt = 0;
                }
            }
        }
        if (ringShown != null && voice.sound()) {
            long now = monotonicMs();
            if (ringSoundAt == 0 || now - ringSoundAt >= RING_EVERY_MS) {
                ringSoundAt = now;
                Sounds.play(Sounds.Cue.CALL, settings.get(), now);
            }
        }
    }

    /** "Mikrofon" in the panel: off ({@code true}) or on again (which ends deafening too). */
    public void voiceMute(boolean on) {
        voiceSend(Protocol.voiceMute(on));
    }

    /** "Sağırlaştırın" in the panel. */
    public void voiceDeaf(boolean on) {
        voiceSend(Protocol.voiceDeaf(on));
    }

    /** "Ayrılın" (and "İptal" while the player's call rings). */
    public void voiceLeave() {
        voiceSend(Protocol.voiceLeave());
    }

    /** OVL-SHARE: "Oyunu Paylaşın". */
    public void voiceShareGame() {
        voiceSend(Protocol.voiceShareGame());
    }

    /** OVL-SHARE: "Paylaşımı Durdurun" on the player's share {@code n}. */
    public void voiceShareStop(int n) {
        voiceSend(Protocol.voiceShareStop(n));
    }

    /** SQOL-O: "Duraklatın" ({@code on}) or "Sürdürün" on the player's share {@code n}; a refusal is said as a note. */
    public void voiceShareHold(int n, boolean on) {
        holdAsked = on;
        voiceSend(Protocol.voiceShareHold(n, on));
    }

    /** SQOL-O: the last "Duraklatın" ({@code true}) or "Sürdürün" pressed, for the words of a refusal. */
    private boolean holdAsked;

    /** SQOL-O: what the launcher was told about a text field here having the keyboard. */
    private final TextFocusGuard textFocus = new TextFocusGuard();

    /** SQOL-O: tells the launcher when a text field here gains or loses the keyboard (once it asked). */
    private void lookTextFocus() {
        Boolean word = textFocus.look(TextFocus.now(Minecraft.getInstance()), monotonicMs());
        if (word != null && bridge != null) {
            bridge.send(Protocol.textFocus(word));
        }
    }

    /**
     * SHARE-LIVE: the live card on {@code u}'s "YAYINDA" opened: the launcher answers {@code voice-thumb}. Quiet when the
     * launcher is away (the card waits on the dimmed face, no note).
     */
    public void voiceThumb(String room, String u, int n) {
        bridge.send(Protocol.voiceThumb(room, u, n));
    }

    /** "Katılın" ({@code join}) or "Reddedin" on a ring: it rings no more here either way. */
    public void voiceAnswer(String room, boolean join) {
        ringsSeen.add(room);
        voiceSend(Protocol.voiceAnswer(room, join));
        syncRing();
    }

    /** "Ses seviyesi" for someone in the room, in percent. */
    public void voiceVolume(String id, String name, int percent) {
        voiceNames.put(id, name);
        voiceSend(Protocol.voiceVolume(id, percent));
    }

    /** "Sizin için Susturulsun" ({@code on}) or its undo. */
    public void voiceMuteForMe(String id, String name, boolean on) {
        voiceNames.put(id, name);
        voiceSend(Protocol.voiceMuteForMe(id, on));
    }

    /** A leader's or moderator's row: {@code mute}, {@code unmute}, {@code kick}, {@code mod}, {@code unmod}. */
    public void voiceModerate(String id, String name, String act) {
        voiceNames.put(id, name);
        voiceSend(Protocol.voiceModerate(id, act));
    }

    /** "Arayın". */
    public void voiceCall(String friendId, String name) {
        voiceNames.put(friendId, name);
        voiceSend(Protocol.voiceCall(friendId));
    }

    /** "Odaya Davet Edin". */
    public void voiceInvite(String friendId, String name) {
        voiceNames.put(friendId, name);
        voiceSend(Protocol.voiceInvite(friendId));
    }

    /** "Katılın" on one of the crew's rooms in crew chat's "Sesli" (OVL-SOC). */
    public void voiceJoinCrew(String crew, String room) {
        voiceSend(Protocol.voiceJoin(crew, room));
    }

    /** "Yeni oda" in crew chat's "Sesli" (OVL-SOC): the player opens one and joins it. */
    public void voiceNewRoom(String crew) {
        voiceSend(Protocol.voiceNewRoom(crew));
    }

    /** Sends a voice press; when it cannot go at all the panel says so at once. */
    private void voiceSend(JsonObject frame) {
        if (!bridge.send(frame)) {
            state.personNoteText(Texts.str("voice.refused.failed"), true, System.currentTimeMillis());
        }
        refreshScreen();
    }

    /** What the next key hint says on this computer (KEY-HINT, {@link KeyHint}). */
    private KeyHint.Line hintLine() {
        OverlaySettings s = settings.get();
        return KeyHint.line(s.showKeyHint(), key.functionKey(), laptop, mac, s.keyUsed(), s.fnNeeded());
    }

    /**
     * KEY-HINT: a key event the game's window heard ({@code KeyboardHandlerMixin}: GLFW's key, scancode and action, as
     * the game gets them; render thread). Looked at only while a toast with the key's hint is on screen and the hint
     * still learns (a laptop or a Mac, the key on F1 to F12 and never yet opening the panel here); nothing of it is kept
     * but the conclusion. A Mac's fn is remembered for a moment; elsewhere a key the top row sent instead of the F-key
     * turns the hint on screen into the Fn line at once, and every later one.
     */
    public void heardKey(int glfwKey, int scancode, int action) {
        if (!laptop || !toasts.keyHintShowing()) {
            return;
        }
        OverlaySettings s = settings.get();
        if (s.keyUsed() || !key.functionKey()) {
            return;
        }
        if (KeyHint.macFn(glfwKey, scancode, mac)) {
            macFnAt = monotonicMs();
            return;
        }
        if (!s.fnNeeded() && KeyHint.media(glfwKey, action, mac)) {
            updateSettings(x -> x.withFnNeeded(true));
            toasts.rehint(hintLine());
        }
    }

    /** The keyboard counts as one that may need Fn for F1 to F12, or not (the scenario driver shows the Fn line). */
    public void laptopForDriver(boolean on) {
        laptop = on;
    }

    private void refreshScreen() {
        if (Compat.screen(Minecraft.getInstance()) instanceof OverlayScreen screen) {
            screen.onStateChanged();
        }
    }

    private static long monotonicMs() {
        return System.nanoTime() / 1_000_000L;
    }

    private static String version(String modId) {
        return FabricLoader.getInstance().getModContainer(modId)
            .map(c -> c.getMetadata().getVersion().getFriendlyString())
            .orElse("unknown");
    }
}
