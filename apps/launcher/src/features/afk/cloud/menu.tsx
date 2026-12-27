// The actions of a 7/24 Bulut account, one list for its card's "⋯" and right click and for its page's
// "⋯" (there without what the page's tabs already are).
import {
  ArrowSquareOut,
  ArrowsClockwise,
  Backpack,
  ChatsCircle,
  Cloud,
  Copy,
  Desktop,
  FishSimple,
  GearSix,
  Hammer,
  Key,
  Play,
  SneakerMove,
  StopCircle,
  Terminal,
  Trash,
  X,
} from "@phosphor-icons/react";
import type { MenuItem } from "@pl/ui";
import { useState } from "react";
import { useTranslation } from "react-i18next";
import { type AfkAccount, api } from "@/lib/api";
import { afkFailed, runAfk } from "../errors";
import { primaryAction } from "../primary-action";
import { useAfkReconnect } from "../reconnect";
import { type CloudAccount, cloudApi } from "./api";
import { wasPlusAccount } from "./plus/membership";
import { cloudPrimary, isInGame } from "./status";
import type { TwinPlace } from "./twins";
import { useGuardedConnect, useRunHere, useRunInCloud } from "./use-cloud";

/** Menu items with a separator (null) only between groups: none first or last, never two in a row. */
function separated(items: Array<MenuItem | null>): Array<MenuItem | null> {
  const out: Array<MenuItem | null> = [];
  for (const item of items) {
    if (item === null && (out.length === 0 || out[out.length - 1] === null)) continue;
    out.push(item);
  }
  if (out[out.length - 1] === null) out.pop();
  return out;
}

/** The move of an account in both places to the other one: its words and its run, or null. */
export function useTwinMove(account: CloudAccount, here: AfkAccount | null, place: TwinPlace) {
  const { t } = useTranslation();
  const runHere = useRunHere();
  const runInCloud = useRunInCloud();
  const [busy, setBusy] = useState(false);
  if (!here) return null;
  // The cloud one takes over only while nothing holds it (a stop to fix, the time up).
  const toCloud = place === "here" && !account.hold && !account.expired;
  const toHere = place === "cloud" && here.state.kind !== "stopping";
  if (!toHere && !toCloud) return null;
  const run = async () => {
    if (busy) return;
    setBusy(true);
    try {
      await (toHere ? runHere(account, here) : runInCloud(account, here));
    } finally {
      setBusy(false);
    }
  };
  return {
    toHere,
    busy,
    run,
    label: toHere ? t("afkClear.twin.runHere") : t("afkClear.twin.runInCloud"),
  };
}

export type TwinMove = NonNullable<ReturnType<typeof useTwinMove>>;

/** What the copy here offers while the card speaks for this computer (its menu's first group). */
function useHereItems(here: AfkAccount | null, onFixLogin: () => void): MenuItem[] {
  const { t } = useTranslation();
  const connect = useGuardedConnect();
  const reconnect = useAfkReconnect();
  if (!here) return [];
  const stop = () => runAfk(api.afkStop(here.id), t("afk.stopFailed"));
  const items: Record<ReturnType<typeof primaryAction>, MenuItem> = {
    connect: { label: t("afk.connect"), icon: <Play size={16} />, onSelect: () => connect(here) },
    stop: { label: t("afk.stop"), icon: <StopCircle size={16} />, onSelect: stop },
    cancel: { label: t("afkConnect.cancel"), icon: <X size={16} />, onSelect: stop },
    retry: {
      label: t("common.retry"),
      icon: <ArrowsClockwise size={16} />,
      onSelect: () => connect(here),
    },
    fixPassword: {
      label: t("afkClear.fixPassword"),
      icon: <Key size={16} />,
      onSelect: onFixLogin,
    },
    fixLogin: { label: t("qol.afk.fixLogin"), icon: <Key size={16} />, onSelect: onFixLogin },
  };
  return [
    items[primaryAction(here.state)],
    ...(here.state.kind === "connected"
      ? [
          {
            label: t("afk.reconnect"),
            icon: <ArrowsClockwise size={16} />,
            onSelect: () => reconnect.mutate(here.id),
          },
        ]
      : []),
  ];
}

/** Each entry of an optional part shows only with its handler. */
export interface CloudMenuActions {
  /** The copy on this computer, if there is one. */
  here: AfkAccount | null;
  /** That copy while the card speaks for it (it runs here). */
  local: AfkAccount | null;
  /** The cloud's machine is out of reach: what needs it waits (CLOUD-STALE). */
  away: boolean;
  move: TwinMove | null;
  onStart: () => void;
  onStop: () => void;
  onRestart: () => void;
  onFixLogin: () => void;
  onHereFixLogin?: () => void;
  onConsole?: () => void;
  onSettings?: () => void;
  onHereSettings?: () => void;
  onInventory?: () => void;
  onMovement?: () => void;
  onFishing?: () => void;
  onMining?: () => void;
  onCopy?: () => void;
  onPlus?: () => void;
  onUpgrade?: () => void;
  onHereRemove?: () => void;
  /** The site's page to open: the account, or its AFK+ tab. */
  site?: "account" | "plusAccount";
}

