// AFK-PAGE: the desktop account's settings as questions: no setting without one, a login command's
// place, what each question says now, and never a password in it.
import { describe, expect, it } from "vitest";
import type { AfkSettingsView, SettingsPage } from "@/lib/api";
import i18n from "@/lib/i18n";
import {
  type Draft,
  fromServerIssues,
  type LoginRow,
  newLoginRow,
  newRule,
  newTask,
  toDraft,
} from "./model";
import {
  hereAnswers,
  type LoginPlace,
  loginPlace,
  moveLoginRow,
  plainWords,
  QUESTION_OF,
  QUESTIONS,
  questionOf,
  ruleReply,
  taskTimes,
  unsavedQuestions,
  withLoginRow,
} from "./questions";
import { ruleExample } from "./rule-example";

const t = i18n.getFixedT("tr");
const SENSITIVE = ["/login", "/register", "/l"];

const page = (): SettingsPage => ({
  serverHost: "",
  serverPort: 0,
  minecraftVersion: "26.3",
  autoStart: false,
  allowResourcePacks: false,
  loginCommands: {
    enabled: true,
    onlyFirstLogin: false,
    delaySeconds: 2,
    commands: [
      { kind: "stored", index: 0, command: "/login" },
      { kind: "text", text: "/warp afk" },
      { kind: "text", text: "/login ikinci1" },
      { kind: "text", text: "selam" },
    ],
  },
  scheduler: { enabled: false, tasks: [] },
  antiAfk: {
    enabled: true,
    delayMin: 60,
    delayMax: 90,
    command: "",
    useSneak: true,
    useTerrainHandling: false,
    walkRange: 5,
    walkRetries: 20,
  },
  autoRelog: {
    enabled: true,
    delayMin: 5,
    delayMax: 10,
    retries: -1,
    ignoreKickMessage: true,
    kickMessages: [],
  },
  autoEat: { enabled: false, threshold: 6 },
  autoRespond: { enabled: false, soundEnabled: false, matchColors: false, rules: [] },
  chatLog: { enabled: false, addDateTime: true, showDate: false, filter: "messages" },
  alerts: {
    enabled: false,
    beepEnabled: false,
    triggerByWords: true,
    logToFile: true,
    matches: [],
    excludes: [],
  },
});

const view = {
  sensitiveCommands: SENSITIVE,
  versions: [
    { value: "auto", label: "auto", auto: true, recommended: false },
    { value: "26.3", label: "26.3", auto: false, recommended: true },
  ],
} as unknown as AfkSettingsView;

const placeIn =
  (baseline: Draft, added: ReadonlyMap<string, LoginPlace> = new Map()) =>
  (row: LoginRow) =>
    loginPlace(row, new Map(baseline.login.map((one) => [one.key, one])), added, SENSITIVE);

const answersOf = (draft: Draft) => hereAnswers(draft, view, placeIn(draft), t);
const words = (rows: LoginRow[]) =>
  rows.map((row) => (row.kind === "text" ? row.text : row.command));

describe("the questions", () => {
  it("give every stored setting a place", () => {
    expect(Object.keys(QUESTION_OF).sort()).toEqual(Object.keys(page()).sort());
    const used = new Set<string>(Object.values(QUESTION_OF));
    for (const question of ["server", "replies", "more", "commands"])
      expect(used).toContain(question);
  });

  it("mark only what saving would change", () => {
    const base = toDraft(page());
    const placeOf = placeIn(base);
    const unsaved = (patch: Partial<SettingsPage>, login = base.login) => [
      ...unsavedQuestions({ ...base, login, page: { ...base.page, ...patch } }, base, placeOf),
    ];
    expect(unsaved({})).toEqual([]);
    expect(unsaved({ serverHost: "  " })).toEqual([]);
    expect(unsaved({ serverHost: "mc.madenciler.net", serverPort: 25570 })).toEqual(["server"]);
    expect(unsaved({ autoEat: { enabled: true, threshold: 6 } })).toEqual(["more"]);
    const edited = base.login.map((row) =>
      row.kind === "text" && row.text === "/warp afk" ? { ...row, text: "/spawn" } : row,
    );
    expect(unsaved({}, edited)).toEqual(["join"]);
    expect(
      unsaved({ loginCommands: { ...base.page.loginCommands, delaySeconds: 5 } }).sort(),
    ).toEqual(["join", "login"]);
  });

  it("send a problem to the question that holds its field", () => {
    const draft = toDraft(page());
    const placeOf = placeIn(draft);
    const at = (section: Parameters<typeof questionOf>[0]["section"], field: string) =>
      questionOf({ section, field, code: "range" }, draft, placeOf);
    expect(at("server", "serverPort")).toBe("server");
    expect(at("login", `login.${draft.login[0]?.key}`)).toBe("login");
    expect(at("login", `login.${draft.login[1]?.key}`)).toBe("join");
    expect(at("relog", "relog.min")).toBe("more");
    expect(at("respond", "respond.list")).toBe("replies");
    for (const issue of fromServerIssues(["invalidServerHost", "schedulerNoTasks"], draft))
      expect(QUESTIONS).toContain(questionOf(issue, draft, placeOf));
  });
});

