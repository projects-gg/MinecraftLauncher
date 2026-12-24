// Mod health: the pre-launch mod check, repairs ("Onar") and set reinstalls ("Yeniden
// yükle"). UI-facing shapes; the Tauri adapter (modhealth-tauri.ts) maps the bindings onto them.
import type { LoaderKind } from "./types";

export type HealthSeverity = "blocking" | "warning" | "info";

export type HealthIssueKind =
  | "corrupt"
  | "unreadable"
  | "providedByLoader"
  | "duplicate"
  | "missingDependency"
  | "dependencyVersion"
  | "incompatibleMinecraft"
  | "incompatibleLoader"
  | "javaVersion"
  | "wrongLoader"
  | "breaks"
  | "conflicts"
  | "brokenMetadata"
  | "noMetadata"
  /** The official pack's mod keys still clash in an older `options.txt` (KEYS2). */
  | "keyClash";

/**
 * A binding the key fix changes: one clash of the official pack's mods, or (no `partner`) an
 * unbound push to talk it gives its key along with them (KEYS3).
 */
export interface KeyChange {
  /** The key mapping (`key.wi_zoom.zoom`); the UI names its action. */
  name: string;
  /** The mod it belongs to ("WI Zoom"). */
  modName: string;
  /** What it does, in English (for a mapping the UI has no words for). */
  action: string;
  /** The mapping it shares the key with; none for a binding that only gets a key. */
  partner?: string;
  /** The key it has (`key.keyboard.v`); `key.keyboard.unknown` for one that only gets a key. */
  key: string;
  /** The key it gets (`key.keyboard.c`); none leaves it without one. */
  to?: string;
}

/** What "Düzelt" did to the key clash. */
export interface KeyFix {
  /** "Geri al" puts the keys back from this backup; none when nothing clashed any more. */
  backup?: string;
  changes: KeyChange[];
}

/** What an issue's button says: "Düzelt", "Bu modu kapat", "<ad> modunu kapat", … */
export type FixLabel = "fix" | "disable" | "disableNamed" | "disableOld" | "enable";

export interface FixOffer {
  label: FixLabel;
  /** The mod the button acts on (`disableNamed`). */
  name?: string;
  /** Files it changes (older copies of a duplicate can be several). */
  count: number;
}

/** One problem of the mod check. Visible text is built from `kind` and the names. */
export interface HealthIssue {
  key: string;
  severity: HealthSeverity;
  kind: HealthIssueKind;
  /** Display names of the mods it is about. */
  mods: string[];
  /** The other side: the dependency, the incompatible mod, the mod that bundles a copy. */
  target?: string;
  /** A mod made for another loader: that loader. */
  madeFor?: string;
  /** A mod that needs a newer Java: the version. */
  java?: number;
  /** A copy is bundled inside another mod. */
  bundled: boolean;
  /** Files involved ("copy details" only). */
  files: string[];
  offer?: FixOffer;
  /** A key clash: the bindings "Düzelt" changes (the clashes, then an unbound push to talk). */
  keys?: KeyChange[];
}

export interface ModCheck {
  instanceId: string;
  minecraft: string;
  loader: LoaderKind;
  /** Blocking issues and warnings, worst first. */
  issues: HealthIssue[];
  blocking: number;
  checkedFiles: number;
  /** "Onar" has something to do. */
  repairable: boolean;
  /** The set has mods ("Yeniden yükle" makes sense). */
  hasMods: boolean;
}

export type RepairStepKind =
  | "verifyPack"
  | "redownloadPack"
  | "revertPack"
  | "redownload"
  | "enable"
  | "disable"
  | "disableOld"
  | "loader"
  | "java"
  | "update"
  | "fetch";

export type StepStatus = "pending" | "running" | "done" | "failed" | "skipped";

/** Why a step ended as it did. */
export type StepNote =
  | "disabledInstead"
  | "noVersion"
  | "notFound"
  | "fromPack"
  | "notNeeded"
  | "offline"
  | "busy"
  | "packDecides"
  | "notPossible"
  | "keptByPack"
  | "cancelled";

export interface RepairStep {
  /** Stable while the repair runs (list key). */
  key: string;
  kind: RepairStepKind;
  /** The mod, the loader or "Java 21"; empty for the pack check. */
  name: string;
  status: StepStatus;
  note?: StepNote;
}

export interface RepairProgress {
  steps: RepairStep[];
  /** Download progress of the running step, 0–100. */
  percent?: number;
  /** The mods are being checked between phases. */
  checking: boolean;
}

