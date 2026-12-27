// The settings of an account of this computer as questions (AFK-PAGE), the ones a 7/24 Bulut account
// and afk.projects.gg ask: which stored field sits under which, what each holds now in one line, and
// where a problem shows. The client keeps its login commands in one list with one switch and one
// wait; a line sits under "Nasıl giriş yapsın?" when it holds a password, else under "Girince ne
// yapsın?", and the order of the whole list is the order they are typed in.
import type { TFunction } from "i18next";
import type { AfkSettingsView, SettingsPage } from "@/lib/api";
import { joinAddress } from "../address";
import { secretPreview } from "../cloud/sensitive";
import { rulesAnswer } from "../cloud/setup/answers";
import { limitWords } from "../spans";
import { showNumber } from "./controls";
import {
  comparable,
  type Draft,
  type Issue,
  isSecretLine,
  type LoginRow,
  type RuleRow,
  type TaskRow,
} from "./model";

export const QUESTIONS = ["server", "login", "join", "replies", "more"] as const;
export type Question = (typeof QUESTIONS)[number];

/** Which of the two questions a login command sits under. */
export type LoginPlace = "login" | "join";
export type PlaceOf = (row: LoginRow) => LoginPlace;

/**
 * Every stored setting's question ("commands": the two about the login commands). A setting the
 * client gains does not build until it has one.
 */
export const QUESTION_OF: Record<keyof SettingsPage, Question | "commands"> = {
  serverHost: "server",
  serverPort: "server",
  minecraftVersion: "server",
  loginCommands: "commands",
  autoRespond: "replies",
  autoStart: "more",
  allowResourcePacks: "more",
  autoRelog: "more",
  antiAfk: "more",
  autoEat: "more",
  scheduler: "more",
  alerts: "more",
  chatLog: "more",
};

/**
 * A line's question: where it was added in this visit, else as it was saved, else as it stands. So a
 * line keeps its place until it is saved: one that turns secret while it is typed does not jump to
 * the other question under the player's hands.
 */
export function loginPlace(
  row: LoginRow,
  saved: ReadonlyMap<string, LoginRow>,
  added: ReadonlyMap<string, LoginPlace>,
  sensitive: AfkSettingsView["sensitiveCommands"],
): LoginPlace {
  const own = added.get(row.key);
  if (own) return own;
  if (row.kind !== "text") return "login";
  const before = saved.get(row.key);
  const text = before?.kind === "text" ? before.text : row.text;
  return isSecretLine(text, sensitive) ? "login" : "join";
}

/** A new line in the whole list: a login after the last login (else first), any other at the end. */
export function withLoginRow(
  rows: LoginRow[],
  row: LoginRow,
  place: LoginPlace,
  placeOf: PlaceOf,
): LoginRow[] {
  if (place === "join") return [...rows, row];
  const at = rows.findLastIndex((one) => placeOf(one) === "login") + 1;
  return [...rows.slice(0, at), row, ...rows.slice(at)];
}

/** Up (-1) or down (+1) past the next line of the same question, in the whole list. */
export function moveLoginRow(
  rows: LoginRow[],
  key: string,
  by: -1 | 1,
  placeOf: PlaceOf,
): LoginRow[] {
  const row = rows.find((one) => one.key === key);
  if (!row) return rows;
  const mine = rows.filter((one) => placeOf(one) === placeOf(row));
  const other = mine[mine.indexOf(row) + by];
  if (!other) return rows;
  const to = rows.indexOf(other);
  const rest = rows.filter((one) => one !== row);
  return [...rest.slice(0, to), row, ...rest.slice(to)];
}

const has = (draft: Draft, place: LoginPlace, placeOf: PlaceOf) =>
  draft.login.some((row) => placeOf(row) === place);

/** The question a problem shows under. */
export function questionOf(issue: Issue, draft: Draft, placeOf: PlaceOf): Question {
  switch (issue.section) {
    case "server":
      return "server";
    case "respond":
      return "replies";
    case "login": {
      const row = draft.login.find((one) => issue.field === `login.${one.key}`);
      if (row) return placeOf(row);
      return !has(draft, "login", placeOf) && has(draft, "join", placeOf) ? "join" : "login";
    }
    default:
      return "more";
  }
}

/** The questions holding edits that saving would change. */
export function unsavedQuestions(draft: Draft, baseline: Draft, placeOf: PlaceOf): Set<Question> {
  const now = comparable(draft);
  const saved = comparable(baseline);
  const differs = (a: unknown, b: unknown) => JSON.stringify(a) !== JSON.stringify(b);
  const out = new Set<Question>();
  for (const field of Object.keys(QUESTION_OF) as Array<keyof SettingsPage>) {
    const question = QUESTION_OF[field];
    if (question !== "commands" && differs(now[field], saved[field])) out.add(question);
  }
  const lines = (of: Draft, place: LoginPlace) =>
    comparable({ ...of, login: of.login.filter((row) => placeOf(row) === place) }).loginCommands
      .commands;
  for (const place of ["login", "join"] as const) {
    if (differs(lines(draft, place), lines(baseline, place))) out.add(place);
  }
  // The list's own switch and wait: every question whose lines they rule.
  const rules = ({ page: { loginCommands: own } }: Draft) => [
    own.enabled,
    own.onlyFirstLogin,
    own.delaySeconds,
  ];
  if (differs(now.loginCommands, saved.loginCommands) && differs(rules(draft), rules(baseline))) {
    if (has(draft, "join", placeOf)) out.add("join");
    if (has(draft, "login", placeOf) || !has(draft, "join", placeOf)) out.add("login");
  }
  return out;
}

