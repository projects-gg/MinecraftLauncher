// A cloud account in words: its state line (the hold wins over the live state, as the contract
// says), what to do about a stop, and its paid time. Pure, so the card, the console and the tests
// read the same thing.
import type { SignalState } from "@pl/ui";
import type { TFunction } from "i18next";
import { formatDuration, uiLocale } from "@/lib/format";
import { waitWords, waitWordsChangeIn } from "../spans";
import type { CloudAccount, CloudOverview } from "./api";
import { categoryText, stopHint } from "./moderation";
import { type AccountReach, LIVE_REACH, lastKnownText } from "./reach";

/** `stale`: what was known last while the machine cannot be reached (dim, never ticking). */
export type CloudTone = "ok" | "muted" | "warn" | "error" | "stale";

export interface CloudStatus {
  signal: SignalState;
  text: string;
  tone: CloudTone;
  /** What to do about it (a stop cause, a blocked server, waiting for a slot). */
  hint: string | null;
  /** Milliseconds until the words change by themselves; null when they do not. */
  nextChangeMs: number | null;
}

const CAUSES = [
  "banned",
  "notWhitelisted",
  "wrongPassword",
  "premiumOnly",
  "loggedInElsewhere",
  "alreadyConnected",
  "loginTimeout",
  "unsupportedVersion",
  "secretUnreadable",
  "invalidCommand",
  "crashLoop",
  "forbiddenTarget",
];

const HINTS = [...CAUSES.filter((c) => c !== "banned"), "serverBlocked", "noHost"];

/** Text of a stop cause; an unknown cause reads like a plain disconnect. */
export function causeText(cause: string, t: TFunction): string {
  return t(`cloudAfk.cause.${CAUSES.includes(cause) ? cause : "other"}`);
}

function hintText(key: string, t: TFunction): string | null {
  return HINTS.includes(key) ? t(`cloudAfk.hint.${key}`) : null;
}

/**
 * The hint of a stop that names its row (`invalidCommand`, `secretUnreadable`; older machines name
 * none): which command or auto-reply to fix, counted as the settings list them.
 */
function rowHint(
  account: CloudAccount,
  cause: "invalidCommand" | "secretUnreadable",
  row: string | null,
  t: TFunction,
): string {
  const kind = cause === "invalidCommand" ? "invalid" : "unreadable";
  const command = row === null ? -1 : account.config.commands.findIndex((c) => c.id === row);
  if (command >= 0) return t(`cloudAfk.hint.${kind}CommandRow`, { n: command + 1 });
  const rule = row === null ? -1 : account.config.rules.findIndex((r) => r.id === row);
  if (rule >= 0) return t(`cloudAfk.hint.${kind}ReplyRow`, { n: rule + 1 });
  return t(`cloudAfk.hint.${cause}`);
}

/** Studio's Turkish or English words, the other language when one is empty. */
export function localized(
  value: { tr: string; en: string } | null | undefined,
  lang: "tr" | "en",
): string | null {
  const text = value?.[lang]?.trim() || value?.tr?.trim() || value?.en?.trim();
  return text || null;
}

/**
 * The account's state at `nowMs` (the service's clock: the UI's own plus the overview's skew).
 * `lang` picks Studio's words of a blocked server. `reach`: while its machine cannot be reached,
 * the live part is the last state known, with its time and no counter (CLOUD-STALE).
 */
