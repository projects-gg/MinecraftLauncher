package gg.projects.overlay.compat;

import com.mojang.blaze3d.Blaze3D;
import com.mojang.blaze3d.platform.InputConstants;
import java.net.URI;
import net.minecraft.client.Minecraft;
import net.minecraft.client.gui.components.ChatComponent;
import net.minecraft.client.gui.screens.Screen;

/**
 * What differs between Minecraft versions, for 26.4. One copy per version lives in src/<compat>/java; the
 * build picks the one for -Pmc= (build.gradle). How the game draws is beside it, in {@link GuiCompat}. Everything else in
 * the mod is shared.
 */
public final class Compat {
    /** The Minecraft version this copy is for. */
    public static final String VERSION = "26.4";

    /** The key type a keyboard key mapping uses. */
    public static final InputConstants.Type KEYBOARD = InputConstants.Type.KEYBOARD;

    /** The menu (application) key, SDL's scancode: opens the picked row's menu, as Shift+F10 (OVL-UX). */
    public static final int KEY_MENU = 101;

    private Compat() {
    }

    /**
     * Keys that type a character, as SDL scancodes (the game reads the keyboard through SDL3): a letter key
     * bound to the overlay still types while writing.
     */
    public static boolean typesCharacter(int key) {
        return (key >= 4 && key <= 39) || (key >= 44 && key <= 56) || key == 100;
    }

    /** Whether a keyboard key (an SDL scancode) is held down now. */
    public static boolean keyDown(Minecraft mc, int key) {
        return InputConstants.isKeyDown(key);
    }

    /**
     * Opens the chat the way T does (CHAT-EMOJI's key in the game), with the game's own refusal of a chat that is off.
     */
    public static void openChat(Minecraft mc) {
        mc.gui.openChatScreen(ChatComponent.ChatMethod.MESSAGE);
    }

    /** The screen on top, or null in the game. */
    public static Screen screen(Minecraft mc) {
        return mc.gui.screen();
    }

    public static void setScreen(Minecraft mc, Screen screen) {
        mc.gui.setScreen(screen);
    }

    /** The loading overlay is up (resources reloading). */
    public static boolean overlayShowing(Minecraft mc) {
        return mc.gui.overlay() != null;
    }

    /** F1: the HUD is hidden (screenshots, videos). */
    public static boolean hudHidden(Minecraft mc) {
        return mc.gui.hud.isHidden();
    }

    /** Opens a web address in the player's browser, the way the game opens a link from its chat. */
    public static void openUri(URI uri) {
        Blaze3D.openUri(uri);
    }

    /** A key event's scancode as GLFW passed it (KEY-HINT; the game calls it the keycode now). */
    public static int scancode(net.minecraft.client.input.KeyEvent event) {
        return event.keycode();
    }
}
