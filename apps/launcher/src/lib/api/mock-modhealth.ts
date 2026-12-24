// Mock `api.modHealth` for the browser preview. Preview-only switches:
// - `localStorage["pl.mock.mods"]`: "blocked" (problems that stop the game), "warnings" (only
//   warnings), "partial" (like "blocked", but one problem survives "Onar"); empty = healthy.
// - `localStorage["pl.mock.crash"]`: the next launch crashes: "mod", "memory", "reserve",
//   "graphics" or "java" (read by the mock launch in mock.ts); "rollback", "rollback-repeat" and
//   "rollback-none" for REPAIR-RB's "Önceki Sürüme Dön"; "repeat" (the same mod error a third time,
//   "Sorunlu Modu Bul" offered) and "transient" (a one-off native crash while loading) for CRASH-HEAL;
//   "ends-view", "ends-memory", "ends-files", "ends-driver", "ends-mods" and "ends-support" for
//   CRASH-ENDS's next steps when the same crash comes back; "cover-repair", "cover-splash" and
//   "cover-again" (the launcher answers it by itself: turn the switch off for the next start) and
//   "ends-sound" for CRASH-2220.
// - `localStorage["pl.mock.crashWith"]`: JSON laid over that crash (`{"reinstall":true}`): any
//   combination of answers in the dialog's footer.
// - `localStorage["pl.mock.search"]`: CRASH-HEAL's search as the dialog finds it: "running",
//   "found", "notInMods" or "unclear"; empty = none until "Başla".
// - `localStorage["pl.mock.keys"]`: "clash": the official instance's options.txt still has the
//   pack's clashing mod keys (KEYS2) and an unbound push to talk (KEYS3); the first launch of the
//   preview asks about them.
import type { CrashStep } from "@/bindings";
import { mockBringMod } from "./mock-content";
import type {
  CrashFileKind,
  CrashKind,
  CrashSearch,
  CrashSuspect,
  HealthIssue,
  KeyChange,
  MemoryAdvice,
  ModCheck,
  ModHealthApi,
  ReinstallPhase,
  RepairStep,
  RepairStepKind,
  RollbackNote,
  RollbackOffer,
  StepNote,
} from "./modhealth-types";

const delay = (ms: number) => new Promise((r) => setTimeout(r, ms));

function flag(key: string): string {
  try {
    return localStorage.getItem(key) ?? "";
  } catch {
    return "";
  }
}

export const mockModsScenario = () => flag("pl.mock.mods");
export const mockCrashScenario = () => flag("pl.mock.crash");

/** What "pl.mock.crashWith" lays over the scenario's crash. */
export function mockCrashWith(): Partial<ReturnType<typeof mockCrash>> {
  try {
    return JSON.parse(flag("pl.mock.crashWith") || "{}");
  } catch {
    return {};
  }
}

/** CRASH-HEAL's search in the preview: a start sets aside half of the suspects. */
const SEARCH_MODS = [
  "Better Clouds",
  "Falling Leaves",
  "Visuality",
  "Wakes",
  "Particle Rain",
  "Entity Model Features",
  "3D Skin Layers",
  "Continuity",
  "Effective",
  "Ambient Sounds",
  "Presence Footsteps",
  "Sound Physics Remastered",
];

let mockSearch: CrashSearch | null = null;

function presetSearch(): CrashSearch | null {
  const base: CrashSearch = {
    starts: 2,
    left: 2,
    total: SEARCH_MODS.length,
    suspects: 6,
    aside: SEARCH_MODS.slice(6, 10),
    asideCount: 6,
    last: "opened",
    outcome: null,
  };
  switch (flag("pl.mock.search")) {
    case "running":
      return base;
    case "found":
      return {
        ...base,
        starts: 5,
        left: 0,
        suspects: 1,
        aside: [],
        asideCount: 0,
        outcome: { kind: "found", name: "Visuality", needing: ["Visuality Addons"] },
      };
    case "notInMods":
      return {
        ...base,
        starts: 1,
        left: 0,
        aside: [],
        asideCount: 0,
        last: "crashed",
        outcome: { kind: "notInMods" },
      };
    case "unclear":
      return {
        ...base,
        starts: 6,
        left: 0,
        aside: [],
        asideCount: 0,
        outcome: { kind: "unclear" },
      };
    default:
      return null;
  }
}

/**
 * What the real table changes in a file from before it (crates/pl-mc/data/key-bindings.json):
 * the clashes, then push to talk, which gets its key along (KEYS3).
 */
