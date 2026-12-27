// What the AFK list and an account's page share (AFK-PAGE): the feeds that keep the accounts and the
// cloud's reach current, and the dialogs either may open (the two-places question, "Buluta taşı",
// removing an account).
import { useQuery, useQueryClient } from "@tanstack/react-query";
import { Outlet } from "@tanstack/react-router";
import { useEffect } from "react";
import { api } from "@/lib/api";
import { resetListScroll } from "./account/list-scroll";
import { useOpenAccount } from "./account/nav";
import { RemoveDialog } from "./account/remove";
import { CloudGuardDialog } from "./cloud/guard";
import { CloudMoveDialog } from "./cloud/move";
import { usePlusAuditPrune } from "./cloud/plus/use-plus";
import { useCloudPage, useCloudReachFeed, useCloudSync, useCloudUi } from "./cloud/use-cloud";

/** 7/24 Bulut's dialogs, while the service answers. */
function CloudLayers() {
  const { data, skewMs } = useCloudPage();
  const { data: desktop = [] } = useQuery({ queryKey: ["afk"], queryFn: () => api.afkAccounts() });
  const moveFor = useCloudUi((s) => s.moveFor);
  const openMove = useCloudUi((s) => s.openMove);
  const openAccount = useOpenAccount();
  const overview = data?.overview;
  if (!overview?.available) return null;
  return (
    <>
      <CloudMoveDialog
        desktop={desktop.find((d) => d.id === moveFor)}
        accounts={overview.session === "signedIn" ? overview.accounts : []}
        skewMs={skewMs}
        onClose={() => openMove(null)}
        onOpenConsole={(id) => openAccount({ place: "cloud", id, tab: "live" })}
      />
      <CloudGuardDialog />
    </>
  );
}

export function AfkLayout() {
  const queryClient = useQueryClient();
  useCloudSync();
  useCloudReachFeed();
  usePlusAuditPrune();
  useEffect(
    () => api.onAfkChange(() => void queryClient.invalidateQueries({ queryKey: ["afk"] })),
    [queryClient],
  );
  // Leaving AFK altogether: the list starts at its top the next time.
  useEffect(() => resetListScroll, []);
  return (
    <>
      <Outlet />
      <RemoveDialog />
      <CloudLayers />
    </>
  );
}
