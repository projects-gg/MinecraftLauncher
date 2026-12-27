// The actions of an AFK account of this computer, one list for its card's "⋯" and right click and for
// its page's "⋯" (there without the console and the settings: they are the page's tabs).
import {
  ArrowsClockwise,
  FolderOpen,
  GearSix,
  Key,
  Play,
  StopCircle,
  Terminal,
  Trash,
  X,
} from "@phosphor-icons/react";
import type { MenuItem } from "@pl/ui";
import { useTranslation } from "react-i18next";
import { type AfkAccount, api } from "@/lib/api";
import { useMoveMenuItem } from "./cloud/location";
import { useGuardedConnect } from "./cloud/use-cloud";
import { runAfk } from "./errors";
import { primaryAction } from "./primary-action";
import { useAfkReconnect } from "./reconnect";

export function useHereMenu(
  account: AfkAccount,
  {
    onFixLogin,
    onConsole,
    onSettings,
    onRemove,
  }: {
    onFixLogin: () => void;
    /** Absent on the account's page. */
    onConsole?: () => void;
    onSettings?: () => void;
    onRemove: () => void;
  },
): Array<MenuItem | null> {
  const { t } = useTranslation();
  const reconnect = useAfkReconnect();
  // Asks first when the same account runs in 7/24 Bulut (cloud/use-cloud.ts).
  const guardedConnect = useGuardedConnect();
  const moveItem = useMoveMenuItem(account);
  const connect = () => guardedConnect(account);
  const stop = () => runAfk(api.afkStop(account.id), t("afk.stopFailed"));
  const openFolder = () => runAfk(api.afkOpenFolder(account.id), t("afk.openFolderFailed"));
  const action = primaryAction(account.state);

  // The main button's action leads the menu too.
  const main: Record<ReturnType<typeof primaryAction>, MenuItem> = {
    connect: { label: t("afk.connect"), icon: <Play size={16} />, onSelect: connect },
    stop: { label: t("afk.stop"), icon: <StopCircle size={16} />, onSelect: stop },
    cancel: { label: t("afkConnect.cancel"), icon: <X size={16} />, onSelect: stop },
    retry: { label: t("common.retry"), icon: <ArrowsClockwise size={16} />, onSelect: connect },
    fixPassword: {
      label: t("afkClear.fixPassword"),
      icon: <Key size={16} />,
      onSelect: onFixLogin,
    },
    fixLogin: { label: t("qol.afk.fixLogin"), icon: <Key size={16} />, onSelect: onFixLogin },
  };

  // The page has the main button and the reconnect beside this menu.
  const page = !onConsole;
  return [
    ...(page ? [] : [main[action]]),
    // Fixed in another way (on the server's site): connecting stays one press away.
    ...(action === "fixPassword" || action === "fixLogin"
      ? [{ label: t("afk.connect"), icon: <Play size={16} />, onSelect: connect }]
      : []),
    ...(account.state.kind === "connected" && !page
      ? [
          {
            label: t("afk.reconnect"),
            icon: <ArrowsClockwise size={16} />,
            onSelect: () => reconnect.mutate(account.id),
          },
        ]
      : []),
    ...(account.state.kind === "reconnecting" && !page
      ? [
          {
            label: t("afkReconnect.now"),
            icon: <Play size={16} />,
            onSelect: () => reconnect.mutate(account.id),
          },
        ]
      : []),
    ...(onConsole
      ? [{ label: t("afkPage.tabs.live"), icon: <Terminal size={16} />, onSelect: onConsole }]
      : []),
    ...(onSettings
      ? [{ label: t("afk.settings"), icon: <GearSix size={16} />, onSelect: onSettings }]
      : []),
    { label: t("afk.openFolder"), icon: <FolderOpen size={16} />, onSelect: openFolder },
    ...(moveItem ? [moveItem] : []),
    null,
    { label: t("afk.remove"), icon: <Trash size={16} />, danger: true, onSelect: onRemove },
  ];
}