export interface RepairResult {
  steps: RepairStep[];
  /** The check after the repair. */
  check: ModCheck;
  cancelled: boolean;
  /** The new mod files it brought, by name. */
  added: string[];
}

export type RepairScope =
  | { kind: "all" }
  | { kind: "crash" }
  /** The crash's repair, unasked: only what brings back a missing or damaged file. */
  | { kind: "cover" }
  | { kind: "issue"; key: string };

export type ReinstallPhase = "keepAside" | "trash" | "pack" | "modrinth" | "check";

export interface ReinstallPreview {
  minecraft: string;
  /** Mod settings go back to their defaults. */
  resetsSettings: boolean;
  /** Names of jars of unknown origin, kept aside. */
  kept: string[];
  packMods: number;
  modrinthMods: number;
  /** The official pack is needed but cannot be loaded now. */
  needsNetwork: boolean;
}

export interface ReinstallProgress {
  phases: ReinstallPhase[];
  phase: ReinstallPhase;
  percent?: number;
  /** It can still be stopped (nothing has moved yet). */
  cancellable: boolean;
}

export interface ReinstallResult {
  kept: string[];
  /** Folder of the kept jars, relative to the game folder ("Klasörü aç"). */
  keptFolder?: string;
  packSynced: boolean;
  reinstalled: number;
  /** Mods without a version for this game version: their old files came back. */
  restored: string[];
  settingsReset: boolean;
  check: ModCheck;
  cancelled: boolean;
}

/** `api.modHealth`. */
export interface ModHealthApi {
  check(instanceId: string): Promise<ModCheck>;
  repair(
    instanceId: string,
    scope: RepairScope,
    jobId: string,
    onProgress: (progress: RepairProgress) => void,
  ): Promise<RepairResult>;
  reinstallPreview(instanceId: string): Promise<ReinstallPreview>;
  reinstall(
    instanceId: string,
    jobId: string,
    onProgress: (progress: ReinstallProgress) => void,
  ): Promise<ReinstallResult>;
  /** Returns the maximum that was saved (kept within what the computer allows). */
  setMaxMemory(instanceId: string, maxMb: number): Promise<number>;
  /** Sets the instance's own JVM arguments ("" resets them); returns the ones it replaced. */
  setJvmArgs(instanceId: string, jvmArgs: string): Promise<string>;
  /**
   * CRASH-JAVA, CRASH-ENDS: the change to the game's options the crash dialog offered (resource
   * packs off, mipmaps down, the shader off, a shorter view distance), with a copy kept for "Geri
   * Alın"; `null` when nothing was left to change.
   */
  crashOptionsFix(instanceId: string, fix: OptionsFix): Promise<OptionsFixDone | null>;
  /** "Geri Alın" after `crashOptionsFix`; false when there is nothing to undo. */
  crashOptionsUndo(instanceId: string, fix: OptionsFix, backup: string): Promise<boolean>;
  /**
   * CRASH-ENDS: "Dosyaları Onarın": the instance's next start checks every game and Java file and
   * fetches again what is damaged; the crash's streak remembers it was asked.
   */
  crashCheckFiles(instanceId: string): Promise<void>;
  /** CRASH-2220: whose graphics driver to update; `null` when the computer does not say. */
  crashDriverVendor(instanceId: string): Promise<GraphicsVendor | null>;
  cancel(jobId: string): Promise<void>;
  /** "Düzelt" for the key clash: backs up `options.txt`, moves only the clashing bindings. */
  fixKeys(instanceId: string): Promise<KeyFix>;
  /** "Geri al" after `fixKeys`; false when the backup is gone (nothing changed). */
  undoKeys(instanceId: string, backup: string): Promise<boolean>;
  /**
   * "Geri Al" after the launcher turned off extra copies of a mod installed twice (PACK-EDIT):
   * this session's launches ask instead. `true`: back on now; `false`: at the next launch (the
   * game was starting or running).
   */
  undoDuplicates(instanceId: string, files: string[]): Promise<boolean>;
  /** "Önceki Sürüme Dön": puts back the version the crash dialog offered (REPAIR-RB). */
  rollback(instanceId: string, jobId: string): Promise<RollbackDone>;
  /** "Geri Al" after `rollback`: the version that crashed comes back. */
  undoRollback(instanceId: string, modId: string, jobId: string): Promise<void>;
  /** Opens what explains the instance's last crash: its report, the JVM's log or the game's log. */
  openCrashFile(instanceId: string): Promise<void>;
  /**
   * "Sorunlu Modu Bul" (CRASH-HEAL): starts the search for the instance's last crash (its plan
   * only: each start plays in a folder of its own, a launch with `crashSearch`).
   */
  searchStart(instanceId: string): Promise<CrashSearch>;
  /** The instance's search, if one goes on or ended waiting for the player's answer. */
  searchState(instanceId: string): Promise<CrashSearch | null>;
  /**
   * Ends the search. `keepOff`: the mod it found goes off with the mods that need it; returns
   * their names.
   */
  searchEnd(instanceId: string, keepOff: boolean): Promise<string[]>;
}

