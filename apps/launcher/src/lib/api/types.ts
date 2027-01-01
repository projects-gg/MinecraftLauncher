// UI-facing data shapes. They mirror the Rust crates' specta types; once a command is wired
// through tauri-specta, the generated type in `bindings.ts` replaces the one here.
import type { CrashAdvice, CrashStep, KickCause, QuickPlay } from "@/bindings";
import type { JavaChoice, JavaPrompt } from "./java-types";
import type { ModsNotice } from "./modcenter-types";
import type {
  CrashFileKind,
  CrashKind,
  CrashSuspect,
  MemoryAdvice,
  ModCheck,
  OptionsFixOffer,
  RollbackNote,
  RollbackOffer,
} from "./modhealth-types";
import type { SetBadge } from "./modsets-types";

export type LoaderKind = "vanilla" | "fabric" | "quilt" | "forge" | "neoForge";
export type NewsCategory = "update" | "event" | "announcement" | "patchNotes" | "community";
export type ParticleKind = "embers" | "sparks" | "snow" | "none";

export interface NewsItem {
  id: string;
  title: string;
  summary: string;
  body: string;
  coverUrl?: string;
  category: NewsCategory;
  publishedAt: string;
  pinned: boolean;
  featured: boolean;
  cta?: { label: string; url: string };
  /** From the Discord bot's news feed: links open only https:// and projects://, no remote images. */
  fromFeed?: boolean;
  /** The original Discord message ("Discord'da aç"). */
  sourceUrl?: string;
}

/**
 * One of Minecraft's own updates from the news feed: it only fills places Projects news leaves
 * empty and is never "new". Texts in the feed's language (Turkish); `en` for an English interface
 * (`lib/minecraft.ts` → `minecraftText`).
 */
export interface MinecraftNewsItem {
  id: string;
  /** Mojang's version id (`26.3`). */
  version: string;
  kind: "release" | "snapshot";
  title: string;
  summary: string;
  /** Markdown (links only https:// and projects://, no remote images). */
  body: string;
  /** The verified cover, or the season art for an entry without one. */
  coverUrl?: string;
  /** Shown until the cover is there (it may still be downloading). */
  coverBlurhash?: string;
  publishedAt: string;
  expiresAt: string;
  /** The official article on minecraft.net (https://). */
  url: string;
  en?: { title: string; summary?: string; body?: string };
}

export interface HeroConfig {
  imageUrl: string;
  videoUrl?: string;
  title: string;
  subtitle: string;
  newsId?: string;
  /** Studio's button text (the article button falls back to "Haberi oku"). */
  ctaLabel?: string;
  /** The button opens this link instead of an article. */
  ctaUrl?: string;
  particles: ParticleKind;
}

export interface BannerItem {
  id: string;
  level: "info" | "warning" | "event" | "critical";
  text: string;
  url?: string;
  /** The player may close it; a closed banner stays closed. */
  dismissible?: boolean;
  /** It leaves the screen at this moment. */
  endsAt?: string;
}

export interface EventItem {
  id: string;
  title: string;
  startsAt: string;
  /** When it ends (for an open-ended event, three hours after the start). */
  endsAt: string;
  /** The end is unknown: shown as started, without time left. */
  openEnded?: boolean;
  /** The news item about the event. */
  newsId?: string;
  url?: string;
  /** Among live events the highest leads the card (default 0). */
  priority?: number;
  /** On the server: while it is live the card offers "Katıl". */
  join?: boolean;
  /** From the Discord feed (config events win ties). */
  fromFeed?: boolean;
}

/** The patch notes box: the newest patch notes news, or else the official pack's changelog. */
export type PatchNotes =
  | {
      kind: "news";
      newsId: string;
      title: string;
      publishedAt: string;
      highlights: string[];
    }
  | {
      kind: "pack";
      packName: string;
      version: string;
      publishedAt: string;
      highlights: string[];
      /** Full notes (Markdown) when the pack publishes them. */
      changelog?: string;
    };

