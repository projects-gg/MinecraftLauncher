package gg.projects.overlay.gametest;

import net.fabricmc.fabric.api.client.gametest.v1.context.ClientGameTestContext;
import net.minecraft.client.Minecraft;

/**
 * Another size for a test's window. Fabric's {@code resizeWindow} tells the game's screens and leaves out the game's own
 * call for a new size. Minecraft 26.4 draws with Vulkan, and there the next frame went in the new size into the window's
 * old, smaller images: the graphics driver drops the device for that (VK_ERROR_DEVICE_LOST) and the game ends. When a
 * player resizes the window, the game makes the call itself.
 */
@SuppressWarnings("UnstableApiUsage")
final class TestWindow {
    private TestWindow() {
    }

    /** Resizes the window, then has the game fit its images to it. No frame comes in between: the game waits for the test. */
    static void resize(ClientGameTestContext context, int width, int height) {
        context.getInput().resizeWindow(width, height);
        context.runOnClient(mc -> {
            try {
                Minecraft.class.getMethod("framebufferSizeChanged").invoke(mc);
            } catch (NoSuchMethodException e) {
                // Minecraft 26.1 has no such call: it draws with OpenGL only.
            } catch (ReflectiveOperationException e) {
                throw new IllegalStateException(e);
            }
        });
    }
}
