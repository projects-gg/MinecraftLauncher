import type { TFunction } from "i18next";
import { describe, expect, it } from "vitest";
import { type SectionId, sectionTitle } from "@/features/settings/sections";
import { SETTING_ROWS } from "@/features/settings/setting-rows";
import type { AfkAccount, AfkState } from "@/lib/api";
import { en } from "@/locales/en";
import { tr } from "@/locales/tr";
import { trHelp } from "@/locales/tr-help";
import {
  afkPaletteActions,
  BY_PLACE,
  bestMatches,
  PALETTE_WORDS,
  type PaletteWords,
  paletteFilter,
  paletteKeywords,
  rankGroups,
  searchPlaces,
  updateReport,
} from "./palette-actions";

interface Candidate {
  value: string;
  keywords: string[];
  places?: string[];
}

const item = (value: string, label: string, words?: PaletteWords, extra?: string[]): Candidate => ({
  value,
  keywords: paletteKeywords(label, words, extra),
});

// The palette's groups while searching, in their order (a Microsoft account is active).
const palette: { id: string; entries: Candidate[] }[] = [
  {
    id: "play",
    entries: [
      item("play:projects", "Projects ile oyna", undefined, ["1.21.4", "Fabric"]),
      item("play:survival", "Survival ile oyna", undefined, ["1.20.1", "Vanilla"]),
    ],
  },
  {
    id: "go",
    entries: [
      item("go:/", tr.nav.home, PALETTE_WORDS.home),
      item("go:/library", tr.nav.library, PALETTE_WORDS.library),
      item("go:/news", tr.nav.news, PALETTE_WORDS.news),
      item("go:/afk", tr.nav.afk, PALETTE_WORDS.afk),
      item("go:/settings", tr.nav.settings, PALETTE_WORDS.settings),
      item("open:projects", "Projects", undefined, [tr.palette.instances]),
      item("open:survival", "Survival", undefined, [tr.palette.instances]),
    ],
  },
  {
    id: "instance",
    entries: [
      item("instance:memory", tr.tuning.palette.memory, PALETTE_WORDS.memory),
      item("instance:mods", tr.instance.tabs.mods, PALETTE_WORDS.mods),
      item("instance:resource-packs", tr.instance.tabs.resourcePacks, PALETTE_WORDS.resourcePacks),
      item("instance:shaders", tr.instance.tabs.shaders, PALETTE_WORDS.shaders),
      item("instance:worlds", tr.instance.tabs.worlds, PALETTE_WORDS.worlds),
      item("instance:screenshots", tr.instance.tabs.screenshots, PALETTE_WORDS.screenshots),
      item("instance:logs", tr.instance.tabs.logs, PALETTE_WORDS.logs),
      item("instance:folder", tr.tuning.palette.openFolder, PALETTE_WORDS.folder),
    ],
  },
  {
    id: "accounts",
    entries: [
      item("account:steve", "Hesap değiştir: Steve", undefined, []),
      item("action:appearance", tr.tuning.palette.appearance, PALETTE_WORDS.appearance),
      item("action:add-account", tr.palette.addAccount, PALETTE_WORDS.addAccount, ["Microsoft"]),
      item("action:account-center", tr.palette.openAccountCenter, PALETTE_WORDS.accountCenter, [
        tr.nav.accounts,
      ]),
    ],
  },
  {
    id: "settings",
    entries: [
      item("setting:graphics", tr.fps.title, PALETTE_WORDS.graphics),
      item("setting:help", trHelp.title, PALETTE_WORDS.help),
      item("setting:performance", tr.settings.appearance.performance, PALETTE_WORDS.performance),
      item("setting:reduce-motion", tr.motion.title, PALETTE_WORDS.reduceMotion),
      item("setting:java", tr.tuning.palette.java, PALETTE_WORDS.java),
      item("setting:cleanup", tr.tuning.palette.cleanup, PALETTE_WORDS.cleanup),
      item("setting:support", tr.tuning.palette.support, PALETTE_WORDS.support),
      ...SETTING_ROWS.map((row) => ({
        ...item(`setting:${row.id}`, words(row.title), { keywords: row.words }),
        places: [...(row.group ? [words(row.group)] : []), pageName(row.section)],
      })),
    ],
  },
  {
    id: "actions",
    entries: [
      item("action:new-instance", tr.palette.newInstance, PALETTE_WORDS.newInstance),
      item("action:copy-address", tr.tuning.palette.copyAddress, PALETTE_WORDS.copyAddress),
      item("action:performance", tr.palette.performanceOn, undefined, [
        tr.palette.performanceOn,
        tr.palette.performanceOff,
      ]),
      item("action:host-world", tr.small9.palette.openWorld, PALETTE_WORDS.hostWorld),
      item("action:afk-all", tr.palette.afkConnectAll, PALETTE_WORDS.afkConnectAll),
      item("action:updates", tr.palette.checkUpdates, PALETTE_WORDS.updates),
      item("action:shortcuts", tr.shortcuts.title, PALETTE_WORDS.shortcuts),
    ],
  },
  {
    id: "news",
    entries: [
      item("news:fps", "Yeni sezonda daha fazla FPS", {
        keywords: ["Duyuru"],
        related: ["Sunucu tarafında iyileştirmeler yaptık, kasma ve FPS düşüşü azaldı."],
      }),
      item("news:ramazan", "Ramazan etkinliği başladı", {
        keywords: ["Etkinlik"],
        related: ["Bayram boyunca çifte XP ve yeni özellikler."],
      }),
    ],
  },
];