export interface Maintenance {
  title: string;
  message: string;
  until?: string;
}

/**
 * An active problem on the server's status page, from the Discord bot's feed: shown where the
 * maintenance notice goes while there is none. It never blocks anything.
 */
export interface HomeStatus {
  /** Services down, reachable only in part, or a warning posted on the status page. */
  level: "outage" | "degraded" | "notice";
  title: string;
  /** May be empty. */
  message: string;
  /** The status page (https:// only). */
  url?: string;
  /** It leaves the screen at this moment, refreshed or not. */
  expiresAt: string;
}

/** A community or social platform shown with its own mark. */
export type CommunityPlatform =
  | "wiki"
  | "discord"
  | "forum"
  | "instagram"
  | "tiktok"
  | "youtube"
  | "x"
  | "twitch"
  | "kick";

/** A link of the community row (`https://` only). */
export interface CommunityLink {
  platform: CommunityPlatform;
  url: string;
}

/** Studio's links (Settings → Hakkında): only https:// and projects:// ones arrive here. */
export interface ContentLinks {
  website?: string;
  discord?: string;
  store?: string;
  support?: string;
  /** The other links, by label; the community platforms are in `community`. */
  custom: Array<{ label: string; url: string }>;
  /**
   * Wiki, Discord, forum, then the social accounts, in this order (Home's news column, Settings →
   * Hakkında). Studio's addresses, or the built-in ones while it publishes none.
   */
  community: CommunityLink[];
}

/** The season looks this launcher knows (SEASON-AUTO, SEASON-2224); a newer Studio's reads as `none`. */
export const SEASON_KINDS = [
  "none",
  "halloween",
  "winter",
  "valentine",
  "ramadan",
  "aprilFools",
  "easter",
  "holiday",
  "event",
] as const;
export type SeasonKind = (typeof SEASON_KINDS)[number];

/** Studio's season calendar on the player's date. */
export interface SeasonState {
  kind: SeasonKind;
  /** Which feast a `holiday` is; missing, the date tells (`feastAt`, lib/season.ts). */
  feast?: Feast;
  /** When the look may change next (ISO): the home content is asked for again then. */
  until?: string;
}

/** Ramazan Bayramı, Kurban Bayramı. */
export type Feast = "ramadan" | "sacrifice";

export interface HomeContent {
  hero: HeroConfig;
  /** Missing: no season (the welcome content, older previews). */
  season?: SeasonState;
  banners: BannerItem[];
  events: EventItem[];
  news: NewsItem[];
  /** Minecraft's updates, newest first: only where `news` leaves room (never new, never pinned). */
  minecraft: MinecraftNewsItem[];
  patchNotes?: PatchNotes;
  /** Missing before anything is published (the built-in addresses stand in). */
  links?: ContentLinks;
  /** The server is in maintenance (published by Studio). */
  maintenance?: Maintenance;
  /** An active problem on the status page; never set while `maintenance` is. */
  status?: HomeStatus;
  /** SOC-NEXT's screens in the friends feature (`features.socNext` with `features.friends`). */
  socNext?: boolean;
  /** "Sürümü Değiştir" for the official pack's mods (`features.packEdit`, PACK-EDIT). */
  packEdit?: boolean;
  /** "Sunucu Hesapları" in the account center (`features.serverAccounts` with `friends`, SRV-ACC). */
  serverAccounts?: boolean;
  /** Settings → Genel shows "Hesapları Oyun İçi Hesap Değiştiriciye Ekle" (`features.iasSync`). */
  iasSync?: boolean;
  /** "Özel" in "Yeni Kurulum" (`features.customVersions`, CUSTOM-VER). */
  customVersions?: boolean;
  /** True when the content came from the local cache because the network failed. */
  offline: boolean;
}

/** Whether the last content refresh reached the servers. */
export interface ContentStatus {
  offline: boolean;
}

export interface ServerStatus {
  name: string;
  address: string;
  online: boolean;
  players: number;
  maxPlayers: number;
  latencyMs?: number;
  /** The server's own icon, when its ping sends one. */
  iconUrl?: string;
}

