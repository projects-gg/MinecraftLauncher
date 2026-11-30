// Settings → Veri: the data folder, its caches and logs, support bundles and moving the folder.
// UI-facing shapes; the Tauri adapter (data-tauri.ts) maps the generated bindings onto them.

export interface DataOverview {
  /** The data folder. */
  root: string;
  cacheBytes: number;
  logsBytes: number;
  /** Free space on the data folder's disk; unknown when missing. */
  freeBytes?: number;
  /** False when the launch environment pins the folder (then "Taşı" is off). */
  movable: boolean;
  /** A moved folder that was missing at start (unplugged disk); the default one is in use. */
  unreachable?: string;
}

export type BundleFolder = "downloads" | "desktop" | "home";

export interface SupportBundle {
  /** Full path of the zip (for "Klasörde göster"). */
  path: string;
  fileName: string;
  folder: BundleFolder;
}

export interface MovePlan {
  from: string;
  /** The folder the data goes into: a `ProjectsLauncher` folder inside the picked one. */
  target: string;
  totalBytes: number;
  fileCount: number;
  freeBytes?: number;
  enoughSpace: boolean;
}

export type MoveStage = "scanning" | "copying" | "verifying";

/**
 * What the toast of a disk too full for the game offers (DISK-ROOM): the cleanup ("Yer Aç"),
 * moving the data folder to another disk of this computer with room (`target` on `drive`), or how
 * much has to be freed (unknown after a disk filled up part-way), with the cleanup when it still
 * frees a fair part, else Windows' storage settings.
 */
export type RoomAdvice =
  | { kind: "cleanup" }
  | { kind: "move"; target: string; drive: string; freeBytes: number }
  | { kind: "freeUp"; shortBytes?: number; cleanup: boolean; storageSettings: boolean };

export interface MoveProgress {
  stage: MoveStage;
  doneBytes: number;
  totalBytes: number;
  doneFiles: number;
  totalFiles: number;
}

/** `api.data`: everything the Data section asks of the backend. */
export interface DataApi {
  overview(): Promise<DataOverview>;
  openFolder(): Promise<void>;
  /** A masked zip of logs, crash reports and system facts in Downloads (else Desktop). */
  createSupportBundle(): Promise<SupportBundle>;
  /** Shows a file selected in the system file manager. */
  revealFile(path: string): Promise<void>;
  /** Native folder picker; `null` when the player closes it. */
  pickFolder(): Promise<string | null>;
  /** Checks the picked folder and estimates the move. Nothing is written yet. */
  planMove(picked: string): Promise<MovePlan>;
  /**
   * Where "Veri Klasörünü Taşı" offers to move a data folder Java cannot read on this computer
   * (YOL-HARF); `null` when the folder has no such letters or cannot move from here.
   */
  moveSuggestion(): Promise<string | null>;
  /**
   * What helps a disk too full for a launch or an install (DISK-ROOM). `details` are the error's;
   * `olderThanDays` the cleanup's threshold for old version sets (the player's setting).
   */
  roomAdvice(details: string, olderThanDays: number): Promise<RoomAdvice>;
  /** Windows' storage settings ("Depolama Ayarları"). */
  openStorageSettings(): Promise<void>;
  /** Copies, verifies and switches; the launcher restarts shortly after this resolves. */
  move(picked: string, onProgress: (progress: MoveProgress) => void): Promise<void>;
  cancelMove(): Promise<void>;
  /**
   * "Launcher'ı sıfırla": refused while a game, AFK accounts or a data job runs; otherwise the
   * launcher restarts shortly after this resolves and the start removes accounts and settings.
   */
  reset(): Promise<void>;
}
