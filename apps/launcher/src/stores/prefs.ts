import { create } from "zustand";
import { persist } from "zustand/middleware";
import type { LanguageChoice } from "@/lib/i18n";

export type GameStartBehavior = "keep" | "minimize" | "tray" | "close";
/**
 * Settings → Genel → "Pencereyi kapatınca launcher": "quit" unless a game or AFK accounts keep it
 * (a job the player started finishes first), or always stay in the tray (shell/close-button.ts).
 */
export type CloseBehavior = "quit" | "tray";
export type CleanupSetDays = 30 | 60 | 90;
export type UpdateChannel = "stable" | "beta";
/**
 * The one-time look at this computer (features/perf): "todo" until it is decided, "switched"
 * while the launcher has turned Performance mode on and not yet said so, "done" afterwards.
 */
export type PerfAdvice = "todo" | "switched" | "done";

/**
 * Launcher preferences. UI-only ones stay here; the ones the backend needs (channel, Discord,
 * download limits) are mirrored to the Rust settings file when that command lands.
 */
interface PrefsState {
  performanceMode: boolean;
  /** The player switched Performance mode themselves: the launcher never changes or offers it. */
  perfTouched: boolean;
  perfAdvice: PerfAdvice;
  /**
   * Settings → Görünüm "Animasyonları azalt" (BETA-FB): fades only, as under the system's reduced
   * motion; Performance mode does the same (main.tsx, @pl/ui reduced-motion). Stays on this
   * computer, as the system's own setting does.
   */
  reduceMotion: boolean;
  particles: boolean;
  /** Settings → Görünüm "Sezon Teması" (SEASON-2220): the launcher wears winter, the feasts... */
  seasonTheme: boolean;
  sounds: boolean;
  soundVolume: number;
  /** Settings → Genel → Dil: "auto" (Turkish in Turkey or on a Turkish system) or the player's. */
  language: LanguageChoice;
  selectedInstanceId: string | null;
  autoJoin: boolean;
  /**
   * AUTOJOIN: where each instance goes on Projects after the lobby's login (instance id → Studio's
   * sub-server id, "play.projects.gg → SkyBlock"); missing: the lobby. Kept per instance: the pick
   * belongs to the address beside it.
   */
  autoJoinRoutes: Record<string, string>;
  onGameStart: GameStartBehavior;
  startOnBoot: boolean;
  closeBehavior: CloseBehavior;
  /** System notifications while the launcher is in the background (long installs, friends). */
  desktopNotifications: boolean;
  /** Settings → Genel: every screenshot taken in game goes to the clipboard (src-tauri shot_copy). */
  copyScreenshots: boolean;
  /**
   * Settings → Genel "Oyun içi katman" (OVL2): the official pack installs the overlay's mod and
   * each game start gets a bridge to it (features/overlay, src-tauri overlay.rs).
   */
  inGameOverlay: boolean;
  /**
   * Settings → Genel "Sohbette emoji seçici" (CHAT-EMOJI): the chat screen's emoji button in the
   * game. The overlay's mod goes into an install for it too; with the overlay off it runs alone.
   */
  chatEmoji: boolean;
  /**
   * Settings → Genel "Ekip Pelerinleri Görünsün" (CREW-CAPE), one of the overlay's choices: players
   * wear their crews' capes in the player's game, on every server.
   */
  crewCapes: boolean;
  /**
   * Settings → Genel "Sunucu Pencerelerinde İlk Yazı Kutusunu Seç" (DIALOG-FOCUS), one of the
   * overlay mod's client tweaks: a server window with a text box opens with its first box ready
   * to type in. The mod goes into an install for it too, with the two switches above off as well
   * (features/overlay/tweaks.ts, Rust's `ClientTweaks`).
   */
  dialogFocus: boolean;
  /**
   * Settings → Genel "Sunucu Pencerelerinde Şifreleri Gizle" (TIP-EYE), a client tweak too: a
   * server window's text box under a text that asks for a password shows dots, with an eye beside
   * it that shows what was typed.
   */
  passwordEye: boolean;
  /**
   * Settings → Genel "İpuçlarını Ekrana Sığdır" (TIP-EYE), a client tweak too: a tooltip that would
   * run off the top of the screen (Minecraft 26.2+, with room below) stays readable on it.
   */
  tooltipFit: boolean;
  /**
   * Settings → Genel "Sunucu Pencerelerinde Fare Tekerleği Çalışsın" (DIALOG-WHEEL), a client tweak
   * too: in a server window whose list scrolls with arrows (ProLib's dialog menus), a wheel notch
   * does what one click on the arrow does.
   */
  dialogWheel: boolean;
  /**
   * Settings → Genel "Hızlı kaynak paketi yükleme" (FASTPACK): the overlay mod loads servers' packs
   * quicker and the official pack installs its fast-pack mod, while Studio's `features.fastPacks`
   * is on too (features/fastpack, src-tauri fastpack.rs).
   */
  fastPacks: boolean;
  /**
   * Settings → Genel "Sunucuların Kaynak Paketleri Hatırlansın" (PACK-MEMORY), under it and in
   * effect only with it: the overlay mod keeps the packs of the servers joined in the last 7 days
   * and loads a server's with the game's start (features/fastpack, src-tauri fastpack.rs).
   */
  packMemory: boolean;
  /**
   * Settings → Genel "Hesapları Oyun İçi Hesap Değiştiriciye Ekle" (SRV-ACC): before a game starts,
   * the username accounts join the In-Game Account Switcher's list while Studio's
   * `features.iasSync` is on too (features/ias-sync, src-tauri ias.rs).
   */
  iasSync: boolean;
  updateChannel: UpdateChannel;
  autoDownloadUpdates: boolean;
  discordEnabled: boolean;
  discordShowServer: boolean;
  /**
   * OVL-RPC "Sunucu Adresini Göster": Discord shows the address of a server other than Projects'
   * (off: Discord shows it to everyone who sees the player, not only friends).
   */
  discordShowAddress: boolean;
  /**
   * RPC-PLUS, on by default (the owner, 10 Nov 2026: what does a player no social harm is shown):
   * "Ekibiyle" while crewmates play on Projects with the player, how many of the crew, the worn
   * crew's name, the official pack and version, the time played.
   */
  discordShowCrew: boolean;
  discordShowCrewCount: boolean;
  discordShowCrewName: boolean;
  discordShowPack: boolean;
  discordShowElapsed: boolean;
  concurrentDownloads: number;
  verifyOnLaunch: boolean;
  /** Settings → İndirmeler: the selected instance downloads while the launcher is idle. */
  backgroundPrepare: boolean;
  /** The v1 import was offered once (first start). */
  legacyOffered: boolean;
  /** The first-run welcome (account, v1 import, Projects instance) was completed or skipped. */
  onboarded: boolean;
  /** "Still running in the tray" was explained once. */
  trayHintShown: boolean;
  /**
   * PACK-OFFER: official family members the official instance was told about (pack ids) and
   * offers hidden on an instance (`<instance id>:<pack id>`).
   */
  packOffersSeen: string[];
  /** Maximum memory for new instances; `null` = recommended for this machine. */
  defaultMaxMemoryMb: number | null;
  /** Extra JVM arguments for new instances. */
  defaultJvmArgs: string;
  /** Snapshot (development) versions are listed when creating instances and switching versions. */
  showSnapshots: boolean;
  /** Settings → Veri → Temizlik: version sets not played for this many days are offered. */
  cleanupSetDays: CleanupSetDays;
  /** When the cleanup reminder was last shown (ms), and the gain it showed. */
  cleanupRemindedAt: number | null;
  cleanupRemindedBytes: number;
  set: <K extends keyof PrefValues>(key: K, value: PrefValues[K]) => void;
  selectInstance: (id: string) => void;
  setAutoJoin: (on: boolean) => void;
  /** AUTOJOIN: the instance's sub-server (its id), or `null` for the lobby. */
  setAutoJoinRoute: (instanceId: string, subServer: string | null) => void;
  /** The player's own switch (Settings, the palette, a toast's button): marks `perfTouched`. */
  setPerformanceMode: (on: boolean) => void;
}