export type InstanceIcon =
  | "grass"
  | "swords"
  | "pickaxe"
  | "potion"
  | "dragon-egg"
  | "tower"
  | "map"
  | "compass";

export interface InstanceSummary {
  id: string;
  name: string;
  icon: InstanceIcon;
  mcVersion: string;
  loader: LoaderKind;
  loaderVersion?: string;
  managed: boolean;
  lastPlayedAt?: string;
  playTimeSecs: number;
  state: "ready" | "needsInstall" | "needsUpdate";
  autoJoin?: string;
  /** Library group; absent for instances without one. */
  group?: string;
  /** ISO time the instance was created. */
  createdAt?: string;
  /**
   * CUSTOM-VER: the other installer's version it launches ("1.21.11-OptiFine_HD_U_J9"), shown in
   * place of the loader and game version; such an instance does not switch versions.
   */
  customVersion?: string;
}

export interface AccountSummary {
  id: string;
  kind: "microsoft" | "offline";
  username: string;
  /** The player's head (a tiny PNG), cut from the account's own skin; absent until cached. */
  headUrl?: string;
  active: boolean;
  /** ISO time the account was added. */
  addedAt?: string;
  /** ISO time the game was last started with it. */
  lastUsedAt?: string;
  /** Microsoft refused the saved session: only a new sign-in fixes it. */
  needsRelogin?: boolean;
  /** Pinned: listed first, in the player's order (the order of pinned accounts in the list). */
  pinned?: boolean;
  /** Bundled picture shown instead of the head (`preset:<slug>`, offline accounts). */
  avatar?: string;
}

/** What a Microsoft sign-in did (mirrors the command's `MicrosoftLoginOutcome`). */
export type MicrosoftLoginOutcome = "added" | "alreadyAdded" | "relogged" | "otherAccount";

export interface MicrosoftLoginResult {
  account: AccountSummary;
  outcome: MicrosoftLoginOutcome;
}

/** Whether a Microsoft account's saved session still works. */
export type SessionCheck = "valid" | "expired" | "unknown";

/** Mirrors pl-auth `LoginStep`. */
export type LoginStep =
  | "openingBrowser"
  | "waitingForBrowser"
  | "microsoft"
  | "xboxLive"
  | "xsts"
  | "minecraft"
  | "profile"
  | "done";

export type LaunchStage =
  | "metadata"
  | "java"
  | "libraries"
  | "assets"
  | "client"
  | "natives"
  | "loader"
  | "pack"
  /** A download stage that fetched nothing: it only checks the files already on disk. */
  | "checking";

