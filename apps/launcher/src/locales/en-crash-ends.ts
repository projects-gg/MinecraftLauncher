// CRASH-ENDS: the crash dialog's next steps when the same crash comes back (lighter graphics, the
// game files) and, at the end, what is left to the player.
export const enCrashEnds = {
  viewOff: "Lower the Render Distance",
  shaderOff: "Turn Off the Shader",
  viewDone: "Render distance is now {{count}}.",
  shaderDone: "The shader is off.",
  files: "Repair Files and Play",
  filesLead: "A game file may be damaged.",
  packsLead: "One of your resource packs may be broken.",
  heavyLead: "The game may be too heavy for your computer.",
  drawing: "It happened while the game was drawing the screen.",
  noMoreMemory: "This computer can't give the game more memory.",
  memoryTitle: "Your computer ran out of memory",
  memoryLead: {
    packs: "With resource packs off, the game uses less memory.",
    mipmaps: "With mipmaps off, the game uses less memory.",
    shader: "With the shader off, the game uses less memory.",
    viewDistance: "With a shorter render distance, the game uses less memory.",
  },
  modList: "Go to the Mod List",
  openHelp: "Open the Troubleshooter",
  left: {
    driver: "Update your graphics driver, then play again.",
    macUpdate: "On a Mac, graphics drivers come with macOS. Update macOS, then play again.",
    memory:
      "Your computer doesn't have enough memory for this game. Keep other programs like your browser closed while you play.",
    fewerMods: "This computer can't handle this many mods. Turn some off and play again.",
    ownMods: "One of the mods you added may be broken. Turn them off one at a time and try again.",
    programs:
      "The program over the game may still be running in the background. Close it and play again.",
    security:
      "Your security software may be blocking the game. Add the launcher to its exceptions and play again.",
    support: "Copy the summary in the Troubleshooter and send it to the support channel.",
  },
};