const KEY_CHANGES: KeyChange[] = [
  {
    name: "key.wi_zoom.zoom",
    modName: "WI Zoom",
    action: "Zoom",
    partner: "key.voice_chat",
    key: "key.keyboard.v",
    to: "key.keyboard.c",
  },
  {
    name: "key.gammautils.gammaToggle",
    modName: "Gamma Utils",
    action: "Toggle gamma",
    partner: "key.quickActions",
    key: "key.keyboard.g",
    to: "key.keyboard.x",
  },
  {
    name: "key.hide_icons",
    modName: "Simple Voice Chat",
    action: "Hide icons",
    partner: "key.gammautils.nightVisionToggle",
    key: "key.keyboard.h",
  },
  {
    name: "iris.keybind.reload",
    modName: "Iris",
    action: "Reload shaders",
    partner: "gui.xaero_quick_eat",
    key: "key.keyboard.r",
  },
  {
    name: "key.push_to_talk",
    modName: "Simple Voice Chat",
    action: "Push to talk",
    key: "key.keyboard.unknown",
    to: "key.keyboard.caps.lock",
  },
];
const KEY_CLASHES = KEY_CHANGES.filter((k) => k.partner);

/** Official instances whose keys "Düzelt" fixed, and those asked about at a launch. */
const keysFixed = new Set<string>();
const keysAsked = new Set<string>();

function keyIssue(instanceId: string): HealthIssue | null {
  if (flag("pl.mock.keys") !== "clash" || instanceId !== "projects" || keysFixed.has(instanceId)) {
    return null;
  }
  return {
    key: `KeyClash|${KEY_CLASHES.map((k) => k.name).join(",")}|`,
    severity: "warning",
    kind: "keyClash",
    mods: [...new Set(KEY_CLASHES.map((k) => k.modName))],
    bundled: false,
    files: ["options.txt"],
    offer: { label: "fix", count: KEY_CLASHES.length },
    keys: KEY_CHANGES,
  };
}

/** The mock launch's key question: asked once per preview session, like the launcher does. */
export function mockAskKeys(check: ModCheck, ignoreModIssues: boolean): boolean {
  const clash = check.issues.some((i) => i.kind === "keyClash");
  if (!clash || keysAsked.has(check.instanceId)) return false;
  keysAsked.add(check.instanceId);
  return !ignoreModIssues;
}

interface MockIssue extends HealthIssue {
  /** Steps "Onar" runs for it. */
  fix: Array<{ kind: RepairStepKind; name: string; note?: StepNote; fails?: boolean }>;
}

function issues(scenario: string): MockIssue[] {
  const blocking: MockIssue[] = [
    {
      key: "missing-sodium",
      severity: "blocking",
      kind: "missingDependency",
      mods: ["Sodium Extra"],
      target: "Sodium",
      bundled: false,
      files: ["sodium-extra-0.6.0.jar"],
      offer: { label: "fix", count: 1 },
      fix: [{ kind: "fetch", name: "Sodium" }],
    },
    {
      key: "duplicate-lithium",
      severity: "blocking",
      kind: "duplicate",
      mods: ["Lithium"],
      bundled: false,
      files: ["lithium-0.12.1.jar", "lithium-0.14.3.jar"],
      offer: { label: "disableOld", count: 1 },
      fix: [{ kind: "disableOld", name: "Lithium" }],
    },
    {
      key: "minecraft-xaero",
      severity: "blocking",
      kind: "incompatibleMinecraft",
      mods: ["Xaero's Minimap"],
      bundled: false,
      files: ["xaeros-minimap-24.2.jar"],
      offer: { label: "fix", count: 1 },
      fix: [
        scenario === "partial"
          ? { kind: "update", name: "Xaero's Minimap", note: "noVersion", fails: true }
          : { kind: "update", name: "Xaero's Minimap" },
      ],
    },
    {
      key: "breaks-optifabric",
      severity: "blocking",
      kind: "breaks",
      mods: ["Iris"],
      target: "OptiFabric",
      bundled: false,
      files: ["iris-1.8.jar", "optifabric-1.14.jar"],
      offer: { label: "disableNamed", name: "OptiFabric", count: 1 },
      fix: [{ kind: "disable", name: "OptiFabric" }],
    },
  ];
  const warnings: MockIssue[] = [
    {
      key: "loader-create",
      severity: "warning",
      kind: "wrongLoader",
      mods: ["Create"],
      madeFor: "Forge",
      bundled: false,
      files: ["create-1.21.1-6.0.jar"],
      offer: { label: "fix", count: 1 },
      fix: [{ kind: "update", name: "Create", note: "disabledInstead" }],
    },
    {
      key: "conflicts-cit",
      severity: "warning",
      kind: "conflicts",
      mods: ["Continuity"],
      target: "CIT Resewn",
      bundled: false,
      files: ["continuity-3.0.jar", "citresewn-1.2.jar"],
      offer: { label: "disableNamed", name: "CIT Resewn", count: 1 },
      fix: [{ kind: "disable", name: "CIT Resewn" }],
    },
  ];
  switch (scenario) {
    case "blocked":
    case "partial":
      return [...blocking, ...warnings.slice(0, 1)];
    case "warnings":
      return warnings;
    default:
      return [];
  }
}