/**
 * What the palette shows for `query`, top to bottom: the groups in `rankGroups` order, each
 * group's items by score as cmdk sorts them (ties keep their order), unmatched items hidden.
 */
function rank(query: string): string[] {
  return rankGroups(searchPlaces(palette, query), query).flatMap((group) =>
    group.entries
      .map((entry, index) => ({
        entry,
        index,
        score: paletteFilter(entry.value, query, entry.keywords),
      }))
      .filter((row) => row.score > 0)
      .sort((a, b) => b.score - a.score || a.index - b.index)
      .map((row) => row.entry.value),
  );
}

describe("palette search", () => {
  it.each([
    // In-game lag: the graphics preset is the fix (Settings → Grafik ve FPS); the launcher's
    // Performance mode follows.
    ["kasiyor", "setting:graphics"],
    ["kasıyor", "setting:graphics"],
    ["KASIYOR", "setting:graphics"],
    ["fps", "setting:graphics"],
    ["FPS", "setting:graphics"],
    ["fps düşük", "setting:graphics"],
    ["fps arttırma", "setting:graphics"],
    ["fps boost", "setting:graphics"],
    ["lag", "setting:graphics"],
    ["grafik", "setting:graphics"],
    ["görüş mesafesi", "setting:graphics"],
    ["render", "setting:graphics"],
    ["akıcı", "setting:graphics"],
    ["launcher kasıyor", "setting:performance"],
    ["performans modu", "setting:performance"],
    // A setting's name finds its row, which goes to it (BETA-FB); the switch is its own action.
    ["performans", "setting:performance"],
    ["performans modunu aç", "action:performance"],
    ["performans modunu kapat", "action:performance"],
    ["animasyon", "setting:reduce-motion"],
    ["animasyonları azalt", "setting:reduce-motion"],
    ["hareketi azalt", "setting:reduce-motion"],
    ["reduce motion", "setting:reduce-motion"],
    ["ip", "action:copy-address"],
    ["İP", "action:copy-address"],
    ["sunucu ip", "action:copy-address"],
    ["ram", "instance:memory"],
    ["RAM arttırma", "instance:memory"],
    ["bellek", "instance:memory"],
    ["java", "setting:java"],
    ["jdk", "setting:java"],
    ["çöp", "setting:cleanup"],
    ["disk dolu", "setting:cleanup"],
    ["skin", "action:appearance"],
    ["pelerin", "action:appearance"],
    ["ss", "instance:screenshots"],
    ["ekran görüntüsü", "instance:screenshots"],
    ["dünya yedeği", "instance:worlds"],
    // A world played with friends (HOST1), the game's "LAN'a aç" too.
    ["arkadaşlarla oyna", "action:host-world"],
    ["dünyamı aç", "action:host-world"],
    ["dünyanı arkadaşlarına aç", "action:host-world"],
    ["lan", "action:host-world"],
    ["lana aç", "action:host-world"],
    ["crash", "instance:logs"],
    ["log", "instance:logs"],
    ["destek", "setting:support"],
    // The game that won't start or connect: the troubleshooter (HELP1).
    ["açılmıyor", "setting:help"],
    ["oyun açılmıyor", "setting:help"],
    ["bağlanamıyorum", "setting:help"],
    ["sunucuya bağlanamıyorum", "setting:help"],
    ["hata", "setting:help"],
    ["çöküyor", "setting:help"],
    ["oyun çöktü", "setting:help"],
    ["sorun", "setting:help"],
    ["yardım", "setting:help"],
    ["sorun yardımcısı", "setting:help"],
    ["troubleshoot", "setting:help"],
    ["klasör", "instance:folder"],
    ["shader", "instance:shaders"],
    ["optifine", "instance:mods"],
    ["hesap ekle", "action:add-account"],
    ["güncelle", "action:updates"],
    ["kısayol", "action:shortcuts"],
    ["kisayollar", "action:shortcuts"],
    ["klavye kısayolları", "action:shortcuts"],
    ["tuşlar", "action:shortcuts"],
    ["ctrl", "action:shortcuts"],
    ["shortcuts", "action:shortcuts"],
  ])("%s finds %s first", (query, expected) => {
    expect(rank(query)[0]).toBe(expected);
  });

  it("keeps the other fixes for a problem below the main one", () => {
    const results = rank("kasıyor");
    expect(results.indexOf("instance:memory")).toBeGreaterThan(0);
    expect(results.indexOf("setting:performance")).toBeGreaterThan(0);
    // The switch of Performance mode is not a fix for lag; "performans" shows it under its row.
    expect(results).not.toContain("action:performance");
    expect(rank("performans").indexOf("action:performance")).toBeGreaterThan(0);
    // A crash: the troubleshooter first, then the memory and the logs.
    const crash = rank("çöküyor");
    expect(crash[0]).toBe("setting:help");
    expect(crash).toContain("instance:memory");
    expect(crash).toContain("instance:logs");
    // An error: the troubleshooter, then the logs and the support bundle.
    expect(rank("hata")).toEqual(
      expect.arrayContaining(["setting:help", "instance:logs", "setting:support"]),
    );
    // Screenshots stay screenshots, though the graphics item knows "görüntü".
    expect(rank("ekran görüntüleri")[0]).toBe("instance:screenshots");
  });

  it("reads past the filler and the Turkish endings players type", () => {
    expect(rank("oyun neden kasıyor")[0]).toBe("setting:graphics");
    expect(rank("ram nasıl arttırılır")[0]).toBe("instance:memory");
    expect(rank("skinimi değiştir")[0]).toBe("action:appearance");
    expect(rank("loglar")[0]).toBe("instance:logs");
    expect(rank("shader yükle")[0]).toBe("instance:shaders");
    expect(rank("bilgisayar donuyor")[0]).toBe("setting:graphics");
    expect(rank("grafik ayarları")[0]).toBe("setting:graphics");
  });

  it("folds Turkish letters both ways", () => {
    expect(rank("ışık")[0]).toBe("instance:shaders");
    expect(rank("isik")[0]).toBe("instance:shaders");
    expect(rank("DÜNYA")[0]).toBe("instance:worlds");
    expect(rank("gorunumu degistir")[0]).toBe("action:appearance");
  });

  it("puts settings above a news story that names the same thing", () => {
    expect(rank("fps").indexOf("news:fps")).toBeGreaterThan(0);
    expect(rank("ram").indexOf("news:ramazan")).toBeGreaterThan(0);
  });

  it("never matches internal ids or nonsense", () => {
    expect(rank("action")).toEqual([]);
    expect(rank("open")).toEqual([]);
    expect(rank("zzqx")).toEqual([]);
  });

  it("shows everything for an empty search", () => {
    expect(paletteFilter("x", "  ", ["Ana Sayfa"])).toBe(1);
  });

  it("finds a stop word typed alone", () => {
    expect(rank("oyun")[0]).toBe("instance:folder");
  });
});

