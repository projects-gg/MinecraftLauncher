// The mod health flow: one dialog that moves through a crash, mods that stop a launch, a
// repair ("Onar") and a reinstall ("Yeniden yükle") without closing in between, so every step
// glides out of the one before it.
import { toast } from "@pl/ui";
import { useQuery, useQueryClient } from "@tanstack/react-query";
import { useEffect } from "react";
import { create } from "zustand";
import { openModCenter } from "@/features/modcenter/notices";
import { api, type LaunchOptions, type ModCheck, type RepairScope } from "@/lib/api";
import i18n from "@/lib/i18n";

/** Where the flow started: it decides whether the end offers "Oyna". */
export type FlowOrigin = "crash" | "blocked" | "center";

export type FlowStep =
  | { kind: "crash" }
  | { kind: "blocked"; check: ModCheck }
  /** The pack's mod keys clash in an older options.txt: asked before the launch (KEYS2). */
  | { kind: "keys"; check: ModCheck }
  | { kind: "repair"; scope: RepairScope }
  | { kind: "reinstall" }
  /**
   * "Sorunlu Modu Bul" (CRASH-HEAL): what it does before it starts, then each start's mods and how
   * it ended. `fresh`: opened from a crash, so an ended search is not shown again.
   */
  | { kind: "search"; fresh?: boolean };

interface ModFlowState {
  instanceId: string | null;
  origin: FlowOrigin | null;
  step: FlowStep | null;
  /** Steps to go back to ("Vazgeç" in the reinstall confirmation). */
  history: FlowStep[];
  /** Counts the flows opened: a new one starts its jobs afresh, going back does not. */
  session: number;
  /**
   * The options of the launch the flow stopped (its world, its server, its account): "Oyna" and
   * "Yine de başlat" start that launch again, not a plain OYNA.
   */
  options: LaunchOptions | null;
  open: (
    instanceId: string,
    origin: FlowOrigin,
    step: FlowStep,
    options?: LaunchOptions | null,
  ) => void;
  go: (step: FlowStep) => void;
  back: () => boolean;
  close: () => void;
  /**
   * Counts the search starts and games that ended (CRASH-HEAL): the search step reads the search
   * again on each, focus or not (a start ends while the launcher sits behind the game).
   */
  searchTick: number;
  /** A search start or a game ended: the search step reads the search again. */
  searchChanged: () => void;
}

export const useModFlow = create<ModFlowState>()((set, get) => ({
  instanceId: null,
  origin: null,
  step: null,
  history: [],
  session: 0,
  options: null,
  open: (instanceId, origin, step, options = null) =>
    set((s) => ({ instanceId, origin, step, history: [], session: s.session + 1, options })),
  go: (step) => {
    const { step: current, history } = get();
    set({ step, history: current ? [...history, current] : history });
  },
  back: () => {
    const { history } = get();
    const previous = history[history.length - 1];
    if (!previous) return false;
    set({ step: previous, history: history.slice(0, -1) });
    return true;
  },
  close: () => set({ step: null, history: [] }),
  searchTick: 0,
  searchChanged: () => set((s) => ({ searchTick: s.searchTick + 1 })),
}));

/**
 * The options "Oyna" in the flow starts with: those of the launch it stopped (null after a crash
 * or from the mod center), past the mod check when the player said so ("Yine de başlat").
 */
export function retryOptions(
  options: LaunchOptions | null,
  ignoreModIssues: boolean,
): LaunchOptions | undefined {
  if (!ignoreModIssues) return options ?? undefined;
  return { ...options, ignoreModIssues: true };
}

/** Query key of an instance's mod check. */
export const modCheckKey = (instanceId: string) => ["mod-check", instanceId] as const;

/** Keys whose refresh means the mods folder may have changed. */
const related = (instanceId: string, key: readonly unknown[]) =>
  key[1] === instanceId &&
  (key[0] === "mod-center" ||
    key[0] === "instance" ||
    (key[0] === "content-scan" && key[2] === "mod"));

/**
 * The mod check of an instance, checked again whenever the mod center, the instance or its
 * mods list is refreshed (any change to the mods folder goes through one of them) and when the
 * page opens. Cheap: the jars are cached by size and time.
 */
export function useModCheck(instanceId: string, enabled = true) {
  const queryClient = useQueryClient();
  useEffect(() => {
    const cache = queryClient.getQueryCache();
    return cache.subscribe((event) => {
      if (
        event.type === "updated" &&
        event.action.type === "invalidate" &&
        related(instanceId, event.query.queryKey)
      ) {
        void queryClient.invalidateQueries({ queryKey: modCheckKey(instanceId) });
      }
    });
  }, [queryClient, instanceId]);
  return useQuery({
    queryKey: modCheckKey(instanceId),
    queryFn: () => api.modHealth.check(instanceId),
    enabled,
    staleTime: 0,
    refetchOnMount: "always",
    retry: false,
  });
}

/**
 * The mods folder of an instance changed outside React (a crash the launcher answered by itself,
 * cover.ts): the dialog, always mounted, has the queries and reads them again.
 */
let modsChangedListener: ((instanceId: string) => void) | null = null;

export function onModsChanged(listener: (instanceId: string) => void): () => void {
  modsChangedListener = listener;
  return () => {
    if (modsChangedListener === listener) modsChangedListener = null;
  };
}

export function modsChanged(instanceId: string) {
  modsChangedListener?.(instanceId);
}

/** After a repair or reinstall: everything that shows the mods folder is read again. */
export function refreshAfterRepair(
  queryClient: ReturnType<typeof useQueryClient>,
  instanceId: string,
) {
  for (const key of [
    modCheckKey(instanceId),
    ["mod-center", instanceId],
    ["instance", instanceId],
    ["instances"],
    ["content-scan", instanceId, "mod"],
  ]) {
    void queryClient.invalidateQueries({ queryKey: key });
  }
}

/** Warnings found right before a launch: a quiet toast, details in the mod center. */
export function announceModWarnings(instanceId: string) {
  toast(i18n.t("modHealth.toast.warnings"), {
    duration: 8000,
    action: {
      label: i18n.t("modHealth.toast.details"),
      onClick: () => openModCenter(instanceId),
    },
  });
}
