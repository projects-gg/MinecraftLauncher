// CRASH-HEAL: the English of `tr-crash-heal.ts`.
export const enCrashHeal = {
  repeated_one: "This happened once.",
  repeated_other: "This happened {{count}} times in a row.",
  searchLead:
    "The launcher can find the mod behind it by starting the game a few times with some of your mods turned off.",
  searchAction: "Find the Problem Mod",
  transient:
    "Minecraft hit an error in its own code while loading. This is usually a one-time thing, so play again.",
  playAgain: "Play Again",
  close: "Close",
  search: {
    title: "Find the Problem Mod",
    starts:
      "The game will start a few times, each time with some of the mods you added turned off.",
    menu: "Press Play for each try. When the game reaches the main menu, close it. If it crashes, the launcher notes the result by itself.",
    safe: "Tries open in a separate folder: your worlds don't show in the list and none of your files are touched.",
    start: "Start",
    cancel: "Cancel",
    lastOpened: "The game opened on the last try.",
    lastCrashed: "The game crashed with the same error again on the last try.",
    lastEarly:
      "The last try didn't tell: the game closed before it reached the point where the error comes. Play the same try again.",
    lastOther:
      "The game crashed with a different error on the last try. Play the same try once more.",
    aside_one: "{{names}} is off for this try.",
    aside_other: "{{count}} mods are off for this try: {{names}}.",
    more: "{{names}} and {{count}} more",
    next: "Press Play. When the game reaches the main menu, close it.",
    left_one: "About 1 try left.",
    left_other: "About {{count}} tries left.",
    play: "Play",
    stop: "Stop",
    stopped: "The search stopped.",
    foundTitle: "Problem Mod Found",
    found: "The game opens with {{name}} off and crashes with it on.",
    needing_one: "This mod can't run without it and goes off too: {{names}}.",
    needing_other: "These mods can't run without it and go off too: {{names}}.",
    keep: "Keep It Off and Play",
    allOn: "Turn Everything Back On",
    kept_one: "{{names}} stays off. You can turn it on from the mods list any time.",
    kept_other: "{{names}} stay off. You can turn them on from the mods list any time.",
    notInModsTitle: "It's Not in Your Mods",
    notInMods: "The game crashed with all the mods you added turned off too.",
    unclearTitle: "No Single Mod Found",
    unclear:
      "The tries didn't agree. The crash may come from a few mods working together, or from something else.",
    reinstall: "Reinstall",
  },
};