describe("the login commands in two questions", () => {
  it("keep a line where it was while it is typed", () => {
    const base = toDraft(page());
    const warp = base.login[1];
    if (warp?.kind !== "text") throw new Error("a plain line");
    const typed: LoginRow = { ...warp, text: "/login yeni1" };
    expect(placeIn(base)(warp)).toBe("join");
    expect(placeIn(base)(typed)).toBe("join");
    // Saved, it moves to where it belongs.
    expect(placeIn({ ...base, login: [typed] })(typed)).toBe("login");
    const fresh = newLoginRow();
    expect(placeIn(base, new Map([[fresh.key, "login"]]))(fresh)).toBe("login");
  });

  it("add and move within a question, the rest of the order untouched", () => {
    const base = toDraft(page());
    const fresh = { ...newLoginRow(), text: "/login yeni1" };
    const added = new Map<string, LoginPlace>([[fresh.key, "login"]]);
    const placeOf = placeIn(base, added);
    const rows = withLoginRow(base.login, fresh, "login", placeOf);
    expect(words(rows)).toEqual(["/login", "/warp afk", "/login ikinci1", "/login yeni1", "selam"]);
    expect(words(withLoginRow(base.login, fresh, "join", placeOf)).at(-1)).toBe("/login yeni1");
    const second = base.login[3];
    if (!second) throw new Error("four lines");
    const up = moveLoginRow(base.login, second.key, -1, placeOf);
    expect(words(up)).toEqual(["/login", "selam", "/warp afk", "/login ikinci1"]);
    expect(moveLoginRow(up, second.key, -1, placeOf)).toBe(up);
    expect(words(moveLoginRow(up, second.key, 1, placeOf))).toEqual([
      "/login",
      "/warp afk",
      "selam",
      "/login ikinci1",
    ]);
  });
});

describe("what a question holds, in one line", () => {
  it("never says a password", () => {
    const draft = toDraft(page());
    draft.login = [
      { key: "a", kind: "replace", index: 0, command: "/login", args: "kasif1" },
      { key: "b", kind: "text", text: "/register kasif2 kasif2" },
    ];
    draft.rules = [{ ...newRule(), pattern: "giriş yap", reply: "/login kasif3" }];
    draft.page.autoRespond.enabled = true;
    for (const login of [draft.login, draft.login.slice(0, 1), draft.login.slice(1)]) {
      const said = Object.values(answersOf({ ...draft, login })).join(" ");
      expect(said).not.toMatch(/kasif/);
    }
    expect(plainWords("/login kasif3", SENSITIVE)).not.toMatch(/kasif/);
    expect(plainWords(" selam ", SENSITIVE)).toBe("selam");
  });

  it("says a list that is off, and what of the rest is on", () => {
    const draft = toDraft(page());
    expect(answersOf(draft).server).toContain("play.projects.gg");
    expect(answersOf(draft).more).toBe("Açık: yeniden bağlanma, AFK engelleme");
    draft.page.loginCommands.enabled = false;
    draft.page.antiAfk.enabled = false;
    draft.page.autoRelog.enabled = false;
    expect(answersOf(draft)).toMatchObject({
      login: "Kapalı",
      join: "Kapalı",
      more: "Hepsi kapalı",
    });
  });

  it("says when a repeated command runs", () => {
    const task = { ...newTask(), onLogin: false, onFirstLogin: false, intervalEnabled: false };
    expect(taskTimes(task, t, "tr")).toBe("Hiç çalışmaz");
    expect(taskTimes({ ...task, onLogin: true }, t, "tr")).toBe("Her girişte");
    expect(taskTimes({ ...task, onFirstLogin: true }, t, "tr")).toBe("İlk girişte");
    const every = { ...task, intervalEnabled: true, minSeconds: 300, maxSeconds: 300 };
    expect(taskTimes(every, t, "tr")).toMatch(/arayla$/);
    expect(taskTimes({ ...every, maxSeconds: 600 }, t, "tr")).toMatch(/ ile .* arayla$/);
  });
});

describe("a rule's example", () => {
  const who = { me: "KasaBekcisi", other: "Kuzgun_21", server: "Sunucu" };
  it("shows the line it hears and the first reply that says something", () => {
    const rule = { ...newRule(), pattern: "selam", reply: "", privateReply: "Merhaba $u" };
    expect(ruleReply(rule)).toBe("Merhaba $u");
    expect(ruleExample(rule, who).map(({ who, text, kind }) => [who, text, kind])).toEqual([
      ["Kuzgun_21", "selam", "private"],
      ["KasaBekcisi", "Merhaba Kuzgun_21", "private"],
    ]);
  });

  it("stays away for a pattern, a command and an unfinished rule", () => {
    const rule = { ...newRule(), pattern: "selam", reply: "/login kasif1" };
    expect(ruleExample(rule, who)).toEqual([]);
    expect(ruleExample({ ...rule, reply: "Merhaba", isRegex: true }, who)).toEqual([]);
    expect(ruleExample({ ...rule, reply: "Merhaba", pattern: " " }, who)).toEqual([]);
    expect(ruleExample({ ...rule, reply: "" }, who)).toEqual([]);
  });
});
