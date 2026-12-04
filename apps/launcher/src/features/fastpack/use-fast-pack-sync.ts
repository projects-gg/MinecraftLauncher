import { useQuery } from "@tanstack/react-query";
import { useEffect } from "react";
import { usePrefs } from "@/stores/prefs";
import { fastPackApi, fastPackStateQuery } from "./api";

/**
 * Keeps "Hızlı kaynak paketi yükleme" in step with the launcher (mounted once, with the command
 * bar): the switch, and "Sunucuların Kaynak Paketleri Hatırlansın" under it, go to Rust at the
 * start and on every change, so the pack syncs that run while the page rests (background
 * preparation, a game start) follow them. It also loads the row's view for the install Play opens
 * once the install list is read, so Settings → Genel opens with the row in place instead of pushing
 * the rows below it when the view arrives.
 */
export function useFastPackSync(playId: string | null, instancesRead: boolean) {
  const enabled = usePrefs((s) => s.fastPacks);
  const remember = usePrefs((s) => s.packMemory);
  useEffect(() => {
    void fastPackApi.configure(enabled).catch(() => {});
  }, [enabled]);
  useEffect(() => {
    void fastPackApi.remember(remember).catch(() => {});
  }, [remember]);
  useQuery({ ...fastPackStateQuery(playId), enabled: instancesRead });
}