describe("settings rows", () => {
  it.each(SETTING_ROWS)("$id is found first by its own name", (row) => {
    const found = rank(words(row.title));
    // "Kalite" is the game's graphics first; the share's own, with its heading beside it, follows.
    if (row.id === "share-quality") expect(found).toContain("setting:share-quality");
    else expect(found[0]).toBe(`setting:${row.id}`);
  });

  it.each(SETTING_ROWS)("$id is found by each of its words", (row) => {
    for (const word of row.words) expect(rank(word), word).toContain(`setting:${row.id}`);
  });

  it("has a name in English too", () => {
    for (const row of SETTING_ROWS) {
      expect(lookup(row.title, en), row.title).toBeTypeOf("string");
      if (row.group) expect(lookup(row.group, en), row.group).toBeTypeOf("string");
    }
  });

  it.each([
    // The names the rows had before their headings (SET-GROUPS).
    ["Oyun Açılınca Launcher", "setting:game-start"],
    ["Pencereyi Kapatınca Launcher", "setting:close-window"],
    ["Sunucu Pencerelerinde İlk Yazı Kutusu Seçilsin", "setting:dialog-focus"],
    ["Sunucu Pencerelerinde Şifreler Gizlensin", "setting:password-eye"],
    ["Sunucu Pencerelerinde Fare Tekerleği Çalışsın", "setting:dialog-wheel"],
    // What players type.
    ["emoji", "setting:emoji"],
    ["katman", "setting:overlay"],
    ["overlay", "setting:overlay"],
    ["f7", "setting:overlay"],
    ["bildirimleri kapat", "setting:notifications"],
    ["tepsi", "setting:close-window"],
    ["windows açılınca", "setting:start-on-boot"],
    ["şifre gizle", "setting:password-eye"],
    ["hızlı kaynak paketi", "setting:fast-packs"],
    ["ses seviyesi", "setting:volume"],
    ["bas konuş", "setting:voice-mode"],
    ["mikrofon", "setting:voice-mic"],
    ["snapshot", "setting:snapshots"],
    ["tlauncher", "setting:import-launcher"],
    ["launcher'ı sıfırla", "setting:launcher-reset"],
    ["telemetri", "setting:usage-data"],
    ["son görülme", "setting:share-last-seen"],
    ["yayıncı modu", "setting:streamer"],
    ["birlikte oynanan süre", "setting:together-time"],
    ["ekran paylaşımı", "setting:share-quality"],
    ["ekip bildirimleri", "setting:crew-alerts"],
    ["sound", "setting:sounds"],
    ["engellenenler", "setting:blocked"],
    // Words with a home of their own keep it.
    ["kaynak paketi", "instance:resource-packs"],
    ["discord", "setting:discord"],
  ])("%s finds %s first", (query, expected) => {
    expect(rank(query)[0]).toBe(expected);
  });

  it("does not list a page's other rows for a word of its name", () => {
    expect(rank("ses")).toContain("setting:volume");
    for (const query of ["ses", "sound"]) {
      expect(rank(query)).not.toContain("setting:particles");
      expect(rank(query)).not.toContain("setting:friends-button");
    }
    expect(rank("sesli sohbet")).not.toContain("setting:watch-duck");
  });

  it("finds a page's rows by its heading when nothing goes by the word", () => {
    // Under a new value: cmdk keeps the words an item came with. An article's text is no name.
    expect(rank("özellikler")).toEqual([
      ...["overlay", "emoji", "crew-capes", "tooltip-fit", "screenshot-copy", "ias-sync"].map(
        (id) => `setting:${id}${BY_PLACE}`,
      ),
      "news:ramazan",
    ]);
  });
});