export type LaunchEvent =
  | {
      type: "progress";
      stage: LaunchStage;
      percent: number;
      doneFiles: number;
      totalFiles: number;
      bytesPerSec: number;
      etaSecs?: number;
    }
  | { type: "offline" }
  | { type: "launching" }
  /**
   * The game process started; its window is not on screen yet ("Açılıyor"). `firstStart`: the
   * first start with this version and loader, which takes longer. `account`: the account it plays
   * with ("Oyunda" for that account alone, PLAY-ACCT).
   */
  | {
      type: "started";
      pid: number | null;
      /** The launcher's number for the game (PLAY-AGAIN: the page names it to close it). */
      game?: number | null;
      firstStart: boolean;
      account: GameAccount;
    }
  /** The game's window is on screen ("Oyunda"); once, never after the exit. */
  | { type: "windowShown" }
  | { type: "exited"; code: number | null; runtimeSecs: number }
  | {
      type: "crashed";
      title: string;
      hint: string;
      actions: string[];
      mods: string[];
      logFile: string | null;
      crashReport: string | null;
      kind: CrashKind;
      instanceId: string;
      /** Mods the crash points at, strongest evidence first. */
      suspects: CrashSuspect[];
      /** "Onar" has something to do. */
      repairable: boolean;
      /** The first strongly suspected mod that can be turned off. */
      turnOff: { file: string; name: string } | null;
      /** "Yeniden yükle" makes sense. */
      reinstall: boolean;
      /** Memory crashes: the maximum memory to retry with. */
      memory: MemoryAdvice | null;
      /** The instance's own JVM arguments stopped the JVM: "Argümanları sıfırla". */
      resetJvmArgs?: boolean;
      /** "Önceki Sürüme Dön" (REPAIR-RB). */
      rollback?: RollbackOffer | null;
      /** Why a mod that changed since the last game that worked cannot go back. */
      rollbackNote?: RollbackNote | null;
      /** What the file button opens: the crash report, the JVM's log or the game's own log. */
      openFile?: CrashFileKind | null;
      /** CRASH-HEAL: how many times in a row this crash happened (1 for a first one). */
      repeated?: number;
      /** A native crash while the game loaded that is mostly a one-off: "Tekrar Oyna" first. */
      transient?: boolean;
      /** "Sorunlu Modu Bul" is offered. */
      search?: boolean;
      /** CRASH-JAVA: a change to the game's options that answers the crash. */
      optionsFix?: OptionsFixOffer | null;
      /** CRASH-NATIVE: what the crash itself points at, said in place of its kind's words. */
      advice?: CrashAdvice | null;
      /** CRASH-ENDS: what the dialog's main button does, or what is left to the player. */
      step?: CrashStep | null;
    }
  /** CRASH-HEAL: a start of "Sorunlu Modu Bul" ended: the dialog shows the search's next step. */
  | { type: "crashSearch"; instanceId: string }
  | { type: "error"; message: string; details: string }
  /** `cancelLaunch` stopped the launch before the game started (not an error). */
  | { type: "cancelled" }
  | {
      type: "packUpdated";
      name: string;
      version: string;
      changelog?: string;
      changedFiles: number;
    }
  | ({ type: "modsNotice" } & ModsNotice)
  /**
   * PACK-EDIT: before the mod check the launcher fixed what it may fix alone; the launch goes on.
   * `upgraded`: pack mods moved to a newer version a mod of the player's needs; `turnedOff`: extra
   * copies of mods installed twice ("Geri Al" puts them back).
   */
  | {
      type: "modsAutoFixed";
      upgraded: Array<{ name: string; version: string; neededBy: string[] }>;
      turnedOff: Array<{ name: string; file: string }>;
    }
  | {
      /** The pack no longer offers this version; the installed set was launched as it is. */
      type: "packVersionDropped";
      minecraft: string;
      recommended?: string;
    }
  | {
      /** REPAIR-RB: the pack moved past the version that crashed; its held mods follow it again. */
      type: "packRollbackEnded";
      names: string[];
    }
  /**
   * "Devam et" into a world while `mods` break the game's direct entry into worlds and no overlay
   * opens it instead: the game starts on its main menu (OVL-FIX).
   */
  | { type: "worldFromTitle"; mods: string[] }
  /** The mods would certainly stop the game: it was not started. */
  | { type: "modsBlocked"; check: ModCheck }
  /** The instance's custom Java does not suit the game: it was not started (J1). */
  | ({ type: "javaMismatch" } & JavaPrompt)
  /** Some mods will not work; the game starts anyway. */
  | { type: "modsWarning"; check: ModCheck }
  /**
   * The official pack's mod keys clash in an older `options.txt`: the game was not started
   * (asked once per session: "Düzelt" or "Yine de başlat").
   */
  | { type: "keyClash"; check: ModCheck }
  /**
   * The session took screenshots (sent right before `exited`); `recent` are image URLs (newest
   * first), `newest` is the newest one's file name ("Kopyala" copies it).
   */
  | { type: "newScreenshots"; count: number; recent: string[]; newest: string }
  /** "Ekran görüntülerini panoya kopyala" could not copy a new screenshot (once per game). */
  | { type: "screenshotNotCopied" };

/** A world or server joined right after start (1.20+ quick play). */
export type QuickPlayTarget = QuickPlay;