/** A line's words for an answer: a password as its command alone ("/login ******"), never its text. */
export function lineWords(row: LoginRow, sensitive: AfkSettingsView["sensitiveCommands"]): string {
  if (row.kind !== "text") return `${row.command} ******`;
  return plainWords(row.text, sensitive);
}

/** What is typed, a password in it hidden. */
export function plainWords(text: string, sensitive: AfkSettingsView["sensitiveCommands"]): string {
  return isSecretLine(text, sensitive) ? secretPreview(text) : text.trim();
}

/** The first of a rule's replies that says something. */
export function ruleReply(rule: RuleRow): string {
  return [rule.reply, rule.privateReply, rule.otherReply].find((text) => text.trim()) ?? "";
}

const capital = (text: string, lang: string) =>
  text.charAt(0).toLocaleUpperCase(lang.startsWith("en") ? "en-GB" : "tr-TR") + text.slice(1);

/** When a scheduled command runs: "Her girişte, 5 dakika ile 10 dakika arayla". */
export function taskTimes(task: TaskRow, t: TFunction, lang: string): string {
  const parts: string[] = [];
  if (task.onLogin) parts.push(t("afkPage.task.everyJoin"));
  else if (task.onFirstLogin) parts.push(t("afkPage.task.firstJoin"));
  if (
    task.intervalEnabled &&
    Number.isFinite(task.minSeconds) &&
    Number.isFinite(task.maxSeconds)
  ) {
    const min = limitWords(task.minSeconds, t);
    const max = limitWords(task.maxSeconds, t);
    parts.push(
      min === max ? t("afkPage.task.same", { time: min }) : t("afkPage.task.between", { min, max }),
    );
  }
  return parts.length ? capital(parts.join(", "), lang) : t("afkPage.task.never");
}

/** One line per question, from the draft as it stands. */
export function hereAnswers(
  draft: Draft,
  view: AfkSettingsView,
  placeOf: PlaceOf,
  t: TFunction,
): Record<Question, string> {
  const { page } = draft;
  const a = (key: string, values?: Record<string, unknown>) =>
    t(`setup.account.answers.${key}`, values);
  const off = t("afkPage.answers.off");
  const sensitive = view.sensitiveCommands;
  const version = view.versions.find((v) => v.value === page.minecraftVersion);

  const rows = draft.login.filter((row) => row.kind !== "text" || row.text.trim());
  const logins = rows.filter((row) => placeOf(row) === "login");
  const joins = rows.filter((row) => placeOf(row) === "join");
  const [login] = logins;
  const [join] = joins;
  const silent = !page.loginCommands.enabled;
  const delay = showNumber(page.loginCommands.delaySeconds) || "0";

  const rules = draft.rules.filter((rule) => rule.pattern.trim());
  const on = [
    page.autoStart && t("afkPage.answers.autoStart"),
    page.autoRelog.enabled && t("afkPage.answers.relog"),
    page.antiAfk.enabled && t("afkPage.answers.antiAfk"),
    page.autoEat.enabled && t("afkPage.answers.eat"),
    page.scheduler.enabled &&
      draft.tasks.length > 0 &&
      t("afkPage.answers.tasks", { count: draft.tasks.length }),
    page.alerts.enabled && page.alerts.triggerByWords && t("afkPage.answers.alerts"),
    page.chatLog.enabled && t("afkPage.answers.chatLog"),
  ].filter((one): one is string => Boolean(one));

  return {
    server: a("server", {
      host: joinAddress(page.serverHost.trim() || "play.projects.gg", page.serverPort),
      version: version?.auto ? a("versionAuto") : (version?.label ?? page.minecraftVersion),
    }),
    login: !login
      ? a("noLogin")
      : silent
        ? off
        : logins.length === 1
          ? a("login", { text: lineWords(login, sensitive) })
          : a("loginMany", { n: logins.length }),
    join: !join
      ? a("noJoin")
      : silent
        ? off
        : joins.length === 1
          ? a("join", { delay, text: lineWords(join, sensitive) })
          : a("joinMany", { n: joins.length, text: lineWords(join, sensitive) }),
    replies: !rules.length
      ? a("noReplies")
      : !page.autoRespond.enabled
        ? off
        : rulesAnswer(
            rules.map(({ pattern, isRegex }) => ({ pattern, plain: !isRegex })),
            t,
          ),
    more: on.length
      ? t("afkPage.answers.on", { list: on.join(", ") })
      : t("afkPage.answers.allOff"),
  };
}