export function cloudStatus(
  account: CloudAccount,
  nowMs: number,
  t: TFunction,
  lang: "tr" | "en" = "tr",
  reach: AccountReach = LIVE_REACH,
): CloudStatus {
  const still = (
    signal: SignalState,
    text: string,
    tone: CloudTone,
    hint: string | null = null,
  ) => ({
    signal,
    text,
    tone,
    hint,
    nextChangeMs: null,
  });
  const hold = account.hold;
  if (hold) {
    switch (hold.kind) {
      case "suspended":
        // A moderation stop says its category (README "Moderation player API"), never who; its
        // hint says when it opens and where the appeal stands (the card's button offers it).
        if (hold.case) {
          return still(
            "idle",
            t("afkMod.stateLine", { kind: categoryText(hold.category, t) }),
            "error",
            stopHint(account, t, lang),
          );
        }
        return still("idle", t("cloudAfk.state.suspended"), "error");
      case "restricted":
        return still("idle", t("cloudAfk.state.restricted"), "error");
      case "expired":
        return still("idle", t("cloudAfk.state.expired"), "warn");
      case "paused":
        return still(
          "idle",
          hold.mode === "off" ? t("cloudAfk.state.off") : t("cloudAfk.state.paused"),
          "muted",
        );
      case "no_host":
        return still("idle", t("cloudAfk.state.noHost"), "muted", hintText("noHost", t));
      case "server_blocked": {
        const reason = localized(hold.reason, lang);
        return still(
          "offline",
          reason
            ? t("cloudAfk.state.serverBlockedBecause", { reason })
            : t("cloudAfk.state.serverBlocked"),
          "error",
          hintText("serverBlocked", t),
        );
      }
      case "cause":
        if (hold.cause === "invalidCommand") {
          return still(
            "offline",
            t("cloudAfk.state.invalidCommand"),
            "error",
            rowHint(account, hold.cause, hold.row ?? null, t),
          );
        }
        return still(
          "offline",
          t("cloudAfk.state.stoppedBecause", { reason: causeText(hold.cause, t) }),
          "error",
          hold.cause === "secretUnreadable"
            ? rowHint(account, hold.cause, hold.row ?? null, t)
            : hintText(hold.cause, t),
        );
      default:
        // A hold this launcher does not know yet: the most generic words of its kind.
        return still("idle", t("cloudAfk.state.stopped"), "muted");
    }
  }
  if (account.expired) return still("idle", t("cloudAfk.state.expired"), "warn");
  if (reach.stale) return still("idle", lastKnownText(reach.known, t), "stale");
  const live = account.live;
  switch (live.state) {
    case "running": {
      if (!live.since) return still("online", t("cloudAfk.state.runningNow"), "ok");
      const up = Math.max(0, nowMs / 1000 - live.since);
      // The words change where the shown seconds (first minute) or minutes do.
      const next = up < 60 ? 1000 - (nowMs % 1000) : 60_000 - ((up * 1000) % 60_000);
      return {
        signal: "online",
        text: t("cloudAfk.state.running", {
          uptime: formatDuration(up < 60 ? up : Math.floor(up / 60) * 60),
        }),
        tone: "ok",
        hint: null,
        nextChangeMs: Math.max(250, Math.round(next)),
      };
    }
    case "connecting":
      return still("pending", t("cloudAfk.state.connecting"), "muted");
    case "queued":
      return still(
        "idle",
        live.reason === "target_cap" ? t("cloudAfk.state.queuedFull") : t("cloudAfk.state.queued"),
        "muted",
      );
    case "waiting": {
      if (!live.retryAt) return still("idle", t("cloudAfk.state.waiting"), "muted");
      const left = live.retryAt * 1000 - nowMs;
      if (left <= 1000) return still("pending", t("cloudAfk.state.connecting"), "muted");
      // In words, as the desktop card beside it says it ("4 dakika sonra"; design.md §7).
      const secs = Math.ceil(left / 1000);
      return {
        signal: "idle",
        text: t("cloudAfk.state.waitingIn", { time: waitWords(secs, t) }),
        tone: "muted",
        hint: null,
        nextChangeMs: Math.max(1, left - (secs - waitWordsChangeIn(secs)) * 1000),
      };
    }
    case "stopped":
      return still("idle", t("cloudAfk.state.stopped"), "muted");
    default:
      return still("idle", t("cloudAfk.state.unknown"), "muted");
  }
}

/** In the game, or on its way there: a stop makes sense, a console can type. */
export function isCloudActive(account: CloudAccount): boolean {
  return account.desired === "run" && !account.hold && !account.expired;
}

/** The client is in the game now (the console can send). */
export function isInGame(account: CloudAccount): boolean {
  return isCloudActive(account) && account.live.state === "running";
}

/** Why its console cannot type now (`cloudAfk.console.shut.*`): what has to happen first. */
export type ConsoleShut = "start" | "joining" | "maintenance" | "expired" | "password" | "held";