/** Options of a launch. */
export interface LaunchOptions {
  /** Start even when the mod check finds problems that stop the game ("Yine de başlat"). */
  ignoreModIssues?: boolean;
  /** Join the instance's server whatever the auto-join setting ("Katıl" from the friends list). */
  autoJoin?: boolean;
  /**
   * Where the game goes behind Projects' lobby (a sub-server's id in Studio's list, null: it stays
   * in the lobby): every "Katıl" says it. Left out (OYNA): the player's own pick for the instance
   * (AUTOJOIN).
   */
  route?: string | null;
  /** "Devam et": join this world or server right away (wins over auto-join). */
  quickPlay?: QuickPlayTarget;
  /** The answer to the Java question of the previous attempt ("Kur ve oyna", "Yine de dene"). */
  java?: JavaChoice;
  /**
   * Play with this account instead of the selected one: a game "Bağlan" closes and starts again
   * keeps the account it played with (PLAY-ACCT).
   */
  account?: GameAccount;
  /**
   * CRASH-HEAL: a start of "Sorunlu Modu Bul": the game plays in the search's own folder (no
   * worlds, some mods left out) and its result moves the search on.
   */
  crashSearch?: boolean;
}

/**
 * The account a game plays with: its id in the account list and the name it plays as (a username
 * account renamed meanwhile still plays with the old one). Mirrors pl-mc `GameAccount`.
 */
export interface GameAccount {
  id: string;
  name: string;
}

/** Where "Devam et" goes: the world or server the instance played last. */
export interface ResumeTarget {
  kind: "world" | "server";
  name: string;
  lastPlayedAt?: string;
  /** The world's or the server's own icon. */
  iconUrl?: string;
  quickPlay: QuickPlayTarget;
}

/** What a dropped file is, read from its contents. */
export type DroppedKind = "mod" | "resourcePack" | "shaderPack" | "modpack" | "unknown";

export interface DroppedFile {
  path: string;
  name: string;
  kind: DroppedKind;
}

/** What happened to the files of a drop. */
export interface DropResult {
  added: DroppedFile[];
  /** A file of the same name is already there. */
  existing: DroppedFile[];
  unknown: DroppedFile[];
  /** Mods dropped onto an instance without a mod loader. */
  needsLoader: DroppedFile[];
  /** Mods not copied while the instance's mods were changing. */
  busy: DroppedFile[];
  modpacks: DroppedFile[];
  failed: DroppedFile[];
}

/** A point in the window, in CSS pixels from its top-left corner. */
export interface DragPoint {
  x: number;
  y: number;
}

/**
 * Files dragged over the window. `enter` carries the paths (before the drop); `position` is the
 * cursor (absent when the source cannot tell).
 */
export type FileDragEvent =
  | { type: "enter"; paths: string[]; position?: DragPoint }
  | { type: "over"; position?: DragPoint }
  | { type: "drop"; paths: string[]; position?: DragPoint }
  | { type: "leave" };

export interface OfficialPack {
  id: string;
  name: string;
  version: string;
  mcVersion: string;
  loader: LoaderKind;
  summary?: string;
}

/** One published member of the official pack family (PACK-OFFER). */
export interface FamilyMember {
  packId: string;
  name: string;
  version: string;
  minecraft: string;
  /** The member new installs get. */
  default: boolean;
}

/** The official pack family as the suggestions need it (PACK-OFFER). */
export interface OfficialFamily {
  /** Members with a Minecraft version, newest first (empty while nothing is published). */
  members: FamilyMember[];
  /** The member published for the asked Minecraft version, with its loader. */
  matched?: OfficialPack;
  /** The official instance and its Minecraft version, when there is one. */
  instanceId?: string;
  instanceMinecraft?: string;
  /** The player deleted the official instance (LIB1). */
  removed: boolean;
}