/** Issues fixed in this preview session, per instance, and issues "Onar" already tried. */
const fixed = new Map<string, Set<string>>();
const attempted = new Map<string, Set<string>>();
const cancelled = new Set<string>();

function open(instanceId: string): MockIssue[] {
  const done = fixed.get(instanceId) ?? new Set<string>();
  return issues(mockModsScenario()).filter((i) => !done.has(i.key));
}

function check(instanceId: string): ModCheck {
  const list = open(instanceId);
  const keys = keyIssue(instanceId);
  return {
    instanceId,
    minecraft: "1.21.1",
    loader: "fabric",
    issues: [...list.map(({ fix: _fix, ...issue }) => issue), ...(keys ? [keys] : [])],
    blocking: list.filter((i) => i.severity === "blocking").length,
    checkedFiles: 38,
    repairable: list.some((i) => !attempted.get(instanceId)?.has(i.key)),
    hasMods: true,
  };
}

function markFixed(instanceId: string, key: string) {
  const set = fixed.get(instanceId) ?? new Set<string>();
  set.add(key);
  fixed.set(instanceId, set);
}

export const mockModHealth: ModHealthApi = {
  async check(instanceId) {
    await delay(260);
    return check(instanceId);
  },
  async repair(instanceId, scope, jobId, onProgress) {
    const crash = scope.kind === "crash";
    const cover = scope.kind === "cover";
    const targets = cover
      ? []
      : scope.kind === "issue"
        ? open(instanceId).filter((i) => i.key === scope.key)
        : open(instanceId);
    const plan: Array<{ step: RepairStep; issue?: string; fails?: boolean }> = [];
    if (scope.kind !== "issue") {
      plan.push({ step: { key: "pack", kind: "verifyPack", name: "", status: "pending" } });
    }
    if (cover) {
      plan.push({
        step: { key: "fetch:cloth-config", kind: "fetch", name: "Cloth Config", status: "pending" },
      });
    }
    if (crash) {
      plan.push({
        step: {
          key: "disable:sodium-fabric-0.6.0.jar",
          kind: "disable",
          name: "Sodium",
          status: "pending",
        },
      });
      plan.push({
        step: { key: "fetch:indium", kind: "fetch", name: "Indium", status: "pending" },
      });
    }
    for (const issue of targets) {
      for (const s of issue.fix) {
        plan.push({
          step: { key: `${issue.key}:${s.kind}`, kind: s.kind, name: s.name, status: "pending" },
          issue: issue.key,
          fails: s.fails,
        });
      }
    }
    const tried = attempted.get(instanceId) ?? new Set<string>();
    for (const issue of targets) tried.add(issue.key);
    attempted.set(instanceId, tried);
    const notes = new Map<string, StepNote | undefined>();
    for (const issue of targets) {
      for (const s of issue.fix) notes.set(`${issue.key}:${s.kind}`, s.note);
    }
    const order: RepairStepKind[] = [
      "verifyPack",
      "redownloadPack",
      "revertPack",
      "redownload",
      "enable",
      "disable",
      "disableOld",
      "loader",
      "java",
      "update",
      "fetch",
    ];
    plan.sort((a, b) => order.indexOf(a.step.kind) - order.indexOf(b.step.kind));
    const steps = () => plan.map((p) => ({ ...p.step }));
    const emit = (percent?: number, checking = false) =>
      onProgress({ steps: steps(), percent, checking });
    emit();
    await delay(420);
    let checked = false;
    for (const entry of plan) {
      if (cancelled.has(jobId)) break;
      const network = entry.step.kind === "update" || entry.step.kind === "fetch";
      if (network && !checked) {
        checked = true;
        emit(undefined, true);
        await delay(650);
      }
      entry.step.status = "running";
      emit();
      if (network || entry.step.kind === "verifyPack") {
        for (let p = 8; p <= 100; p += 18) {
          if (cancelled.has(jobId)) break;
          await delay(160);
          emit(Math.min(p, 100));
        }
      } else {
        await delay(380);
      }
      if (cancelled.has(jobId)) break;
      entry.step.status = entry.fails ? "failed" : "done";
      entry.step.note = notes.get(entry.step.key);
      if (!entry.fails && entry.issue) markFixed(instanceId, entry.issue);
      emit();
      await delay(140);
    }
    const stopped = cancelled.delete(jobId);
    if (stopped) {
      for (const entry of plan) {
        if (entry.step.status === "pending" || entry.step.status === "running") {
          entry.step.status = "skipped";
          entry.step.note = "cancelled";
        }
      }
    }
    const added = cover && !stopped ? mockBringMod(instanceId, "cloth-config") : [];
    emit(undefined, true);
    await delay(420);
    return { steps: steps(), check: check(instanceId), cancelled: stopped, added };
  },
  async reinstallPreview() {
    await delay(320);
    return {
      minecraft: "1.21.1",
      resetsSettings: true,
      kept: ["Better Clouds", "Sodium Extra"],
      packMods: 24,
      modrinthMods: 6,
      needsNetwork: false,
    };
  },
  async reinstall(instanceId, jobId, onProgress) {
    const phases: ReinstallPhase[] = ["keepAside", "trash", "pack", "modrinth", "check"];
    for (const phase of phases) {
      const cancellable = phase === "keepAside";
      if (cancellable && cancelled.delete(jobId)) {
        return {
          kept: [],
          packSynced: false,
          reinstalled: 0,
          restored: [],
          settingsReset: false,
          check: check(instanceId),
          cancelled: true,
        };
      }
      onProgress({ phases, phase, cancellable });
      if (phase === "pack" || phase === "modrinth") {
        for (let p = 6; p <= 100; p += 9) {
          await delay(110);
          onProgress({ phases, phase, percent: Math.min(p, 100), cancellable: false });
        }
      } else {
        await delay(520);
      }
    }
    for (const issue of issues(mockModsScenario())) markFixed(instanceId, issue.key);
    return {
      kept: ["Better Clouds", "Sodium Extra"],
      keptFolder: ".projects/kept-mods/1.21.1",
      packSynced: true,
      reinstalled: 30,
      restored: mockModsScenario() === "partial" ? ["Xaero's Minimap"] : [],
      settingsReset: true,
      check: check(instanceId),
      cancelled: false,
    };
  },
  async setMaxMemory(_instanceId, maxMb) {
    await delay(120);
    return maxMb;
  },
  async setJvmArgs(_instanceId, _jvmArgs) {
    await delay(120);
    return "-XX:+UseFancyThing";
  },
  async crashOptionsFix(_instanceId, fix) {
    await delay(120);
    const count = { packs: 2, mipmaps: 4, viewDistance: 8, shader: 1, soundDevice: 1, splash: 1 }[
      fix
    ];
    return { fix, backup: fix === "shader" ? "" : "options-mock.txt", count };
  },
  async crashOptionsUndo() {
    await delay(120);
    return true;
  },
  async crashCheckFiles() {
    await delay(120);
  },
  async crashDriverVendor() {
    await delay(60);
    return "nvidia";
  },
  async cancel(jobId) {
    cancelled.add(jobId);
  },
  async fixKeys(instanceId) {
    await delay(180);
    if (!keyIssue(instanceId)) return { changes: [] };
    keysFixed.add(instanceId);
    return { backup: "options-20261019-201500.txt", changes: KEY_CHANGES };
  },
  async undoKeys(instanceId) {
    await delay(140);
    return keysFixed.delete(instanceId);
  },
  async undoDuplicates() {
    await delay(140);
    return true;
  },
  async rollback() {
    await delay(1400);
    return { name: "Euphoria Patches", version: "1.10.5-r5.9.3", modId: "euphoria_patcher" };
  },
  async undoRollback() {
    await delay(600);
  },
  async openCrashFile() {},
  async searchStart() {
    await delay(500);
    // A preset state shows what a later start looks like (screenshots).
    mockSearch = presetSearch() ?? {
      starts: 0,
      left: 5,
      total: SEARCH_MODS.length,
      suspects: SEARCH_MODS.length,
      aside: SEARCH_MODS.slice(0, 4),
      asideCount: SEARCH_MODS.length,
      last: null,
      outcome: null,
    };
    return mockSearch;
  },
  async searchState() {
    await delay(120);
    return mockSearch ?? presetSearch();
  },
  async searchEnd(_instanceId, keepOff) {
    await delay(300);
    const found = mockSearch ?? presetSearch();
    mockSearch = null;
    try {
      localStorage.removeItem("pl.mock.search");
    } catch {
      // The preview keeps going without storage.
    }
    return keepOff && found?.outcome?.kind === "found"
      ? [found.outcome.name, ...found.outcome.needing]
      : [];
  },
};