export type PrefValues = Omit<
  PrefsState,
  "set" | "selectInstance" | "setAutoJoin" | "setAutoJoinRoute" | "setPerformanceMode"
>;

export const usePrefs = create<PrefsState>()(
  persist(
    (set) => ({
      performanceMode: false,
      perfTouched: false,
      perfAdvice: "todo",
      reduceMotion: false,
      particles: true,
      seasonTheme: true,
      sounds: true,
      soundVolume: 35,
      language: "auto",
      selectedInstanceId: null,
      autoJoin: true,
      autoJoinRoutes: {},
      onGameStart: "minimize",
      startOnBoot: false,
      closeBehavior: "quit",
      desktopNotifications: true,
      copyScreenshots: false,
      inGameOverlay: true,
      chatEmoji: true,
      crewCapes: true,
      dialogFocus: true,
      passwordEye: true,
      tooltipFit: true,
      dialogWheel: true,
      fastPacks: true,
      packMemory: true,
      iasSync: true,
      updateChannel: "stable",
      autoDownloadUpdates: true,
      discordEnabled: true,
      discordShowServer: true,
      discordShowAddress: false,
      discordShowCrew: true,
      discordShowCrewCount: true,
      discordShowCrewName: true,
      discordShowPack: true,
      discordShowElapsed: true,
      concurrentDownloads: 16,
      verifyOnLaunch: false,
      backgroundPrepare: true,
      legacyOffered: false,
      onboarded: false,
      trayHintShown: false,
      packOffersSeen: [],
      defaultMaxMemoryMb: null,
      defaultJvmArgs: "",
      showSnapshots: false,
      cleanupSetDays: 60,
      cleanupRemindedAt: null,
      cleanupRemindedBytes: 0,
      set: (key, value) => set({ [key]: value } as Partial<PrefsState>),
      selectInstance: (selectedInstanceId) => set({ selectedInstanceId }),
      setAutoJoin: (autoJoin) => set({ autoJoin }),
      setAutoJoinRoute: (instanceId, subServer) =>
        set((state) => {
          const { [instanceId]: _previous, ...rest } = state.autoJoinRoutes ?? {};
          return {
            autoJoinRoutes: subServer === null ? rest : { ...rest, [instanceId]: subServer },
          };
        }),
      setPerformanceMode: (performanceMode) => set({ performanceMode, perfTouched: true }),
    }),
    { name: "pl.prefs", version: 7, migrate: migratePrefs },
  ),
);