export interface OfficialStatus {
  /** The pack the server publishes; absent until one is published. */
  pack?: OfficialPack;
  /** The instance that follows it (or the "Projects" instance while none is published). */
  instanceId?: string;
  /**
   * There is none because the player deleted it (LIB1): nothing makes it again by itself; the
   * library and OYNA offer "Resmî paketi kur".
   */
  removed: boolean;
}

/** Where a projects:// link or a tray action sends the user. */
export type DeepLink =
  | { kind: "home" }
  | { kind: "play" }
  /** projects://play/<instance>: a desktop shortcut starts this instance. */
  | { kind: "playInstance"; id: string }
  | { kind: "news"; id: string }
  | { kind: "instance"; id: string }
  | { kind: "afk" }
  /** projects://friend/<code>: add a friend by code (the panel shows who it is first). */
  | { kind: "friend"; code: string }
  /** projects://crew/<link>: a crew's invite link (the crew page shows the crew first). */
  | { kind: "crew"; link: string };

export interface McVersion {
  id: string;
  kind: "release" | "snapshot" | "oldBeta" | "oldAlpha";
  releaseTime: string;
  /** The launcher's recommended version ("Önerilen"; preselected for new instances). */
  recommended: boolean;
}

export interface LoaderVersion {
  version: string;
  stable: boolean;
}

/** CUSTOM-VER: what another installer's version is, by its libraries. */
export type CustomKind = "optiFine" | "fabric" | "quilt" | "forge" | "neoForge" | "other";

/** A version another installer put in the data folder (OptiFine, Forge, a modpack's own). */
export interface CustomVersion {
  id: string;
  /** The Minecraft version it runs on. */
  minecraft: string;
  loader: LoaderKind;
  loaderVersion?: string;
  kind: CustomKind;
}

export interface CustomVersions {
  /** Newest first. */
  versions: CustomVersion[];
  /** The folder an installer is pointed at (the data folder). */
  folder: string;
}

export interface NewInstance {
  name: string;
  icon: InstanceIcon;
  mcVersion: string;
  loader: LoaderKind;
  loaderVersion?: string;
  /**
   * "Daha Fazla Seçenek" (INST-ADD): the maximum memory, `null` for "Otomatik". Left out, Settings →
   * Oyun's default for new instances applies.
   */
  maxMemoryMb?: number | null;
  /** "Daha Fazla Seçenek": the JVM arguments. Left out, Settings → Oyun's default applies. */
  jvmArgs?: string;
  /** "Özel" (CUSTOM-VER): the other installer's version; its game version and loader win. */
  customVersion?: string;
}

export interface ModEntry {
  fileName: string;
  name: string;
  version: string;
  authors: string[];
  description: string;
  enabled: boolean;
  iconUrl?: string;
  fromPack: boolean;
  /** Recommended mod of the official pack: toggling it changes the mod center selection. */
  itemId?: string;
  sizeBytes: number;
  /** Modrinth project, when the launcher knows where the file came from. */
  projectId?: string;
  /** The ready-made set that installed the file. */
  modSet?: SetBadge;
}

export interface WorldEntry {
  folder: string;
  name: string;
  gameMode: "survival" | "creative" | "adventure" | "spectator" | "hardcore";
  lastPlayedAt: string;
  sizeBytes: number;
  iconUrl?: string;
}

export interface PackEntry {
  fileName: string;
  name: string;
  description: string;
  enabled: boolean;
  iconUrl?: string;
  sizeBytes: number;
  /** Modrinth project, when the launcher knows where the file came from. */
  projectId?: string;
  /** The ready-made set that installed the pack. */
  modSet?: SetBadge;
}

export interface ScreenshotEntry {
  fileName: string;
  url: string;
  takenAt: string;
}

/** A server of the instance's in-game list (status comes from `api.library.pingServer`). */
export interface SavedServer {
  name: string;
  address: string;
  /** The icon the game saved for it. */
  iconUrl?: string;
}

export interface InstanceSettings {
  javaMode: "auto" | "custom";
  javaPath?: string;
  minMemoryMb: number;
  maxMemoryMb: number;
  /** "Otomatik": the memory follows the computer and the enabled mods. */
  memoryAuto: boolean;
  jvmArgs: string;
  width: number;
  height: number;
  fullscreen: boolean;
  preLaunch: string;
  postExit: string;
  wrapper: string;
  notes: string;
}