export function useCloudMenu(
  account: CloudAccount,
  {
    here,
    local,
    away,
    move,
    onStart,
    onStop,
    onRestart,
    onFixLogin,
    onHereFixLogin,
    onConsole,
    onSettings,
    onHereSettings,
    onInventory,
    onMovement,
    onFishing,
    onMining,
    onCopy,
    onPlus,
    onUpgrade,
    onHereRemove,
    site = "account",
  }: CloudMenuActions,
): Array<MenuItem | null> {
  const { t } = useTranslation();
  const action = cloudPrimary(account);
  const hereItems = useHereItems(local, onHereFixLogin ?? onFixLogin);
  const openSite = (page: "account" | "plusAccount" | "renew") => () =>
    void cloudApi
      .open(page, account.id)
      .catch((error: unknown) => afkFailed(error, t("cloudAfk.actions.failed")));
  const start: MenuItem = {
    label: t("cloudAfk.actions.start"),
    icon: <Play size={16} />,
    onSelect: onStart,
    disabled: away,
  };
  /** One entry, or none without its handler. */
  const entry = (label: string, icon: MenuItem["icon"], onSelect?: () => void): MenuItem[] =>
    onSelect ? [{ label, icon, onSelect }] : [];

  // The page has the main button and the reconnect beside this menu.
  const page = !onConsole;
  // Fixed elsewhere (the site, another computer): starting stays one press away.
  const startAnyway = action === "fixPassword" ? [start] : [];
  // Groups: the account itself, where it runs, what it shows, its settings, then the site, and last
  // the copy here's removal. A separator stands only between groups.
  return separated([
    ...(page
      ? startAnyway
      : local
        ? hereItems
        : [
            action === "start"
              ? start
              : action === "stop"
                ? {
                    label: t("cloudAfk.actions.stop"),
                    icon: <StopCircle size={16} />,
                    onSelect: onStop,
                    disabled: away,
                  }
                : action === "fixPassword"
                  ? {
                      label: t("afkClear.fixPassword"),
                      icon: <Key size={16} />,
                      onSelect: onFixLogin,
                      disabled: away,
                    }
                  : null,
            ...startAnyway,
            ...(isInGame(account)
              ? [
                  {
                    label: t("cloudAfk.actions.reconnect"),
                    icon: <ArrowsClockwise size={16} />,
                    onSelect: onRestart,
                    disabled: away,
                  },
                ]
              : []),
          ]),
    ...(move
      ? [
          {
            label: move.label,
            icon: move.toHere ? <Desktop size={16} /> : <Cloud size={16} />,
            onSelect: () => void move.run(),
            disabled: away,
          },
        ]
      : []),
    null,
    ...entry(t("cloudAfk.actions.console"), <Terminal size={16} />, onConsole),
    ...entry(t("cloudAfkFeat.tabs.inventory"), <Backpack size={16} />, onInventory),
    ...entry(t("cloudAfkMove.tab"), <SneakerMove size={16} />, onMovement),
    ...entry(t("cloudAfkAuto.tabs.fishing"), <FishSimple size={16} />, onFishing),
    ...entry(t("cloudAfkAuto.tabs.mining"), <Hammer size={16} />, onMining),
    null,
    ...entry(
      here ? t("afkClear.twin.cloudSettings") : t("cloudAfk.actions.settings"),
      <GearSix size={16} />,
      onSettings,
    ),
    ...entry(
      t("afkClear.twin.hereSettings"),
      <Desktop size={16} />,
      here ? onHereSettings : undefined,
    ),
    // A twin has two sets: the copy takes the cloud's, and says so.
    ...entry(
      here ? t("afkClear.twin.copyCloud") : t("cloudAfkFeat.copy.menu"),
      <Copy size={16} />,
      onCopy,
    ),
    ...entry(t("afkPlus.card.open"), <ChatsCircle size={16} />, onPlus),
    null,
    ...entry(
      t(wasPlusAccount(account) ? "afkPlus.ended.renew" : "afkPlus.card.upgrade"),
      <ArrowSquareOut size={16} />,
      onUpgrade,
    ),
    ...entry(
      account.expired ? t("cloudAfk.actions.reactivate") : t("cloudAfk.actions.renew"),
      <ArrowSquareOut size={16} />,
      account.renewal.open || account.expired ? openSite("renew") : undefined,
    ),
    ...entry(t("cloudAfk.actions.openSite"), <ArrowSquareOut size={16} />, openSite(site)),
    null,
    ...(here && onHereRemove
      ? [
          {
            label: t("afkClear.twin.removeHere"),
            icon: <Trash size={16} />,
            danger: true,
            onSelect: onHereRemove,
          },
        ]
      : []),
  ]);
}