/** "Sorunlu Modu Bul" as the dialog shows it (CRASH-HEAL). */
export interface CrashSearch {
  /** Starts whose result counted. */
  starts: number;
  /** Starts still to come, about. */
  left: number;
  /** The player's own mods it looks through. */
  total: number;
  /** Mods that may still be the one. */
  suspects: number;
  /** A few of the mods the next start goes without, and how many there are. */
  aside: string[];
  asideCount: number;
  /**
   * What the last start said: it crashed the same way, it opened, it closed before it got far
   * enough (the same start again), it crashed another way (the same start again); `null` before
   * the first.
   */
  last: "crashed" | "opened" | "early" | "other" | null;
  /** How it ended; `null` while it goes on. */
  outcome: CrashSearchOutcome | null;
}

export type CrashSearchOutcome =
  /** `needing`: the player's mods that need it (they go off with it). */
  { kind: "found"; name: string; needing: string[] } | { kind: "notInMods" } | { kind: "unclear" };

// --- crashes -----------------------------------------------------------------------------------

/** CRASH-JAVA, CRASH-ENDS: a change to the game's options that answers a crash. */
export type OptionsFix =
  | "packs"
  | "mipmaps"
  | "viewDistance"
  | "shader"
  /** The sound device picked in the game's options back to the default one. */
  | "soundDevice"
  /** Forge's own loading screen off (`config/splash.properties`). */
  | "splash";

/** Whose graphics driver the crash dialog says to update. */
export type GraphicsVendor = "nvidia" | "amd" | "intel";

export interface OptionsFixOffer {
  fix: OptionsFix;
  /** The player's packs that go off, the mipmap levels there are, the view distance it sets (1
   * for the shader). */
  count: number;
}

export interface OptionsFixDone {
  fix: OptionsFix;
  /** The copy of `options.txt` from before, for `crashOptionsUndo` (empty for the shader). */
  backup: string;
  count: number;
}

export type CrashKind =
  | "memoryReserve"
  | "outOfMemory"
  | "invalidJvmArgument"
  | "javaTooOld"
  | "javaTooNew"
  | "graphicsDriver"
  | "incompatibleMods"
  | "missingDependency"
  | "duplicateMods"
  | "modError"
  | "corruptedFiles"
  | "accessDenied"
  | "noOutput"
  | "notResponding"
  | "otherProgram"
  | "modCrash"
  | "unknown"
  | "texturesTooLarge";

export type SuspectReason =
  | "requiresMissing"
  | "missing"
  | "requiresOtherVersion"
  | "wrongVersion"
  | "incompatibleMinecraft"
  | "needsNewerLoader"
  | "needsNewerJava"
  | "declaresIncompatible"
  | "incompatible"
  | "duplicate"
  | "mixinFailed"
  | "loadingFailed"
  | "namedInReport"
  | "inStackTrace"
  | "corruptFile"
  | "skipsLoading";

export interface CrashSuspect {
  name: string;
  reason: SuspectReason;
  related?: string;
  /** Strong evidence (weak: only seen in the stack trace). */
  strong: boolean;
}

export interface MemoryAdvice {
  currentMb: number;
  suggestedMb: number;
  increase: boolean;
}

/** "Önceki Sürüme Dön" (REPAIR-RB): a mod changed since the last game that worked. */
export interface RollbackOffer {
  /** The mod's name. */
  name: string;
  /** The version that crashed and the one it goes back to. */
  from: string;
  to: string;
  /** The mod came after the last game that worked (else it was updated since). */
  added: boolean;
}

/**
 * Why a mod that changed since the last game that worked cannot go back: `repeated` (it went back
 * and the game crashed with it again), `noOlder` (no older version runs on this Minecraft version).
 */
export interface RollbackNote {
  kind: "repeated" | "noOlder";
  name: string;
}

/** A mod went back (`api.modHealth.rollback`). */
export interface RollbackDone {
  name: string;
  /** The version in place now. */
  version: string;
  /** What "Geri Al" names. */
  modId: string;
}

/** What the crash dialog's file button opens. */
export type CrashFileKind = "crashReport" | "jvmLog" | "gameLog";
