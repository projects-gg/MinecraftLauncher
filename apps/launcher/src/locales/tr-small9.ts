// SMALL9: HOST1's small launcher leftovers. Short, titles in Title Case, no codes; the feature's name is
// "Dünyanı arkadaşlarına aç" (host1.md §1.1).
export const trSmall9 = {
  backups: {
    /** A world's backup the launcher took before the world first opened to friends. */
    beforeSharing: "Arkadaşlarınıza açılmadan önce",
  },
  join: {
    /**
     * A world invite's second line after its join failed, under the friend's name and beside
     * "Tekrar dene" or "Kur ve katıl": the toast's words, short, without a full stop like the
     * list's other lines (the name above is the subject where one is needed).
     */
    failed: {
      full: "Dünya doluydu",
      closed: "Dünyasını kapattı",
      removed: "Dünyadan çıkarıldınız",
      unreachable: "Bağlanılamadı",
      hostPackOld: "Oyunu yeniden açmasını söyleyin",
      mods: "Aynı modlar gerekiyor",
    },
    /** Home's line for an invite whose join met missing mods: the goal, the friend, and why its
     * button copies the install (the name stays without a suffix: "ile" fits every name). */
    homeMissingMods: "Katılmak için {{name}} ile aynı modlar gerekiyor",
  },
  palette: {
    /** Ctrl+K: the Worlds tab of the command bar's instance, where "Arkadaşlarınla oyna" is. */
    openWorld: "Dünyanızı Arkadaşlarınıza Açın",
    /** Ctrl+K while the player's world is open to friends: its sheet (never "açık dünya", the
     * game genre, and not the Worlds tab beside it). */
    manageWorld: "Paylaştığınız Dünyayı Yönetin",
  },
  settings: {
    /** Settings → Arkadaşlar: the feature by its name, with what it shares and what it keeps. */
    worlds: "Dünyanızı Arkadaşlarınıza Açın",
    worldsPrivacy:
      "IP adresiniz arkadaşlarınıza görünmez. Açık dünyanızı yalnız çağırdığınız arkadaşlarınız görür.",
    /** The way to do it, under the two sentences (CHAT-PROD leftovers: the feature's name read as a
     * button that was not there): Oyna's install's Worlds tab, where "Arkadaşlarınla oyna" is. */
    worldsGo: "Dünyalarınıza Gidin",
  },
};
