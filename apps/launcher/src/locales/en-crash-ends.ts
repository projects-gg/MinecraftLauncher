// CRASH-ENDS: the crash dialog's next steps when the same crash comes back (lighter graphics, the
// game files) and, at the end, what is left to the player.
export const enCrashEnds = {
  viewOff: "Lower the Render Distance",
  shaderOff: "Turn Off the Shader",
  soundOff: "Use the Default Sound Device",
  splashOff: "Turn Off Forge's Loading Screen",
  viewDone: "Render distance is now {{count}}.",
  shaderDone: "The shader is off.",
  soundDone: "The game's sound will come from the default device.",
  splashDone: "Forge's loading screen is off.",
  /** CRASH-2220: a crash the launcher answers by itself, in one line. */
  cover: {
    again: "The game couldn't start. Starting it again.",
    closed: "The game closed. Starting it again.",
    files: "Repairing damaged game files and starting the game again.",
    repairing: "The game couldn't start. Installing the missing mods.",
    repairingFiles: "Repairing the mods.",
    installed: "Installed {{names}}. Starting the game again.",
    added: "Installed {{names}}.",
    repaired: "Replaced damaged mod files. Starting the game again.",
    splash: "Turned off Forge's loading screen. Starting the game again.",
    undo: "Undo",
    undone: "The change was undone.",
  },
  /** The driver's own page, and what to do there. */
  driverPage: "Download the Driver",
  driverHow: "Download and install the graphics driver from {{vendor}}'s site, then play again.",
  files: "Repair Files and Play",
  filesLead: "A game file may be damaged.",
  packsLead: "One of your resource packs may be broken.",
  heavyLead: "The game may be too heavy for your computer.",
  shaderLead: "The shader may not work with your graphics driver.",
  mipmapsLead: "The mipmap setting may have closed the game.",
  frozenLead: "The game may have frozen in this mod.",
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
    sound:
      "Unplug your headset and plug it back in, or pick another sound output on your computer, then play again.",
    support: "Copy the summary in the Troubleshooter and send it to the support channel.",
  },
};
