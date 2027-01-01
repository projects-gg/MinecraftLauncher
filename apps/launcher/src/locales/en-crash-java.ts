// CRASH-JAVA: the crash dialog for textures that did not fit, a mod that hid the loading screen,
// memory the computer cannot give, and the changes it makes in the game's options.
export const enCrashJava = {
  titles: {
    texturesTooLarge: "The textures didn't fit the graphics card",
  },
  hints: {
    texturesTooLarge:
      "The textures of your resource packs or mods are bigger than your graphics card can load.",
    outOfMemoryFull:
      "This computer can't give the game more memory. With fewer resource packs and mods, the game needs less.",
  },
  reasons: {
    skipsLoading: "Skips the loading screen, so the game opens before it's ready",
    frozenIn: "Was running when the game froze",
  },
  packsOff_one: "Turn Off the Resource Pack",
  packsOff_other: "Turn Off the Resource Packs",
  mipmapsOff: "Turn Off Mipmaps",
  packsDone_one: "Your resource pack is off.",
  packsDone_other: "{{count}} resource packs are off.",
  mipmapsDone: "Mipmaps are off.",
  undo: "Undo",
  undone: "Your settings are back.",
};