/** The crash a mock launch reports for `localStorage["pl.mock.crash"]`. */
export function mockCrash(instanceId: string, scenario: string) {
  const base = {
    instanceId,
    logFile: "C:\\Users\\Oyuncu\\AppData\\Roaming\\ProjectsLauncher\\logs\\game-projects.log",
    crashReport: null as string | null,
    actions: [] as string[],
    mods: [] as string[],
    suspects: [] as CrashSuspect[],
    repairable: false,
    turnOff: null as { file: string; name: string } | null,
    reinstall: false,
    memory: null as MemoryAdvice | null,
    rollback: null as RollbackOffer | null,
    rollbackNote: null as RollbackNote | null,
    openFile: "gameLog" as CrashFileKind | null,
    repeated: 1,
    transient: false,
    search: false,
  };
  const kinds: Record<string, CrashKind> = {
    mod: "modError",
    memory: "outOfMemory",
    reserve: "memoryReserve",
    graphics: "graphicsDriver",
    java: "javaTooOld",
    // TELEM-FIX: a frozen game Windows closed, an overlay program's hook, a mod failing in game.
    freeze: "notResponding",
    overlay: "otherProgram",
    modcrash: "modCrash",
    // REPAIR-RB: a mod the version switch updated crashed in game (the player's report), going
    // back again after the earlier version crashed too, and no earlier version for this game.
    rollback: "modCrash",
    "rollback-repeat": "modCrash",
    "rollback-none": "modCrash",
    // CRASH-HEAL: the same mod error a third time (the 2.2.13 "Rendering overlay" case), and a
    // one-off native crash while the game loaded.
    repeat: "modError",
    transient: "unknown",
    // CRASH-ENDS: a freeze again (a shorter view distance), the computer out of memory in game,
    // and an unexplained crash going down its ladder.
    "ends-view": "notResponding",
    "ends-memory": "memoryReserve",
    "ends-files": "unknown",
    "ends-driver": "unknown",
    "ends-mods": "unknown",
    "ends-support": "unknown",
    // CRASH-2220: the launcher answers a start by itself (a library mod installed, Forge's loading
    // screen off, only again), and a sound device that does not answer.
    "cover-repair": "missingDependency",
    "cover-splash": "unknown",
    "cover-again": "unknown",
    "ends-sound": "notResponding",
  };
  const kind = kinds[scenario] ?? "unknown";
  switch (scenario) {
    case "mod":
      return {
        ...base,
        kind,
        title: "Bir mod oyunun açılmasını engelledi",
        hint: "Şu mod oyunun açılmasını engelledi: Sodium.",
        mods: ["Sodium"],
        suspects: [
          { name: "Sodium", reason: "mixinFailed" as const, strong: true },
          {
            name: "Iris",
            reason: "declaresIncompatible" as const,
            related: "OptiFabric",
            strong: true,
          },
          { name: "Indium", reason: "inStackTrace" as const, strong: false },
        ],
        repairable: true,
        turnOff: { file: "sodium-fabric-0.6.0.jar", name: "Sodium" },
        reinstall: true,
      };
    case "memory":
      return {
        ...base,
        kind,
        title: "Oyunun belleği yetmedi",
        hint: "Oyun, ayrılan bellek dolduğu için kapandı.",
        memory: { currentMb: 4096, suggestedMb: 6144, increase: true },
      };
    case "reserve":
      return {
        ...base,
        kind,
        title: "Ayrılan bellek çok yüksek",
        hint: "Oyuna ayrılan en yüksek bellek, bilgisayarınızın şu an verebileceğinden fazla. Kurulum ayarlarından en yüksek belleği düşürüp tekrar deneyin.",
        memory: { currentMb: 12288, suggestedMb: 6144, increase: false },
      };
    case "graphics":
      return {
        ...base,
        kind,
        title: "Ekran kartı hazırlanamadı",
        hint: "Oyun ekran kartını hazırlayamadan kapandı. Bu çoğu zaman eski bir ekran kartı sürücüsünden olur: sürücünüzü güncelleyip tekrar deneyin. Sorun sürerse modsuz (vanilla) bir kurulumla deneyin.",
      };
    case "java":
      return {
        ...base,
        kind,
        title: "Java sürümü bu oyun için eski",
        hint: "Bu sürüm Java 21 veya daha yenisini gerektiriyor.",
        repairable: true,
      };
    case "modcrash":
      return {
        ...base,
        kind,
        title: "Bir mod oyunu çökertti",
        hint: "Oyun açıkken şu mod hata verdi: Xaero's Minimap.",
        mods: ["Xaero's Minimap"],
        suspects: [{ name: "Xaero's Minimap", reason: "inStackTrace" as const, strong: false }],
        reinstall: true,
      };
    case "rollback":
    case "rollback-repeat":
    case "rollback-none": {
      const name = "Euphoria Patches";
      const offer = scenario === "rollback";
      return {
        ...base,
        kind,
        title: "Bir mod oyunu çökertti",
        hint: `Oyun açıkken şu mod hata verdi: ${name}.`,
        mods: [name],
        suspects: [{ name, reason: "inStackTrace" as const, strong: false }],
        reinstall: true,
        crashReport: "C:\\Oyunlar\\Projects\\crash-reports\\crash-2026-11-24_21.14.02-client.txt",
        openFile: "crashReport" as CrashFileKind,
        turnOff: offer ? null : { file: "EuphoriaPatcher-1.10.5-r5.9.3-fabric.jar", name },
        rollback: offer ? { name, from: "1.11.2-r5.10", to: "1.10.5-r5.9.3", added: false } : null,
        rollbackNote: offer
          ? null
          : {
              kind: scenario === "rollback-repeat" ? ("repeated" as const) : ("noOlder" as const),
              name,
            },
      };
    }
    case "repeat":
      return {
        ...base,
        kind,
        title: "Bir mod oyunun açılmasını engelledi",
        hint: "",
        reinstall: true,
        crashReport: "C:\\Oyunlar\\Projects\\crash-reports\\crash-2026-11-30_15.44.02-client.txt",
        openFile: "crashReport" as CrashFileKind,
        repeated: 3,
        search: true,
      };
    case "transient":
      return {
        ...base,
        kind,
        title: "",
        hint: "",
        transient: true,
        openFile: "jvmLog" as CrashFileKind,
      };
    case "freeze":
    case "overlay":
      return { ...base, kind, title: "", hint: "" };
    case "cover-repair":
    case "cover-splash":
    case "cover-again": {
      const by = scenario.slice(6) as "repair" | "splash" | "again";
      return {
        ...base,
        kind,
        title: "",
        hint: "",
        suspects:
          by === "repair"
            ? [
                {
                  name: "Mod Menu",
                  reason: "requiresMissing" as const,
                  related: "Cloth Config",
                  strong: true,
                },
              ]
            : [],
        repairable: by === "repair",
        turnOff: by === "repair" ? { file: "modmenu-12.0.0.jar", name: "Mod Menu" } : null,
        advice: by === "repair" ? null : ("macWindow" as const),
        optionsFix: by === "splash" ? { fix: "splash" as const, count: 1 } : null,
        step: { kind: "cover" as const, by },
      };
    }
    case "ends-sound":
      return {
        ...base,
        kind,
        title: "",
        hint: "",
        advice: "soundDevice" as const,
        repeated: 2,
        step: { kind: "playAgain" as const, left: "sound" as const },
      };
    case "ends-view":
    case "ends-memory":
    case "ends-files":
    case "ends-driver":
    case "ends-mods":
    case "ends-support": {
      const steps: Record<string, CrashStep> = {
        "ends-view": { kind: "options", fix: "viewDistance", count: 8 },
        "ends-memory": { kind: "options", fix: "shader", count: 1 },
        "ends-files": { kind: "files" },
        "ends-driver": { kind: "playAgain", left: "driver" },
        "ends-mods": { kind: "playAgain", left: "ownMods" },
        "ends-support": { kind: "playAgain", left: "support" },
      };
      return {
        ...base,
        kind,
        title: "",
        hint: "",
        repeated: scenario === "ends-support" ? 4 : 2,
        step: steps[scenario],
      };
    }
    default:
      return { ...base, kind, title: "Oyun beklenmedik şekilde kapandı", hint: "" };
  }
}
