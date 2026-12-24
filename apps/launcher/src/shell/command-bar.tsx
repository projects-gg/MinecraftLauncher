import { CaretUpDown, Check, Plus, SquaresFour } from "@phosphor-icons/react";
import {
  Chip,
  cn,
  easeOutExpo,
  isCut,
  OverflowTooltip,
  PlayButton,
  type PlayState,
  Progress,
  returnFocusAfterKeys,
  Switch,
  Tooltip,
  toast,
  useReduceMotion,
} from "@pl/ui";
import { useQuery, useQueryClient } from "@tanstack/react-query";
import { useNavigate } from "@tanstack/react-router";
import type { TFunction } from "i18next";
import { AnimatePresence, motion } from "motion/react";
import { DropdownMenu } from "radix-ui";
import { useEffect, useId, useMemo, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import { AccountFace, type FaceAccount } from "@/features/accounts/account-face";
import { holdPlay } from "@/features/accounts/play-hold";
import { useAccountsUi } from "@/features/accounts/store";
import { ACCOUNTS_KEY, useAccounts } from "@/features/accounts/use-accounts";
import {
  useOthersInGame,
  useOwnLaunch,
  useSelectedAccountId,
} from "@/features/accounts/use-own-launch";
import { RoutePicker } from "@/features/autojoin/route-picker";
import { useRoute } from "@/features/autojoin/use-route";
import {
  droppedAgain,
  launchErrorAction,
  NO_INTERNET,
  outOfReachAgain,
  SERVICE_UNREACHABLE,
  type ToldError,
  WORLD_OPEN,
} from "@/features/disk/launch-error";
import {
  dismissLaunchErrors,
  launchErrorTurn,
  launchToastOptions,
} from "@/features/disk/launch-toast";
import { showRoomToast } from "@/features/disk/room-toast";
import { useFastPackSync } from "@/features/fastpack/use-fast-pack-sync";
import { againLine, helpsWithLaunchError, helpToastLine } from "@/features/help/launch";
import { openHelp, useHelp } from "@/features/help/store";
import { useIasSyncPush } from "@/features/ias-sync/settings-row";
import { gameLine } from "@/features/library/custom-version";
import { sortInstances, useLibraryView } from "@/features/library/library-view";
import { useOfficialOffer } from "@/features/library/official";
import { prepareApi } from "@/features/prepare/api";
import { usePrepareSync } from "@/features/prepare/use-prepare-sync";
import { ResumeButton, useResumeTarget } from "@/features/resume/resume-button";
import { useDataMove } from "@/features/settings/data-move";
import { type AccountSummary, api, type InstanceSummary } from "@/lib/api";
import { copyDetails } from "@/lib/clipboard";
import { formatCount, formatDuration, formatRelative, formatSpeed } from "@/lib/format";
import { detectOs } from "@/lib/platform";
import { ariaKeyShortcuts } from "@/lib/shortcuts";
import { isOpening, type LaunchPhase, lastPlay, resumePlay, useLaunch } from "@/stores/launch";
import { barPhase, inProgress } from "@/stores/launch-owner";
import { usePrefs } from "@/stores/prefs";
import { type PrepareHint, usePrepare } from "@/stores/prepare";
import { InstanceIcon, prewarmInstanceIcons } from "./instance-icon";

function loaderLine(i: InstanceSummary, loaderName: string) {
  return gameLine(i, () => loaderName);
}

/**
 * The picker's second line: the game and loader version, or, while the instance prepares in the
 * background, a quiet "Hazırlanıyor %42" over a thin grey bar and then "Oynamaya hazır" for a
 * moment. The lines cross-fade in place; nothing around them moves.
 */
function PickerLine({
  selected,
  hint,
}: {
  selected: InstanceSummary | undefined;
  hint: PrepareHint | null;
}) {
  const { t } = useTranslation();
  const reduce = useReduceMotion();
  return (
    <span className="grid text-[12px] *:[grid-area:1/1]">
      <AnimatePresence initial={false}>
        {hint?.kind === "preparing" ? (
          <motion.span key="preparing" className="relative block min-w-0" {...swapIn(reduce)}>
            <span className="block truncate text-ash-300 tabular-nums">
              {t("prepare.preparing", { percent: Math.floor(hint.percent) })}
            </span>
            <span
              aria-hidden
              className="absolute inset-x-0 -bottom-[5px] h-[2px] overflow-hidden rounded-full bg-white/8"
            >
              <span
                className="block h-full origin-left rounded-full bg-ash-300/60 transition-transform duration-500 ease-out motion-reduce:transition-none"
                style={{ transform: `scaleX(${Math.min(1, Math.max(0, hint.percent / 100))})` }}
              />
            </span>
          </motion.span>
        ) : hint?.kind === "ready" ? (
          <motion.span
            key="ready"
            className="flex min-w-0 items-center gap-1 text-bone-100"
            {...swapIn(reduce)}
          >
            {/* Bone: OYNA beside it is the bar's one gold (design.md §2). */}
            <Check size={12} weight="bold" className="shrink-0 text-bone-100" />
            <span className="truncate">{t("prepare.ready")}</span>
          </motion.span>
        ) : (
          <motion.span key="version" className="block truncate text-ash-300" {...swapIn(reduce)}>
            {selected ? loaderLine(selected, t(`loaders.${selected.loader}`)) : ""}
          </motion.span>
        )}
      </AnimatePresence>
    </span>
  );
}

/**
 * One instance in the picker. A long name is cut to fit the row; pointing at the row (or reaching
 * it with the arrows, which focus it) shows the whole name beside it, only when it was cut.
 */
function PickerItem({
  instance,
  chosen,
  disabled,
  onSelect,
}: {
  instance: InstanceSummary;
  chosen: boolean;
  disabled: boolean;
  onSelect: () => void;
}) {
  const { t } = useTranslation();
  const nameRef = useRef<HTMLSpanElement>(null);
  return (
    <OverflowTooltip text={instance.name} of={nameRef} side="right">
      <DropdownMenu.Item
        disabled={disabled}
        onSelect={onSelect}
        className="flex cursor-pointer items-center gap-2.5 rounded-md px-2 py-1.5 outline-none data-[disabled]:cursor-default data-[disabled]:opacity-45 data-[highlighted]:bg-white/8"
      >
        <InstanceIcon icon={instance.icon} size={32} />
        <span className="min-w-0 flex-1">
          <span ref={nameRef} className="block truncate text-[13px] font-semibold text-bone-50">
            {instance.name}
          </span>
          <span className="block truncate text-[12px] text-ash-300">
            {loaderLine(instance, t(`loaders.${instance.loader}`))}
          </span>
        </span>
        {/* The chosen instance and the official mark are quiet: a choice is never a second gold. */}
        {instance.managed ? <Chip>{t("instances.managed")}</Chip> : null}
        {chosen ? (
          <Check size={16} className="shrink-0 text-bone-100" />
        ) : (
          <span aria-hidden className="size-4 shrink-0" />
        )}
      </DropdownMenu.Item>
    </OverflowTooltip>
  );
}

function InstancePicker({
  instances,
  selected,
  loading,
  lock,
  hint,
  onSelect,
}: {
  instances: InstanceSummary[];
  selected: InstanceSummary | undefined;
  /** Still loading the list (an empty list then reads "Kurulum seç", not "Yükleniyor"). */
  loading: boolean;
  /**
   * A launch is on its way (files prepared, the game opening): the bar stays on it, and the menu
   * says why the other rows are off (and how to free them while it prepares). Once the game is on
   * screen every row is free: another instance starts beside it (VER-SWITCH).
   */
  lock: "preparing" | "opening" | null;
  /** Background preparation of the selected instance, when there is something to show. */
  hint: PrepareHint | null;
  onSelect: (id: string) => void;
}) {
  const { t } = useTranslation();
  const navigate = useNavigate();
  // The library's order (official packs first), so both lists read the same way.
  const sort = useLibraryView((s) => s.sort);
  const ordered = useMemo(() => {
    const sorted = sortInstances(instances, sort);
    return [...sorted.filter((i) => i.managed), ...sorted.filter((i) => !i.managed)];
  }, [instances, sort]);
  // A long name is cut here: the tooltip shows all of it (only then). It sits on a wrapper, since
  // on the button itself its `data-state` would replace the menu's (the open look).
  const nameRef = useRef<HTMLSpanElement>(null);
  return (
    <DropdownMenu.Root>
      <OverflowTooltip text={selected?.name ?? ""} of={nameRef}>
        <span className="flex shrink-0">
          <DropdownMenu.Trigger asChild>
            <button
              type="button"
              aria-label={t("instances.pickerLabel")}
              className="group flex h-[52px] w-[clamp(200px,20vw,264px)] shrink-0 cursor-pointer items-center gap-2.5 rounded-[var(--radius-panel)] px-2 text-left transition-[background-color,transform,scale] duration-150 ease-out hover:bg-white/6 active:scale-[0.985] data-[state=open]:bg-white/8"
            >
              {selected ? (
                <InstanceIcon icon={selected.icon} size={36} />
              ) : (
                <span className="size-9" />
              )}
              <span className="min-w-0 flex-1">
                <span
                  ref={nameRef}
                  className="block truncate font-display text-[15px] font-semibold text-bone-50"
                >
                  {selected?.name ?? (loading ? t("common.loading") : t("instances.pickerLabel"))}
                </span>
                <PickerLine selected={selected} hint={hint} />
              </span>
              <CaretUpDown
                size={16}
                className="shrink-0 text-ash-400 transition-colors group-hover:text-bone-100"
              />
            </button>
          </DropdownMenu.Trigger>
        </span>
      </OverflowTooltip>
      <DropdownMenu.Portal>
        <DropdownMenu.Content
          onCloseAutoFocus={returnFocusAfterKeys}
          side="top"
          align="start"
          sideOffset={10}
          className="glass-strong pop-motion z-50 w-[300px] rounded-[var(--radius-panel)] p-1 shadow-[0_24px_60px_rgb(34_6_6/0.55)]"
        >
          {lock && ordered.length > 1 ? (
            <DropdownMenu.Label className="px-2 pt-1.5 pb-1 text-[12px] leading-snug text-ash-400">
              {t(lock === "preparing" ? "qol.picker.lockedPreparing" : "qol.picker.lockedOpening")}
            </DropdownMenu.Label>
          ) : null}
          {/* A long library scrolls here; "Yeni Kurulum" and "Kütüphaneyi Aç" below always stay in
              view (their 86 px and the menu's padding are kept free). */}
          <div className="max-h-[min(392px,calc(var(--radix-dropdown-menu-content-available-height)-100px))] overflow-y-auto">
            {ordered.map((i) => (
              <PickerItem
                key={i.id}
                instance={i}
                chosen={selected?.id === i.id}
                disabled={lock !== null && selected?.id !== i.id}
                onSelect={() => onSelect(i.id)}
              />
            ))}
          </div>
          {/* INST-ADD: adding an instance is a row of this list, shaped like the ones above (a tile,
              the name's type), where the list ends: the menu opens upwards, so it sits next to the
              picker. It was a quiet text action under a line, and the owner did not see it. Bone,
              never gold: the gold is OYNA's (§2). */}
          <DropdownMenu.Item
            onSelect={() => void navigate({ to: "/library", search: { create: true } })}
            className="flex cursor-pointer items-center gap-2.5 rounded-md px-2 py-1.5 outline-none data-[highlighted]:bg-white/8"
          >
            <span
              aria-hidden
              className="chamfer flex size-[32px] shrink-0 items-center justify-center bg-white/10 [--cut:7px]"
            >
              <Plus size={16} weight="bold" className="text-bone-100" />
            </span>
            <span className="min-w-0 flex-1 truncate text-[13px] font-semibold text-bone-50">
              {t("instances.create")}
            </span>
          </DropdownMenu.Item>
          <DropdownMenu.Separator className="my-1 h-px bg-white/8" />
          <DropdownMenu.Item
            onSelect={() => void navigate({ to: "/library" })}
            className="flex cursor-pointer items-center gap-2.5 rounded-md px-2.5 py-[7px] text-[13px] text-ash-300 outline-none data-[highlighted]:bg-white/8 data-[highlighted]:text-bone-50"
          >
            {/* The rail's Library mark: a folder would promise the files on disk ("Klasörü aç"). */}
            <SquaresFour size={16} /> {t("instances.openLibrary")}
          </DropdownMenu.Item>
        </DropdownMenu.Content>
      </DropdownMenu.Portal>
    </DropdownMenu.Root>
  );
}

/** In-place swap of the status line and "Devam et" (fades only under reduced motion). */
function swapIn(reduce: boolean) {
  return {
    initial: { opacity: 0, transform: reduce ? "none" : "translateY(4px)" },
    animate: {
      opacity: 1,
      transform: reduce ? "none" : "translateY(0px)",
      transition: { duration: 0.24, ease: easeOutExpo, delay: 0.04 },
    },
    exit: { opacity: 0, transition: { duration: 0.12, ease: easeOutExpo } },
  };
}

/**
 * "Oturum: 12 dk" while the game runs. It renders only when the shown text changes: every second
 * in the first minute ("45 sn"), then once a minute.
 */
function SessionTime({ since }: { since: number }) {
  const { t } = useTranslation();
  const [now, setNow] = useState(() => Date.now());
  useEffect(() => {
    const elapsed = now - since;
    const wait = elapsed < 60_000 ? 1000 - (elapsed % 1000) : 60_000 - (elapsed % 60_000);
    const timer = setTimeout(() => setNow(Date.now()), Math.max(50, wait));
    return () => clearTimeout(timer);
  }, [now, since]);
  return <>{t("play.session", { time: formatDuration((now - since) / 1000) })}</>;
}

/** "İlk açılış biraz sürebilir" after this long, on the first start with a version only. */
const FIRST_START_NOTE_MS = 20_000;

/**
 * Whether the first-start note is due: one timer for the time left, nothing ticks meanwhile (a
 * page that was away shows it at once when it comes back).
 */
function useFirstStartNote(phase: LaunchPhase): boolean {
  const since = phase.kind === "running" && !phase.shown && phase.firstStart ? phase.since : null;
  const [due, setDue] = useState<number | null>(null);
  useEffect(() => {
    if (since === null) return;
    const left = since + FIRST_START_NOTE_MS - Date.now();
    if (left <= 0) {
      setDue(since);
      return;
    }
    const timer = window.setTimeout(() => setDue(since), left);
    return () => window.clearTimeout(timer);
  }, [since]);
  return since !== null && due === since;
}

/**
 * While a launch prepares its files and while the game opens: the stage and its figures over the
 * bar, then "Oyun açılıyor". The bar steps back when the files are ready (a full bar that stays
 * reads as stuck); a first start that lasts says so where the bar was. The words stay in place.
 */
function LaunchStatus({ phase }: { phase: LaunchPhase }) {
  const { t } = useTranslation();
  const reduce = useReduceMotion();
  const note = useFirstStartNote(phase);
  const working = phase.kind === "working" ? phase : null;
  const label = working ? t(`play.stages.${working.stage}`) : t("playOpen.status");
  const filesLabel = (done: number) =>
    t("play.files", { done: formatCount(done), total: formatCount(working?.totalFiles ?? 0) });
  return (
    <div className="min-w-0" aria-live="polite">
      <div className="flex items-baseline justify-between gap-4 text-[12px]">
        {/* Stages follow each other in place; the opening line cross-fades in. */}
        <span className="grid min-w-0 *:[grid-area:1/1]">
          <AnimatePresence initial={false}>
            <motion.span
              key={working ? "stage" : "opening"}
              className="truncate font-medium text-bone-100"
              {...swapIn(reduce)}
            >
              {label}
            </motion.span>
          </AnimatePresence>
        </span>
        {working ? (
          // Fixed, right-aligned slots: the figures change every tick and come and go between
          // stages, so the line never slides sideways.
          <span className="flex shrink-0 gap-3 text-ash-300 tabular-nums *:text-right">
            {/* As wide as the count gets in this stage ("402 / 402 dosya"). */}
            <span style={{ minWidth: `${filesLabel(working.totalFiles).length}ch` }}>
              {working.totalFiles > 0 ? filesLabel(working.doneFiles) : null}
            </span>
            <span className="min-w-[10.5ch]">
              {working.bytesPerSec > 0 ? formatSpeed(working.bytesPerSec) : null}
            </span>
            <span className="min-w-[11ch]">
              {working.etaSecs ? t("play.eta", { time: formatDuration(working.etaSecs) }) : null}
            </span>
          </span>
        ) : null}
      </div>
      {/* The bar's row keeps its height: the note hangs from it, so the line above stays put.
          The bar leaves once it faded (its sheen would keep the page drawing frames). */}
      <div className="relative mt-2 h-1.5">
        <AnimatePresence initial={false}>
          {working ? (
            <motion.div
              key="bar"
              className="absolute inset-0"
              initial={{ opacity: 0 }}
              animate={{ opacity: 1, transition: { duration: 0.15, ease: easeOutExpo } }}
              exit={{ opacity: 0, transition: { duration: 0.32, ease: easeOutExpo } }}
            >
              <Progress value={working.percent} label={label} />
            </motion.div>
          ) : null}
        </AnimatePresence>
        <AnimatePresence initial={false}>
          {note ? (
            <motion.p
              key="first-start"
              className="absolute top-[-4px] left-0 text-[12px] leading-4 whitespace-nowrap text-ash-300"
              initial={{ opacity: 0 }}
              animate={{ opacity: 1, transition: { duration: 0.4, ease: easeOutExpo } }}
              exit={{ opacity: 0, transition: { duration: 0.12 } }}
            >
              {t("playOpen.firstStart")}
            </motion.p>
          ) : null}
        </AnimatePresence>
      </div>
    </div>
  );
}

/**
 * Who else is in game (PLAY-AGAIN): with another account selected, the accounts in game while this
 * one is not, so OYNA reads as one more game beside theirs. As the account menu shows it: the
 * face, the name (two or more: "2 hesap") over a green "Oyunda", after "Devam et" behind the bar's
 * divider, away from the switch (second looks: beside the switch it read as the switch's label;
 * one line lost its subject at 1024 px). The sentence with every name is read out and shows under
 * the pointer. Quiet: no dot, no glow, no hover.
 */
function othersWords(
  t: TFunction,
  names: readonly string[],
): { sentence: string; who: string } | null {
  const [first, second] = names;
  if (!first) return null;
  if (!second) return { sentence: t("playAgain.othersOne", { name: first }), who: first };
  const total = String(names.length);
  return {
    sentence:
      names.length === 2
        ? t("playAgain.othersTwo", { first, second })
        : `${t("playAgain.othersMany", { total })}: ${names.join(", ")}`,
    who: t("playAgain.othersCount", { total }),
  };
}

/**
 * The bar's quiet "who is in game" (PLAY-AGAIN): their faces, the name (or the count) over
 * "Oyunda". The names come under the pointer in the app's tooltip: always while the bar counts
 * them ("2 hesap"), a single name only when it is cut (repeating the words on screen is noise). In
 * a narrow bar (1024 px) the face and a name stay and the name is cut: a bare "Oyunda" beside OYNA
 * read as the selected account in game (fourth look), a name without its face as a world (fifth
 * look); "Devam et" keeps its world whole while this line gives (third look: two cut names side by
 * side read as one thing twice).
 */
function OthersInGame({
  sentence,
  who,
  many,
  faces,
}: {
  sentence: string;
  who: string;
  many: boolean;
  faces: readonly (FaceAccount & { id: string })[];
}) {
  const { t } = useTranslation();
  const whoRef = useRef<HTMLSpanElement>(null);
  // Measured when the pointer comes, as OverflowTooltip does; one tooltip either way, so the tree
  // stays when the count changes (design.md §5).
  const [cut, setCut] = useState(false);
  const body = (
    <span
      aria-hidden
      className="flex min-w-0 items-center gap-2.5"
      onPointerEnter={() => setCut(isCut(whoRef.current))}
    >
      {faces.length > 0 ? (
        <span className="flex shrink-0 -space-x-2">
          {faces.map((account) => (
            <AccountFace
              key={account.id}
              account={account}
              size={24}
              // An opaque letter plate: the faces overlap, and a see-through one showed the face
              // behind it (UI-POLISH, as the friends row in the title bar).
              className="bg-[color-mix(in_oklab,white_7%,var(--color-obsidian-900))] ring-2 ring-obsidian-950/80"
            />
          ))}
        </span>
      ) : null}
      <span className="min-w-0 leading-tight">
        <span ref={whoRef} className="block truncate text-[13px] text-ash-300">
          {who}
        </span>
        {/* One word that never breaks (round 4: "Oyund / a" when the bar was full). */}
        <span className="block whitespace-nowrap text-[12px] text-jade-400">
          {t("playAcct.inGame")}
        </span>
      </span>
    </span>
  );
  return (
    <>
      <span className="sr-only">{sentence}</span>
      <Tooltip content={sentence} disabled={!many && !cut}>
        {body}
      </Tooltip>
    </>
  );
}

function StatusArea({
  selected,
  phase,
  others,
}: {
  selected: InstanceSummary | undefined;
  /** The launch as the selected account sees it (idle while another account's game runs). */
  phase: LaunchPhase;
  /** The other accounts in game while this one is not (PLAY-AGAIN). */
  others: readonly string[];
}) {
  const { t } = useTranslation();
  const reduce = useReduceMotion();
  const autoJoin = usePrefs((s) => s.autoJoin);
  const setAutoJoin = usePrefs((s) => s.setAutoJoin);
  const othersText = othersWords(t, others);
  const { data: accounts } = useAccounts();
  const faces = others
    .map((name) => accounts?.find((account) => account.username === name))
    .filter((account) => account !== undefined)
    .slice(0, 3);
  // "Devam et" only while nothing runs (a click would start nothing otherwise).
  const target = useResumeTarget(selected);
  const resume = phase.kind === "idle" ? target : target === undefined ? undefined : null;

  // The launch's lines and the resting ones (last played, the session) cross-fade in one cell.
  const launch = phase.kind === "working" || isOpening(phase);
  return (
    <div className="grid min-w-0 flex-1 items-center *:[grid-area:1/1]">
      <AnimatePresence initial={false}>
        {launch ? (
          <motion.div key="launch" className="min-w-0" {...swapIn(reduce)}>
            <LaunchStatus phase={phase} />
          </motion.div>
        ) : (
          <motion.div
            key="rest"
            className="@container/bar flex min-w-0 items-center justify-between gap-6"
            {...swapIn(reduce)}
          >
            <div className="flex min-w-0 items-center gap-4">
              {/* "Devam et" and the last-played line share one cell and cross-fade in place. Beside
                  the quiet "who is in game" line it keeps its width (capped) and that line gives
                  instead: one cut name at most (third and fourth looks). */}
              <div
                className={cn(
                  "grid *:[grid-area:1/1]",
                  othersText
                    ? "max-w-[200px] shrink-0 @min-[600px]/bar:max-w-[300px]"
                    : "min-w-[120px] shrink",
                )}
              >
                <AnimatePresence initial={false}>
                  {selected && resume ? (
                    <motion.div key="resume" className="min-w-0" {...swapIn(reduce)}>
                      <ResumeButton instance={selected} target={resume} />
                    </motion.div>
                  ) : selected && resume === null ? (
                    <motion.div
                      key="status"
                      className="min-w-0 text-[12px] text-ash-300"
                      {...swapIn(reduce)}
                    >
                      <span className="block truncate tabular-nums">
                        {phase.kind === "running" ? (
                          <SessionTime since={phase.since} />
                        ) : selected.lastPlayedAt ? (
                          t("play.lastPlayed", { when: formatRelative(selected.lastPlayedAt) })
                        ) : // The session is recorded when the game closes: no "Henüz oynanmadı"
                        // while the first one starts.
                        phase.kind === "idle" ? (
                          t("play.neverPlayed")
                        ) : null}
                      </span>
                      {selected.playTimeSecs > 0 ? (
                        <span className="block truncate">
                          {t("play.playTime", { time: formatDuration(selected.playTimeSecs) })}
                        </span>
                      ) : null}
                    </motion.div>
                  ) : null}
                </AnimatePresence>
              </div>
              <AnimatePresence initial={false}>
                {othersText ? (
                  <motion.div
                    key="others"
                    className="flex max-w-[200px] min-w-0 shrink items-center border-l border-white/8 pl-4"
                    initial={{ opacity: 0 }}
                    animate={{ opacity: 1, transition: { duration: 0.24, ease: easeOutExpo } }}
                    exit={{ opacity: 0, transition: { duration: 0.12, ease: easeOutExpo } }}
                  >
                    <OthersInGame
                      sentence={othersText.sentence}
                      who={othersText.who}
                      many={others.length > 1}
                      faces={faces}
                    />
                  </motion.div>
                ) : null}
              </AnimatePresence>
            </div>
            <div className="flex shrink-0 items-center">
              {selected?.autoJoin ? (
                <AutoJoinSwitch
                  checked={autoJoin}
                  onCheckedChange={setAutoJoin}
                  address={selected.autoJoin}
                  instance={selected}
                />
              ) : null}
            </div>
          </motion.div>
        )}
      </AnimatePresence>
    </div>
  );
}

/**
 * "Doğrudan sunucuya bağlan" beside OYNA: a bone switch, so OYNA stays the bar's one gold, and its
 * words on one line (design.md §3; QA-TASTE). A narrow bar (1024 px) says it shorter and drops the
 * address (it is in the instance's settings), so "who is in game" keeps a whole name. While Studio
 * offers Projects' sub-servers (AUTOJOIN), the address line picks where the join goes after the
 * lobby's login ("play.projects.gg → SkyBlock"); the narrow bar keeps only "SkyBlock" ("Lobi").
 */
function AutoJoinSwitch({
  checked,
  onCheckedChange,
  address,
  instance,
}: {
  checked: boolean;
  onCheckedChange: (checked: boolean) => void;
  address: string;
  instance: InstanceSummary;
}) {
  const { t } = useTranslation();
  const id = useId();
  const { rows, current } = useRoute(instance);
  const words = (
    <>
      <span className="block text-[13px] font-medium text-bone-100 @max-[560px]/bar:hidden">
        {t("play.autoJoin")}
      </span>
      <span className="hidden text-[13px] font-medium text-bone-100 @max-[560px]/bar:block">
        {t("qaFix.bar.autoJoinShort")}
      </span>
    </>
  );
  return (
    <div className="flex shrink-0 items-center gap-3">
      <Switch
        id={id}
        checked={checked}
        onCheckedChange={onCheckedChange}
        label={t("play.autoJoin")}
        hideLabel
        tone="bone"
        describedBy={`${id}-address`}
      />
      {current ? (
        <div className="whitespace-nowrap select-none">
          <label htmlFor={id} className="block cursor-pointer">
            {words}
          </label>
          <RoutePicker
            id={`${id}-address`}
            instance={instance}
            rows={rows}
            current={current}
            on={checked}
          />
        </div>
      ) : (
        <label htmlFor={id} className="cursor-pointer whitespace-nowrap select-none">
          {words}
          {/* As wide as the route picker's line at most (QOL-209: a long address pushed the bar's
              middle under OYNA); the instance's settings show it whole. */}
          <span
            id={`${id}-address`}
            className="block max-w-[280px] truncate text-[12px] text-ash-400 @max-[560px]/bar:hidden"
          >
            {address}
          </span>
        </label>
      )}
    </div>
  );
}

/**
 * Bottom command bar: what to play, progress, and the OYNA button. The account is the title
 * bar's (SMALL10: it showed in three places, and only the title bar's chooses), and the bar is
 * that account's (PLAY-ACCT): while another account's game runs it shows this account's own
 * instance and OYNA, which asks before closing the other game.
 */
export function CommandBar() {
  const { t, i18n } = useTranslation();
  const { data: instances = [], isPending: instancesLoading } = useQuery({
    queryKey: ["instances"],
    queryFn: () => api.instances(),
  });
  const selectedId = usePrefs((s) => s.selectedInstanceId);
  const selectInstance = usePrefs((s) => s.selectInstance);
  const navigate = useNavigate();
  // Only what the bar shows: the rest of the launch store (crash, notes, screenshots) changes
  // without it.
  const { phase: ownPhase, instanceId: launchId } = useOwnLaunch();
  // Other accounts in game while this one is not: the quiet "X oyunda" (PLAY-AGAIN).
  const others = useOthersInGame();
  const play = useLaunch((s) => s.play);
  const cancel = useLaunch((s) => s.cancel);
  const reset = useLaunch((s) => s.reset);
  const queryClient = useQueryClient();
  // A launch on its way stays in view (one at a time). Once its game is on screen the player may
  // pick another instance and start it beside the game (VER-SWITCH; owner, 11 Nov 2026: several
  // games run at once, the next one may want another version).
  const onItsWay = inProgress(ownPhase);
  // The picker and the Ctrl+K palette show every instance icon at once on their first opening.
  useEffect(() => prewarmInstanceIcons(), []);
  // A new launch or game of this account (OYNA, the tray, a shortcut, one an earlier start left
  // running) takes the selection, so the bar shows it; the player may pick another one after.
  const follow = ownPhase.kind === "idle" || ownPhase.kind === "error" ? null : launchId;
  const followed = useRef<string | null>(null);
  useEffect(() => {
    if (follow && follow !== followed.current) selectInstance(follow);
    followed.current = follow;
  }, [follow, selectInstance]);

  const selected = useMemo(
    () =>
      (onItsWay ? instances.find((i) => i.id === launchId) : undefined) ??
      instances.find((i) => i.id === selectedId) ??
      instances[0],
    [instances, selectedId, onItsWay, launchId],
  );
  // What the bar shows: this account's launch or game when it is of the instance in view; another
  // instance picked while the game plays is ready to start beside it.
  const selectedAccount = useSelectedAccountId();
  const shownId = selected?.id ?? null;
  const phase = useLaunch((s) => barPhase(s, selectedAccount, shownId));
  // While a game is prepared or played the bar shows that one: its progress, its session.
  const busy = phase.kind === "working" || phase.kind === "launching" || phase.kind === "running";
  // The instance OYNA plays is the one the launcher prepares in the background; its hint gives
  // way to the launch's own progress.
  usePrepareSync(selected, !instancesLoading);
  // "Hızlı kaynak paketi yükleme" reaches the pack syncs that run while the page rests, and its
  // row's view for this instance is ready before Settings → Genel opens.
  useFastPackSync(selected?.id ?? null, !instancesLoading);
  // "Hesapları Oyun İçi Hesap Değiştiriciye Ekle" (SRV-ACC) reaches the launches likewise.
  useIasSyncPush();
  const prepareHint = usePrepare((s) => s.hint);
  const hint = !busy && prepareHint?.instanceId === selected?.id ? prepareHint : null;

  // A launch installs the instance and records when and how long it was played: once the game
  // starts and once the launch or the game ends, the bar, the library and "Devam et" read it
  // again instead of keeping "Henüz oynanmadı" until their next refresh, and the accounts their
  // "Son oynama" (the account in game says "az önce" beside its "Oyunda"). The launch itself, not
  // this account's view of it: another account's game ends too, and switching accounts is no end.
  const launchKind = useLaunch((s) => s.phase.kind);
  // One of several games ending changes no phase (PLAY-AGAIN): its end is read the same way.
  const gameCount = useLaunch((s) => s.games.length);
  const lastKind = useRef(launchKind);
  const lastCount = useRef(gameCount);
  useEffect(() => {
    const was = lastKind.current;
    const wasCount = lastCount.current;
    lastKind.current = launchKind;
    lastCount.current = gameCount;
    const ended = gameCount < wasCount;
    if (!ended) {
      if (was === launchKind || was === "idle") return;
      if (launchKind !== "running" && launchKind !== "idle") return;
    }
    for (const queryKey of [["instances"], ["instance"], ["resume"], ["accounts"]]) {
      void queryClient.invalidateQueries({ queryKey });
    }
  }, [launchKind, gameCount, queryClient]);

  const selectedLaunchId = selected?.id;
  // A new launch: the last one's error has been told, its toast goes (they stay a minute,
  // launch-toast.ts).
  const launching = phase.kind === "working" || phase.kind === "launching";
  useEffect(() => {
    if (launching) dismissLaunchErrors();
  }, [launching]);
  // When the last connection-dropped error was told (NET-HEAL).
  const lastDrop = useRef<number | null>(null);
  // The last server out of reach or launch without internet told, and when (NET-OFFLINE).
  const lastOut = useRef<ToldError | null>(null);
  useEffect(() => {
    if (phase.kind !== "error") return;
    const action = launchErrorAction(phase.code);
    // The connection dropped again soon after the last time: "Devam Et" would fail the same way (a
    // server that is filtered, a line that keeps breaking), so the troubleshooter is offered.
    const dropAgain = action === "continue" && droppedAgain(Date.now(), lastDrop.current);
    if (action === "continue") lastDrop.current = Date.now();
    // The same server still out of reach, or still no internet, soon after: the toast says more
    // than the last one and offers the troubleshooter (NET-OFFLINE: a player pressed OYNA 19 times
    // and saw the same toast).
    const outAgain = outOfReachAgain(phase.code, Date.now(), lastOut.current);
    if (phase.code === SERVICE_UNREACHABLE || phase.code === NO_INTERNET) {
      lastOut.current = { code: phase.code, at: Date.now() };
    }
    if (phase.code === WORLD_OPEN) {
      // The world is open in the player's other game (PLAY-AGAIN): nothing to copy or to fix.
      toast(phase.message, { id: "launch-world-open" });
    } else if (action === "signIn") {
      // The session expired or its secrets are gone: only a new sign-in of that account helps
      // (the troubleshooter checks no account). The message already says so. A launch names its
      // account only when asked to; else it played with the selected one.
      const launch = useLaunch.getState();
      const account = launch.account?.id ?? launch.selected ?? null;
      const name = queryClient
        .getQueryData<AccountSummary[]>(ACCOUNTS_KEY)
        ?.find((a) => a.id === account)?.username;
      // Once that account is signed in again, the launch that stopped starts by itself.
      const again = lastPlay();
      // Its own line: the backend's ends with what the button says ("... yeniden giriş yap.").
      toast.error(name ? t("telemFix.signedOut", { name }) : t("qol.launch.signedOut"), {
        ...launchToastOptions("launch-sign-in"),
        action: {
          label: t("accounts.center.relogin"),
          onClick: () => {
            if (again && account) holdPlay(again, { kind: "signIn", account }, resumePlay);
            useAccountsUi.getState().openLogin(account);
          },
        },
      });
    } else if (action === "addAccount") {
      // A launch from elsewhere (OYNA itself asks for an account first, TELEM-FIX). The backend's
      // line points to Ayarlar > Hesaplar; the button opens it, and the launch starts once an
      // account is there. Nothing failed, a step is missing: the neutral info mark.
      const again = lastPlay();
      toast.info(t("qol.launch.noAccount"), {
        ...launchToastOptions("launch-no-account"),
        action: {
          label: t("accounts.add"),
          onClick: () => {
            if (again) holdPlay(again, { kind: "account" }, resumePlay);
            useAccountsUi.getState().openCenter({ focus: "add" });
          },
        },
      });
    } else if (action === "makeSpace") {
      // The disk cannot hold the download: nothing was fetched yet (or the half-done file went).
      // The toast offers what helps on this computer (DISK-ROOM): the cleanup, moving the data
      // folder to a disk with room, or Windows' storage settings; OYNA tries again after.
      // It waits a moment for the launcher's advice: a launch started meanwhile has it never come.
      const still = launchErrorTurn();
      void showRoomToast(phase.message, phase.details, "launch-disk", () =>
        still() ? launchToastOptions("launch-disk") : null,
      );
    } else if (action === "continue" && !dropAgain) {
      // The connection dropped on the way while the internet was there (NET-HEAL): what came is
      // kept, so the button starts the same launch again and it goes on from there. The line
      // drops its closing "Tekrar deneyin.": the button says it.
      const again = lastPlay();
      toast.error(helpToastLine(phase.message), {
        ...launchToastOptions("launch-dropped"),
        action: again
          ? { label: t("netHeal.continue"), onClick: () => resumePlay(again) }
          : undefined,
      });
    } else if (action === "moveData") {
      // The data folder's path has letters Java cannot read on this computer (CRASH-DIAG): the
      // button opens Settings → Veri ve Depolama's move with a place of English letters picked. A
      // folder that cannot move from here (pinned) gets the message alone.
      const message = phase.message;
      // It waits for the suggestion: a launch started meanwhile has it never come.
      const still = launchErrorTurn();
      void api.data.moveSuggestion().then((picked) => {
        if (!still()) return;
        toast.error(message, {
          ...launchToastOptions("launch-path-letters"),
          action: picked
            ? {
                label: t("dataSettings.moveDialog.title"),
                onClick: () => {
                  useDataMove.getState().request(picked);
                  void navigate({ to: "/settings", search: { section: "data" } });
                },
              }
            : undefined,
        });
      });
    } else if (action === "pickVersion") {
      // The instance's Minecraft version, or its mod loader for that version, is not to be had
      // (VER-MISS): the button opens the instance's version list. Another installer's version
      // (CUSTOM-VER) has no list; its message says what to do.
      const instanceId = launchId ?? selectedLaunchId ?? null;
      const custom = queryClient
        .getQueryData<InstanceSummary[]>(["instances"])
        ?.find((i) => i.id === instanceId)?.customVersion;
      toast.error(phase.message, {
        ...launchToastOptions("launch-version"),
        action:
          instanceId && !custom
            ? {
                label: t("modCenter.version.change"),
                onClick: () =>
                  void navigate({
                    to: "/library/$instanceId",
                    params: { instanceId },
                    search: { versions: "pick" },
                  }),
              }
            : undefined,
      });
    } else if (action === "retry" && !outAgain) {
      // A server the launch needed is out of reach while the internet works (NET-OFFLINE): often
      // for a moment, so the button starts the same launch again. The line drops its closing
      // "Tekrar deneyin.": the button says it.
      const again = lastPlay();
      toast.error(helpToastLine(phase.message), {
        ...launchToastOptions("launch-retry"),
        action: again ? { label: t("common.retry"), onClick: () => resumePlay(again) } : undefined,
      });
    } else if (helpsWithLaunchError(phase.code) || dropAgain || outAgain) {
      // "Sorunu bul" (HELP1): the troubleshooter checks at once, so its answers are there when the
      // player taps; its panel keeps this error's details for "Ayrıntıları kopyala". A connection
      // that dropped again soon comes here too (NET-HEAL), and so does a server still out of reach
      // or a launch still without internet, with a line that says more (NET-OFFLINE).
      useHelp.getState().launchFailed(launchId ?? selectedLaunchId ?? null, {
        code: phase.code,
        message: phase.message,
        details: phase.details,
      });
      // The line without its "Tekrar deneyin.": the toast's button is "Sorunu bul".
      const line = outAgain
        ? againLine(phase.code, phase.message, {
            serverAgain: t("netOffline.serverAgain"),
            offlineAgain: t("netOffline.offlineAgain"),
          })
        : helpToastLine(phase.message);
      toast.error(line, {
        ...launchToastOptions("launch-help"),
        action: { label: t("help.find"), onClick: openHelp },
      });
    } else {
      toast.error(phase.message, {
        ...launchToastOptions("launch-error"),
        action: {
          label: t("common.copyDetails"),
          onClick: () => void copyDetails(phase.details),
        },
      });
    }
    reset();
  }, [phase, reset, t, navigate, launchId, selectedLaunchId, queryClient]);

  const state: PlayState = (() => {
    switch (phase.kind) {
      case "working":
        return { kind: "working", percent: phase.percent, label: t(`play.stages.${phase.stage}`) };
      // From the files being ready until the game's own window is on screen: "Açılıyor".
      case "launching":
        return { kind: "opening", label: t("playOpen.opening") };
      case "running":
        return phase.shown
          ? { kind: "running" }
          : { kind: "opening", label: t("playOpen.opening") };
      default:
        // "Güncelle" only for an installed game whose version or loader changed; a first
        // install is still "Oyna" (it downloads, then plays), as the welcome flow promises.
        return selected?.state === "needsUpdate" ? { kind: "update" } : { kind: "ready" };
    }
  })();

  const reachPlay = () => {
    if (selected && (state.kind === "ready" || state.kind === "update")) {
      prepareApi.ahead(selected.id);
    }
  };

  return (
    <footer className="glass-strong relative z-20 flex h-commandbar shrink-0 items-center gap-4 border-x-0 border-b-0 pr-4 pl-3">
      <InstancePicker
        instances={instances}
        selected={selected}
        loading={instancesLoading}
        lock={ownPhase.kind === "working" ? "preparing" : onItsWay ? "opening" : null}
        hint={hint}
        onSelect={selectInstance}
      />
      <div className={cn("flex min-w-0 flex-1 items-center border-l border-white/8 pl-4")}>
        <StatusArea selected={selected} phase={phase} others={others} />
      </div>
      {/* biome-ignore lint/a11y/noStaticElementInteractions: OYNA is the control; reaching it only starts the launch's first checks */}
      <div className="contents" onPointerEnter={reachPlay} onFocus={reachPlay}>
        <PlayButton
          state={state}
          // "Oyunda" takes a press: one more game, after the owner's question (PLAY-AGAIN).
          runningPressable={state.kind === "running"}
          onPlay={() => {
            if (selected) void play(selected.id);
            // Nothing to play: the offer "Hiç kurulum yok" with "Kur ve oyna" and "Yeni kurulum"
            // (LIB1). Never an error.
            else if (!instancesLoading) useOfficialOffer.getState().show({ kind: "play" });
          }}
          onCancel={() => void cancel()}
          // Ctrl+Enter presses it (app-shell.tsx), only when a press starts a game.
          keyShortcuts={ariaKeyShortcuts("play", detectOs())}
          labels={{
            play: t("play.play"),
            update: t("play.update"),
            cancel: t("play.cancel"),
            running: t("play.running"),
            runningAction: t("playAgain.runningAria"),
            runningHover: t("playAgain.runningHover"),
            percentFirst: i18n.language !== "en",
          }}
        />
      </div>
    </footer>
  );
}
