// CRASH-HEAL: "Sorunlu Modu Bul" as a step of the mod health dialog. Before it starts: what
// happens (a few starts with some of the player's own mods out, each in a folder of its own with no
// worlds, close the game at the main menu). While it goes on: what the last start said, which mods
// this start goes without, about how many starts are left, "Oyna" and "Durdur". When it ends: the
// mod it found and the mods that need it ("Kapalı Tut ve Oyna", "Hepsini Açık Bırak"), or that the
// crash is not in the player's mods.
import {
  CheckCircle,
  FolderSimple,
  Info,
  MagnifyingGlass,
  Play,
  Warning,
  WarningCircle,
} from "@phosphor-icons/react";
import { Button, toast } from "@pl/ui";
import { useQuery, useQueryClient } from "@tanstack/react-query";
import type { TFunction } from "i18next";
import { AnimatePresence, motion } from "motion/react";
import { type ReactNode, useEffect, useState } from "react";
import { useTranslation } from "react-i18next";
import { showError } from "@/features/content/jobs";
import { enter, rise, stagger, useMotionPrefs } from "@/features/modcenter/motion";
import { api, type CrashSearch } from "@/lib/api";
import { type FlowStep, useModFlow } from "./flow";
import { joinNames } from "./texts";

/** What the flow dialog shows for the search step. */
export interface SearchStepView {
  titleKey: string;
  title: ReactNode;
  body: ReactNode;
  footer: ReactNode;
  dismissible: boolean;
}

/** Query key of an instance's search. */
export const searchKey = (instanceId: string) => ["crash-search", instanceId] as const;

/**
 * The mods a start goes without, in one sentence: "Bu denemede 6 mod kapalı: A, B, C ve 3 mod
 * daha." (one mod by its name alone).
 */
export function asideText(t: TFunction, search: Pick<CrashSearch, "aside" | "asideCount">): string {
  const shown = search.aside.filter(Boolean);
  const rest = search.asideCount - shown.length;
  const names =
    rest > 0
      ? t("crashHeal.search.more", { names: shown.join(", "), count: rest })
      : joinNames(shown);
  return t("crashHeal.search.aside", { count: Math.max(1, search.asideCount), names });
}

/** A line of the step: an icon and a sentence, rising in. */
function Line({ icon, index, children }: { icon: ReactNode; index: number; children: ReactNode }) {
  const prefs = useMotionPrefs();
  const shift = (px: number) => (prefs.reduce ? "none" : `translateY(${px}px)`);
  return (
    <motion.li
      initial={{ opacity: 0, transform: shift(6) }}
      animate={{
        opacity: 1,
        transform: shift(0),
        transition: { ...enter(0.26), delay: stagger(index, 0.045) },
      }}
      className="flex items-start gap-3"
    >
      <span className="mt-px shrink-0">{icon}</span>
      <div className="min-w-0 flex-1 text-[13.5px] leading-relaxed text-pretty text-bone-100">
        {children}
      </div>
    </motion.li>
  );
}

/** The icon and sentence of what the last start said. */
function lastLine(t: TFunction, last: NonNullable<CrashSearch["last"]>) {
  switch (last) {
    case "opened":
      return {
        icon: <CheckCircle size={19} weight="fill" className="shrink-0 text-jade-400" />,
        text: t("crashHeal.search.lastOpened"),
      };
    case "crashed":
      return {
        icon: <WarningCircle size={19} weight="fill" className="shrink-0 text-flare-400" />,
        text: t("crashHeal.search.lastCrashed"),
      };
    case "other":
      return {
        icon: <Warning size={19} weight="fill" className="shrink-0 text-caution-300" />,
        text: t("crashHeal.search.lastOther"),
      };
    default:
      return {
        icon: <Info size={19} className="shrink-0 text-ash-300" />,
        text: t("crashHeal.search.lastEarly"),
      };
  }
}

/**
 * The search step: null when the dialog shows another step. `playStart` plays the search's next
 * start (in its own folder), `play` plays the instance as usual (after the found mod went off),
 * `close` closes the dialog, `back` returns to the crash help, `reinstall` opens "Yeniden Yükle".
 */