describe("rankGroups", () => {
  it("leads with the group holding the best match, not the first one that matches", () => {
    // The instance group matches too (memory knows "kasıyor") and comes first in the list.
    const order = rankGroups(palette, "launcher kasıyor").map((group) => group.id);
    expect(order[0]).toBe("settings");
    expect(order).toContain("instance");
    expect(rankGroups(palette, "ip")[0]?.id).toBe("actions");
  });

  it("keeps the order while nothing is typed", () => {
    expect(rankGroups(palette, " ").map((group) => group.id)).toEqual(
      palette.map((group) => group.id),
    );
  });
});

const afkAccount = (id: string, state: AfkState): AfkAccount => ({
  id,
  nickname: id,
  server: "play.projects.gg",
  autoStart: false,
  mcVersion: "auto",
  mcVersionRecommended: true,
  state,
});

describe("bestMatches", () => {
  const friends = [1, 2, 3, 4, 5, 6, 7]
    .map((n) => item(`friend:${n}`, `Elmas${n}`))
    .concat(item("friend:8", "Elmas"), item("friend:9", "KorAtesi"));

  it("ranks before it cuts: the friend named just so comes first, however far down", () => {
    expect(bestMatches(friends, "elmas", 5).map((row) => row.value)).toEqual([
      "friend:8",
      "friend:1",
      "friend:2",
      "friend:3",
      "friend:4",
    ]);
    expect(bestMatches(friends, "kor", 5).map((row) => row.value)).toEqual(["friend:9"]);
  });
});

