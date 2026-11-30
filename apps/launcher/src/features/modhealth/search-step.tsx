// CRASH-HEAL: "Sorunlu Modu Bul" as a step of the mod health dialog. Before it starts: what
// happens (a few starts with some of the player's own mods off, close the game at the main menu,
// everything comes back). While it goes on: how the last start ended, which mods this start goes
// without, about how many starts are left, "Oyna" and "Durdur". When it ends: the mod it found
// ("Kapalı Tut ve Oyna", "Hepsini Açık Bırak"), or that the crash is not in the player's mods.
import {
  ArrowCounterClockwise,
  CheckCircle,
  Info,
  MagnifyingGlass,
  Play,
  WarningCircle,
} from "@phosphor-icons/react";
import { Button, toast } from "@pl/ui";
import { useQuery, useQueryClient } from "@tanstack/react-query";
import type { TFunction } from "i18next";
import { AnimatePresence, motion } from "motion/react";
import { type ReactNode, useState } from "react";
import { useTranslation } from "react-i18next";
import { showError } from "@/features/content/jobs";
import { enter, rise, stagger, useMotionPrefs } from "@/features/modcenter/motion";
import { api, type CrashSearch } from "@/lib/api";
import type { FlowStep } from "./flow";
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

/**
 * The search step: null when the dialog shows another step. `playNow` starts the instance's next
 * start (past the mod check: the search wants each start's own result), `close` closes the
 * dialog, `back` returns to the crash help, `reinstall` opens "Yeniden Yükle".
 */
export function useSearchStep({
  step,
  instanceId,
  playNow,
  close,
  back,
  reinstall,
}: {
  step: FlowStep | null;
  instanceId: string | null;
  playNow: () => void;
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
  if (step?.kind !== "search" || !instanceId) return null;

  // From a crash, a search that ended before is not shown again: a new one can start.
  const loaded = query.data ?? null;
  const search = step.fresh && loaded?.outcome && !started ? null : loaded;
  const refresh = () => {
    void queryClient.invalidateQueries({ queryKey: ["content-scan", instanceId] });
    void queryClient.invalidateQueries({ queryKey: ["mod-center", instanceId] });
    void queryClient.invalidateQueries({ queryKey: ["mod-check", instanceId] });
  };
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
      refresh();
    });
  const end = (kind: "stop" | "keep" | "allOn", keepOff: boolean, then: () => void) =>
    run(kind, async () => {
      await api.modHealth.searchEnd(instanceId, keepOff);
      queryClient.setQueryData(searchKey(instanceId), null);
      refresh();
      then();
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
          <Line index={2} icon={icon(<ArrowCounterClockwise size={19} />)}>
            {t("crashHeal.search.back")}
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
    return {
      titleKey: `search:run:${search.starts}`,
      title: t("crashHeal.search.title"),
      dismissible: busy === null,
      body: (
        <div className="space-y-4">
          <AnimatePresence initial={false}>
            {search.lastCrashed !== null ? (
              <motion.p
                key={`last-${search.starts}`}
                {...rise(prefs.reduce, 4, 0.24)}
                className="flex items-center gap-2.5 text-[14px] font-medium text-bone-50"
              >
                {search.lastCrashed ? (
                  <WarningCircle size={19} weight="fill" className="shrink-0 text-flare-400" />
                ) : (
                  <CheckCircle size={19} weight="fill" className="shrink-0 text-jade-400" />
                )}
                {search.lastCrashed
                  ? t("crashHeal.search.lastCrashed")
                  : t("crashHeal.search.lastOpened")}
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
          <Button variant="primary" disabled={busy !== null} onClick={playNow}>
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
        <motion.p
          {...rise(prefs.reduce, 4, 0.26)}
          className="flex items-start gap-2.5 text-[14.5px] leading-relaxed text-bone-100"
        >
          <CheckCircle size={19} weight="fill" className="mt-[2px] shrink-0 text-jade-400" />
          <span className="min-w-0">{t("crashHeal.search.found", { name: outcome.name })}</span>
        </motion.p>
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
              void end("keep", true, () => {
                toast.success(t("crashHeal.search.kept", { name: outcome.name }));
                playNow();
              })
            }
          >
            {t("crashHeal.search.keep")}
          </Button>
        </>
      ),
    };
  }

  // Not in the player's mods, or the starts did not agree: every mod is back already.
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
        <span className="min-w-0">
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