export interface InstanceDetail extends InstanceSummary {
  settings: InstanceSettings;
  mods: ModEntry[];
  resourcePacks: PackEntry[];
  shaderPacks: PackEntry[];
  worlds: WorldEntry[];
  screenshots: ScreenshotEntry[];
  servers: SavedServer[];
  systemMemoryMb: number;
  /** The maximum memory "Otomatik" gives this instance now. */
  autoMemoryMb: number;
}

/** Why a connect could not get the AFK client (`pl_afk::ClientProblem`). */
export type AfkClientProblem = "notPublished" | "offline" | "diskFull" | "blocked" | "broken";

export type AfkState =
  | { kind: "stopped" }
  | { kind: "queued"; inSecs: number }
  /**
   * The connect waits for the AFK client: looked up in the content, downloaded (`percent` once its
   * size is known) or unpacked.
   */
  | { kind: "preparing"; step: "checking" | "downloading" | "installing"; percent?: number }
  /** The last connect could not get the AFK client; the account is idle. */
  | { kind: "clientFailed"; problem: AfkClientProblem }
  | { kind: "starting" }
  | { kind: "connecting" }
  | { kind: "connected"; since: string }
  /**
   * `nextAttemptAt` is null until the backend knows when: the client is still closing, or the
   * attempt is starting.
   */
  | {
      kind: "reconnecting";
      attempt: number;
      nextAttemptAt: string | null;
      /** Why it dropped, when known. */
      reason?: string;
    }
  | { kind: "stopping" }
  /**
   * `standalone`: the reason says it all, without "Bağlantı kesildi" before it. `cause`: the server
   * turned the account away for good (a ban, a password it refused, ...).
   */
  | { kind: "error"; reason: string; standalone?: boolean; cause?: KickCause };

export interface AfkAccount {
  id: string;
  nickname: string;
  server: string;
  autoStart: boolean;
  /** The game version the client connects with ("auto" or a listed version). */
  mcVersion: string;
  /** `mcVersion` is the recommended version (the row shows no version chip then). */
  mcVersionRecommended: boolean;
  state: AfkState;
  health?: number;
  food?: number;
  players?: number;
  /** The running client has older settings than the saved ones (reconnect to apply). */
  settingsChanged?: boolean;
  /** Show the date next to the time in the console (chat log settings). */
  showDate?: boolean;
  /** The client runs, so the console can send commands and chat. */
  running?: boolean;
}

export interface AfkLogLine {
  id: number;
  time: string;
  text: string;
  kind: "chat" | "system" | "error" | "script" | "self";
  /** The player whose chat line it is (a client with the console kinds). */
  who?: string | null;
  /**
   * The line in the game's colours (console looks): its parts and events in 7/24 Bulut's form,
   * checked again by `@pl/ui/console`; `text` stays the line.
   */
  st?: unknown;
  ev?: unknown;
}

/** A server's dialog of a desktop account as its console card shows it (DIALOG-CARD). */
export interface AfkDialog {
  /** The client's revision of it: a press names it. */
  rev: number;
  /** Its JSON as pl-afk checked it (the card checks it again: `safeDialog`; empty while `wait`). */
  dialog: string;
  /** The game's "waiting for response" screen in a dialog's place (client 4.2.5). */
  wait?: boolean;
  /** When it opened (RFC 3339). */
  at: string;
}

/** The client's answer to a press of the card: done, or why not (`stale`: another dialog now). */
export interface AfkDialogOutcome {
  ok: boolean;
  why: string | null;
}

export interface AppInfo {
  version: string;
  os: string;
  arch: string;
  debug: boolean;
  /** Started at login: stays in the tray until opened. */
  startMinimized?: boolean;
  /** Installed RAM in MB (for memory sliders). */
  systemMemoryMb?: number;
}