describe("afkPaletteActions", () => {
  it("offers nothing without AFK accounts", () => {
    expect(afkPaletteActions([])).toEqual({ connectAll: false, stopAll: false });
  });

  it("offers connecting while one is idle and stopping while one runs", () => {
    expect(afkPaletteActions([afkAccount("a", { kind: "stopped" })])).toEqual({
      connectAll: true,
      stopAll: false,
    });
    expect(
      afkPaletteActions([
        afkAccount("a", { kind: "connected", since: "2026-10-17T10:00:00Z" }),
        afkAccount("b", { kind: "error", reason: "banned" }),
      ]),
    ).toEqual({ connectAll: true, stopAll: true });
    expect(
      afkPaletteActions([
        afkAccount("a", { kind: "queued", inSecs: 5 }),
        afkAccount("b", {
          kind: "reconnecting",
          attempt: 2,
          nextAttemptAt: "2026-10-17T10:00:10Z",
        }),
      ]),
    ).toEqual({ connectAll: false, stopAll: true });
  });

  it("connects what the page's 'Buradakileri bağla' would: no twin, none the server turned away", () => {
    // A stopped account that is a 7/24 Bulut card on the page (its twin) is not this list's.
    expect(afkPaletteActions([afkAccount("a", { kind: "stopped" })], new Set(["a"]))).toEqual({
      connectAll: false,
      stopAll: false,
    });
    // A refused password waits for a fix; trying it again can lock the account on the server.
    expect(
      afkPaletteActions([
        afkAccount("a", { kind: "error", reason: "Yanlış şifre", cause: "wrongPassword" }),
      ]),
    ).toEqual({ connectAll: false, stopAll: false });
  });

  it("waits while the last one is stopping", () => {
    expect(afkPaletteActions([afkAccount("a", { kind: "stopping" })])).toEqual({
      connectAll: false,
      stopAll: false,
    });
  });
});

/** A row's Turkish words, by their key. */
function words(key: string): string {
  return String(lookup(key));
}

/** A settings page's name, as the palette shows it. */
function pageName(id: SectionId): string {
  return sectionTitle(((key: string) => words(key)) as unknown as TFunction, id);
}

/** Reads a dotted key from the Turkish strings (or `strings`). */
function lookup(key: string, strings: unknown = tr): unknown {
  return key
    .split(".")
    .reduce<unknown>(
      (node, part) =>
        node && typeof node === "object" ? (node as Record<string, unknown>)[part] : undefined,
      strings,
    );
}

describe("updateReport", () => {
  it("answers like Settings does", () => {
    expect(updateReport("upToDate")).toEqual({ tone: "success", key: "settings.updates.upToDate" });
    expect(updateReport("ready")).toEqual({ tone: "success", key: "settings.updates.ready" });
    expect(updateReport("unavailable")).toEqual({
      tone: "error",
      key: "settings.updates.unavailable",
    });
    expect(updateReport("downloading")?.tone).toBe("info");
  });

  it("stays quiet while a check already runs", () => {
    expect(updateReport("busy")).toBeNull();
    expect(updateReport("available")).toBeNull();
  });

  it("names strings that exist", () => {
    for (const result of ["upToDate", "ready", "unavailable", "downloading"] as const) {
      const report = updateReport(result);
      expect(typeof lookup(report?.key ?? "")).toBe("string");
    }
  });
});
