// CRASH-NATIVE: what a crash itself points at, said in place of its kind's words (tr-crash-native.ts).
export const enCrashNative = {
  driverCrash: {
    title: "The graphics driver closed the game",
    hint: "Update your graphics driver. If it keeps happening, turn off shaders and lower the render distance.",
  },
  macDriverCrash: {
    title: "The graphics driver closed the game",
    hint: "On a Mac the graphics driver updates with macOS. Update macOS, and if it keeps happening, turn off shaders and lower the render distance.",
  },
  macGraphics: {
    hint: "On a Mac the graphics driver updates with macOS. Update macOS and try again.",
  },
  driverOrOverlay: {
    title: "The game closed suddenly",
    hint: "Close programs that run over the game, like an FPS counter or a screen recorder, and update your graphics driver.",
  },
  securityProgram: {
    title: "Security software closed the game",
    hint: "Add the launcher to your security software's exceptions and try again.",
  },
  sound: {
    title: "The sound system closed the game",
    hint: "Update your sound driver and open the game again.",
  },
  soundDevice: {
    title: "The sound device didn't answer",
    hint: "The game froze while it waited for your sound device. Play again.",
  },
  macWindow: {
    title: "The game couldn't open its window",
    hint: "On a Mac this happens now and then with older Minecraft versions. Play again.",
  },
  freezeMemory: {
    hint: "Your computer ran out of memory for the game. Close other programs like your browser and lower the render distance.",
  },
  freezeMemoryAgain: {
    hint: "Your computer is low on memory for this game. Keep other programs closed while you play, set the render distance to 6 and don't use shaders.",
  },
  freezeAgain: {
    hint: "Turn off shaders and resource packs and set the render distance to 8. If it keeps happening, update your graphics driver.",
  },
};