export function consoleShut(account: CloudAccount): ConsoleShut {
  const hold = account.hold;
  if (account.expired || hold?.kind === "expired") return "expired";
  switch (hold?.kind) {
    case undefined:
      return account.desired === "run" ? "joining" : "start";
    case "paused":
      return hold.mode === "off" ? "held" : "maintenance";
    // Starts by itself once there is room.
    case "no_host":
      return "joining";
    case "cause":
      return hold.cause === "wrongPassword" ? "password" : "start";
    default:
      return "held";
  }
}

/** What the card's main button does. */
export type CloudPrimary = "start" | "stop" | "renew" | "fixPassword" | "none";

export function cloudPrimary(account: CloudAccount): CloudPrimary {
  const hold = account.hold;
  if (account.expired || hold?.kind === "expired") return "renew";
  if (hold?.kind === "suspended" || hold?.kind === "restricted") return "none";
  // Stopped on a password the server turned down: the next step is the settings ("Şifreyi düzelt"),
  // not a start that would stop again (AFK-CLEAR).
  if (hold?.kind === "cause" && hold.cause === "wrongPassword") return "fixPassword";
  // A stop for good ends with the next start (the player fixed it; the service clears the hold).
  const stoppedForGood = hold?.kind === "cause" || hold?.kind === "server_blocked";
  return account.desired === "run" && !stoppedForGood ? "stop" : "start";
}

/** Stopped on a password the server turned down (the settings say where it is). */
export function stoppedOnPassword(account: CloudAccount): boolean {
  return account.hold?.kind === "cause" && account.hold.cause === "wrongPassword";
}

/** The paid time left in words; for an expired account how long its settings are kept. */
export function timeLeft(account: CloudAccount, nowMs: number, t: TFunction): string {
  const now = nowMs / 1000;
  if (account.expired) {
    return t("cloudAfk.time.graceLeft", {
      count: Math.max(0, Math.ceil((account.graceUntil - now) / 86_400)),
    });
  }
  const left = account.expiresAt - now;
  if (left >= 86_400) return t("cloudAfk.time.daysLeft", { count: Math.floor(left / 86_400) });
  if (left >= 3600) return t("cloudAfk.time.hoursLeft", { count: Math.floor(left / 3600) });
  return t("cloudAfk.time.minutesLeft", { count: Math.max(1, Math.ceil(left / 60)) });
}

/** The paid time's last week, as afk.projects.gg counts it. */
export const ENDING_SOON_SECS = 7 * 86_400;

/**
 * The time left reads gold in its last week, as on the site: renewal is open at any time now, so
 * an open renewal alone no longer says the time is running out.
 */
export function endsSoon(account: CloudAccount, nowMs: number): boolean {
  return !account.expired && account.expiresAt - nowMs / 1000 <= ENDING_SOON_SECS;
}

/** "60.00" → "60 TL", "59.90" → "59,90 TL" (in English "59.90 TL"). */
export function formatPrice(priceTl: string): string {
  const value = Number(priceTl);
  if (!Number.isFinite(value)) return `${priceTl} TL`;
  const whole = Math.round(value * 100) % 100 === 0;
  const number = new Intl.NumberFormat(uiLocale(), {
    minimumFractionDigits: whole ? 0 : 2,
    maximumFractionDigits: 2,
  }).format(value);
  return `${number} TL`;
}

/**
 * The 7/24 Bulut card's price line ("Aylık 60 TL"), or why nothing can be bought now: no free
 * slot, or sales off (Studio's switch; SMALL12: the card showed the price while nothing was on
 * sale). `closed` greys the line and turns the panel's start off; null: no line at all.
 */
export function offerLine(
  overview: Pick<CloudOverview, "soldOut" | "salesOpen" | "monthPrice">,
  t: TFunction,
): { text: string; closed: boolean } | null {
  if (overview.soldOut) return { text: t("cloudAfk.intro.soldOut"), closed: true };
  if (!overview.salesOpen) return { text: t("cloudAfk.intro.salesClosed"), closed: true };
  if (!overview.monthPrice) return null;
  return {
    text: t("cloudAfk.intro.pricePerMonth", { price: formatPrice(overview.monthPrice) }),
    closed: false,
  };
}

/** `play.projects.gg`, or `host:port` when a port other than the default is set. */
export function serverLabel(server: { host: string; port: number }): string {
  return server.port && server.port !== 25565 ? `${server.host}:${server.port}` : server.host;
}