export function useSearchStep({
  step,
  instanceId,
  session,
  playStart,
  play,
  close,
  back,
  reinstall,
}: {
  step: FlowStep | null;
  instanceId: string | null;
  /** The flow's session: a new flow starts afresh. */
  session: number;
  playStart: () => void;
  play: () => void;
  close: () => void;
  back: () => void;
  reinstall: () => void;
}): SearchStepView | null {
  const { t } = useTranslation();
  const prefs = useMotionPrefs();
  const queryClient = useQueryClient();
  const [busy, setBusy] = useState<"start" | "stop" | "keep" | "allOn" | null>(null);
  // Started in this step: its result shows even when it ends at once.
  const [started, setStarted] = useState(false);
  const active = step?.kind === "search" && Boolean(instanceId);
  const query = useQuery({
    queryKey: searchKey(instanceId ?? ""),
    queryFn: () => api.modHealth.searchState(instanceId ?? ""),
    enabled: active,
    staleTime: 0,
    refetchOnMount: "always",
    retry: false,
  });
  // A new flow starts afresh.
  // biome-ignore lint/correctness/useExhaustiveDependencies: runs once per flow opened
  useEffect(() => {
    setStarted(false);
    setBusy(null);
  }, [session]);
  // A start (or a game) ended: the search moved on, read it again, focus or not. The dialog stays
  // mounted while closed, so nothing else would ask.
  const tick = useModFlow((s) => s.searchTick);
  // biome-ignore lint/correctness/useExhaustiveDependencies: runs once per start that ended
  useEffect(() => {
    if (active) void query.refetch();
  }, [tick, session]);
  if (step?.kind !== "search" || !instanceId) return null;

  // From a crash, a search that ended before is not shown again: a new one can start.
  const loaded = query.data ?? null;
  const search = step.fresh && loaded?.outcome && !started ? null : loaded;
  const run = async (kind: NonNullable<typeof busy>, action: () => Promise<void>) => {
    if (busy) return;
    setBusy(kind);
    try {
      await action();
    } catch (error) {
      showError(error);
    } finally {
      setBusy(null);
    }
  };
  const start = () =>
    run("start", async () => {
      const view = await api.modHealth.searchStart(instanceId);
      queryClient.setQueryData(searchKey(instanceId), view);
      setStarted(true);
    });
  const end = (kind: "stop" | "keep" | "allOn", keepOff: boolean, then: (off: string[]) => void) =>
    run(kind, async () => {
      const off = await api.modHealth.searchEnd(instanceId, keepOff);
      queryClient.setQueryData(searchKey(instanceId), null);
      if (off.length > 0) {
        void queryClient.invalidateQueries({ queryKey: ["content-scan", instanceId] });
        void queryClient.invalidateQueries({ queryKey: ["mod-center", instanceId] });
        void queryClient.invalidateQueries({ queryKey: ["mod-check", instanceId] });
      }
      then(off);
    });
  const icon = (node: ReactNode, tone = "text-gold-300") => (
    <span className={tone} aria-hidden>
      {node}
    </span>
  );

  // Before it starts: what happens.
  if (!search) {
    return {
      titleKey: "search:intro",
      title: t("crashHeal.search.title"),
      dismissible: busy === null,
      body: query.isPending ? (
        <div className="h-24" aria-busy />
      ) : (
        <ul className="space-y-3.5">
          <Line index={0} icon={icon(<Play size={19} />)}>
            {t("crashHeal.search.starts")}
          </Line>
          <Line index={1} icon={icon(<MagnifyingGlass size={19} />)}>
            {t("crashHeal.search.menu")}
          </Line>
          <Line index={2} icon={icon(<FolderSimple size={19} />)}>
            {t("crashHeal.search.safe")}
          </Line>
        </ul>
      ),
      footer: (
        <>
          <Button variant="ghost" disabled={busy !== null} onClick={back}>
            {t("crashHeal.search.cancel")}
          </Button>
          <Button
            variant="primary"
            aria-busy={busy === "start"}
            className={busy === "start" ? "scale-[0.97]" : undefined}
            onClick={() => void start()}
          >
            {t("crashHeal.search.start")}
          </Button>
        </>
      ),
    };
  }

  const outcome = search.outcome;
  if (!outcome) {
    // A start is next: what the last one said, which mods this one goes without.
    const last = search.last ? lastLine(t, search.last) : null;
    return {
      titleKey: `search:run:${search.starts}:${search.last ?? "none"}`,
      title: t("crashHeal.search.title"),
      dismissible: busy === null,
      body: (
        <div className="space-y-4">
          <AnimatePresence initial={false}>
            {last ? (
              <motion.p
                key={`last-${search.starts}-${search.last}`}
                {...rise(prefs.reduce, 4, 0.24)}
                className="flex items-start gap-2.5 text-[14px] font-medium text-bone-50"
              >
                <span className="mt-[2px]" aria-hidden>
                  {last.icon}
                </span>
                <span className="min-w-0 text-pretty">{last.text}</span>
              </motion.p>
            ) : null}
          </AnimatePresence>
          <ul className="space-y-3.5">
            <Line index={0} icon={icon(<MagnifyingGlass size={19} />)}>
              {asideText(t, search)}
            </Line>
            <Line index={1} icon={icon(<Play size={19} />)}>
              {t("crashHeal.search.next")}
            </Line>
          </ul>
          <p className="text-[13px] text-ash-300">
            {t("crashHeal.search.left", { count: Math.max(1, search.left) })}
          </p>
        </div>
      ),
      footer: (
        <>
          <Button
            variant="ghost"
            disabled={busy !== null}
            onClick={() =>
              void end("stop", false, () => {
                toast.success(t("crashHeal.search.stopped"));
                close();
              })
            }
          >
            {t("crashHeal.search.stop")}
          </Button>
          <Button variant="primary" disabled={busy !== null} onClick={playStart}>
            {t("crashHeal.search.play")}
          </Button>
        </>
      ),
    };
  }

  if (outcome.kind === "found") {
    return {
      titleKey: "search:found",
      title: t("crashHeal.search.foundTitle"),
      dismissible: busy === null,
      body: (
        <motion.div {...rise(prefs.reduce, 4, 0.26)} className="space-y-1.5">
          <p className="flex items-start gap-2.5 text-[14.5px] leading-relaxed text-bone-100">
            <CheckCircle size={19} weight="fill" className="mt-[2px] shrink-0 text-jade-400" />
            <span className="min-w-0 text-pretty">
              {t("crashHeal.search.found", { name: outcome.name })}
            </span>
          </p>
          {outcome.needing.length > 0 ? (
            <p className="pl-[29px] text-[13px] text-pretty text-ash-300">
              {t("crashHeal.search.needing", {
                count: outcome.needing.length,
                names: joinNames(outcome.needing),
              })}
            </p>
          ) : null}
        </motion.div>
      ),
      footer: (
        <>
          <Button
            variant="ghost"
            disabled={busy !== null}
            onClick={() => void end("allOn", false, close)}
          >
            {t("crashHeal.search.allOn")}
          </Button>
          <Button
            variant="primary"
            disabled={busy !== null && busy !== "keep"}
            aria-busy={busy === "keep"}
            className={busy === "keep" ? "scale-[0.97]" : undefined}
            onClick={() =>
              void end("keep", true, (off) => {
                if (off.length > 0) {
                  toast.success(
                    t("crashHeal.search.kept", { count: off.length, names: joinNames(off) }),
                  );
                }
                play();
              })
            }
          >
            {t("crashHeal.search.keep")}
          </Button>
        </>
      ),
    };
  }

  // Not in the player's mods, or the starts did not agree.
  const notInMods = outcome.kind === "notInMods";
  return {
    titleKey: `search:${outcome.kind}`,
    title: notInMods ? t("crashHeal.search.notInModsTitle") : t("crashHeal.search.unclearTitle"),
    dismissible: busy === null,
    body: (
      <motion.p
        {...rise(prefs.reduce, 4, 0.26)}
        className="flex items-start gap-2.5 text-[14.5px] leading-relaxed text-bone-100"
      >
        <Info size={18} className="mt-[3px] shrink-0 text-ash-300" aria-hidden />
        <span className="min-w-0 text-pretty">
          {notInMods ? t("crashHeal.search.notInMods") : t("crashHeal.search.unclear")}
        </span>
      </motion.p>
    ),
    footer: (
      <>
        <Button
          variant="ghost"
          disabled={busy !== null}
          onClick={() => void end("stop", false, close)}
        >
          {t("crashHeal.close")}
        </Button>
        <Button
          variant="primary"
          disabled={busy !== null}
          onClick={() => void end("stop", false, reinstall)}
        >
          {t("crashHeal.search.reinstall")}
        </Button>
      </>
    ),
  };
}