/**
 * Saved preferences of older versions.
 *
 * Version 3 (L1, 18 Oct 2026): the language is automatic (Turkish in Turkey or on a Turkish
 * system, English otherwise) unless the player picks one. A saved "tr" was never a choice
 * (Turkish was the only language then), so it becomes "auto": players in Turkey see no change,
 * players abroad on an English system get English. A saved "en" stays the player's.
 *
 * Version 4 (TRAY1, 20 Oct 2026): the switch "Kapatınca tepside çalışmaya devam etsin"
 * (`closeToTray`, on by default) gives way to `closeBehavior`, and everyone starts on the new
 * default "quit". The store saves every value, so a saved `true` cannot tell the untouched
 * default from a choice; nearly all of them are the default, and a saved `false` already meant
 * quitting.
 *
 * Version 5 (DIALOG-FOCUS, 10 Nov 2026): the overlay mod's client tweaks come on by default and
 * bring the mod into an install by themselves. A player with "Oyun içi katman" and "Sohbette
 * emoji seçici" both off took the mod out of their games (or the crash help did): the tweaks start
 * off for them, so the mod stays out (Rust's saved copy moves the same way,
 * `OverlayConfig::from_saved`).
 *
 * Version 6 (TIP-EYE, 26 Nov 2026): two more client tweaks ("Sunucu Pencerelerinde Şifreleri
 * Gizle", "İpuçlarını Ekrana Sığdır"), on by default. For a player with both switches off they
 * start off as the first one did, so no new part of the mod comes into their games on its own
 * (Rust's saved copy: a tweak it does not name).
 *
 * Version 7 (DIALOG-WHEEL, 14 Dec 2026): one more client tweak ("Sunucu Pencerelerinde Fare
 * Tekerleği Çalışsın"), on by default, off for a player with both switches off as the ones before.
 */
export function migratePrefs(persisted: unknown, version: number): PrefValues {
  const prefs = {
    ...(persisted as Partial<PrefValues> & { language?: string; closeToTray?: unknown }),
  };
  if (version < 3) prefs.language = prefs.language === "en" ? "en" : "auto";
  if (version < 4) {
    delete prefs.closeToTray;
    prefs.closeBehavior = "quit";
  }
  if (version < 5 && prefs.inGameOverlay === false && prefs.chatEmoji === false) {
    prefs.dialogFocus = false;
  }
  if (version < 6 && prefs.inGameOverlay === false && prefs.chatEmoji === false) {
    prefs.passwordEye = false;
    prefs.tooltipFit = false;
  }
  if (version < 7 && prefs.inGameOverlay === false && prefs.chatEmoji === false) {
    prefs.dialogWheel = false;
  }
  return prefs as PrefValues;
}
