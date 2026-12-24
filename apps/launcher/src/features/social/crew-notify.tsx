// "Ekip bildirimleri": what the player hears of their crew. Where the service keeps the crew's
// settings (`teamFeatures: mute`), "Sessize al" silences every crew notification for an hour, eight
// hours, until the next morning or until "Sesi aç", and "Ekip çağrıları" is the same on all the
// player's devices; with an older service this computer's switch decides calls, as before. "Ekip
// arkadaşların Projects'e girince" stays this computer's (and the settings backup's). A muted
// crew's calls still show on the crew page and the Home line, ready to answer; do-not-disturb
// silences all of it too. The crew page's bell (struck through while muted), the crew's menu and
// Settings → Arkadaşlar → Bildirimler show them. With several crews (TEAM4) each crew is muted on
// its own (its bell, its menu), and Settings mutes all of them at once ("Hepsini sessize al"); a
// crew's bell then says so too, with "Sesi aç" for all.
import { Bell, BellSlash, CaretDown } from "@phosphor-icons/react";
import {
  Button,
  easeOutExpo,
  IconButton,
  Menu,
  type MenuItem,
  Switch,
  swallowDismissClick,
} from "@pl/ui";
import type { TFunction } from "i18next";
import { AnimatePresence, motion } from "motion/react";
import { Popover } from "radix-ui";
import { useEffect, useState } from "react";
import { useTranslation } from "react-i18next";
import { useCalm } from "@/features/accounts/calm";
import { announce } from "@/features/accounts/use-accounts";
import { Group, Row } from "@/features/settings/row";
import { api } from "@/lib/api";
import type { CrewMute, CrewNotifications } from "@/lib/api/social-types";
import { dateTimeFormat } from "@/lib/format";
import i18n from "@/lib/i18n";
import { attempt } from "./actions";
import { pop, rise, swap, useSocialMotion } from "./motion";
import {
  MUTE_PRESETS,
  type MutePreset,
  mutedNow,
  muteEndDay,
  muteUntilFor,
  timeDative,
} from "./mute";
import { useSocialPrefs, useSocialUi } from "./store";
import { useCallClock } from "./use-call-clock";

/**
 * The crew's settings where the service keeps them and whether the crew is muted now. With several
 * crews, `crew` names the one whose own mute counts (`target`: what "Sessize al" changes); without
 * it the settings are every crew's at once.
 */
export function useCrewMute(crew?: string) {
  const settings = useSocialUi((s) => (s.view.crew.mute ? s.view.crewNotifications : undefined));
  const multi = useSocialUi((s) => s.view.crew.multi);
  const own = useSocialUi((s) =>
    crew && s.view.crew.multi ? s.view.crews.find((c) => c.id === crew)?.mute : undefined,
  );
  // Moves at a timed mute's end (use-call-clock.ts), so "Sessizde" goes by itself.
  const now = useCallClock((s) => s.now);
  const target = multi && crew ? crew : undefined;
  return {
    settings,
    own,
    target,
    /** Several crews and no crew named: the controls are every crew's at once. */
    all: multi && !crew,
    muted: target ? mutedNow(own, now) : mutedNow(settings, now),
    allMuted: mutedNow(settings, now),
    now,
  };
}

/** "14:30'a kadar", "yarın 08:00'e kadar", "23 Ekim 14:30'a kadar". */
export function untilText(t: TFunction, untilMs: number, nowMs: number): string {
  const end = new Date(untilMs);
  const time = dateTimeFormat({ hour: "2-digit", minute: "2-digit" }).format(end);
  const ending = timeDative(end.getHours(), end.getMinutes());
  switch (muteEndDay(untilMs, nowMs)) {
    case "today":
      return t("teams.mute.untilToday", { time, ending });
    case "tomorrow":
      return t("teams.mute.untilTomorrow", { time, ending });
    case "later":
      return t("teams.mute.untilLater", {
        time,
        ending,
        date: dateTimeFormat({ day: "numeric", month: "long" }).format(end),
      });
  }
}

/** "Sessizde · 14:30'a kadar" ("Sessizde" until unmuted); null while not muted. */
export function muteState(
  t: TFunction,
  settings: Pick<CrewNotifications, "muted" | "muteUntil"> | undefined,
  nowMs: number,
  muted = t("teams.mute.muted"),
): string | null {
  if (!settings || !mutedNow(settings, nowMs)) return null;
  return settings.muteUntil === null
    ? muted
    : `${muted} · ${untilText(t, settings.muteUntil * 1000, nowMs)}`;
}

/** The mute `crew` has on its own (several crews), else every crew's settings. */
function muteNow(crew?: string): CrewMute | CrewNotifications | undefined {
  const { view } = useSocialUi.getState();
  return crew ? view.crews.find((c) => c.id === crew)?.mute : view.crewNotifications;
}

/** "Sessize al" for a while: one crew (several crews), else every crew (said to screen readers
 * once it is so). */
export async function muteCrew(preset: MutePreset, crew?: string): Promise<void> {
  const until = muteUntilFor(preset, Date.now());
  const change = until === null ? { muted: true } : { muted: true, muteUntil: until };
  const done = await attempt(() =>
    crew ? api.social.setCrewMute(crew, change) : api.social.setCrewNotifications(change),
  );
  if (done === undefined) return;
  const state = muteState(i18n.t, muteNow(crew), Date.now());
  announce(state ?? i18n.t("teams.mute.muted"));
}

/** "Sesi aç": one crew (several crews), else every crew. */
export async function unmuteCrew(crew?: string): Promise<void> {
  const done = await attempt(() =>
    crew
      ? api.social.setCrewMute(crew, { muted: false })
      : api.social.setCrewNotifications({ muted: false }),
  );
  if (done !== undefined) announce(i18n.t("teams.mute.unmuted"));
}

/** "1 saat", "8 saat", "Yarın sabaha kadar", "Ben açana kadar" (a menu, or a submenu). */
export function muteItems(t: TFunction, crew?: string): MenuItem[] {
  return MUTE_PRESETS.map((preset) => ({
    label: t(`teams.mute.presets.${preset}`),
    onSelect: () => void muteCrew(preset, crew),
  }));
}

/** A bell, struck through while the crew is muted; one turns into the other. */
export function MuteBell({ muted, size }: { muted: boolean; size: number }) {
  const { reduce } = useSocialMotion();
  return (
    <span className="relative flex">
      <AnimatePresence mode="popLayout" initial={false}>
        <motion.span key={muted ? "muted" : "on"} className="flex" {...pop(reduce, 0.18)}>
          {muted ? <BellSlash size={size} /> : <Bell size={size} />}
        </motion.span>
      </AnimatePresence>
    </span>
  );
}

/** "Sessize al" (how long, in a menu; "Hepsini sessize al" for every crew of several) or, while
 * muted, "Sesi aç". */
function MuteControl({ muted, crew, all }: { muted: boolean; crew?: string; all?: boolean }) {
  const { t } = useTranslation();
  const { reduce } = useSocialMotion();
  const [busy, setBusy] = useState(false);
  const unmute = async () => {
    setBusy(true);
    await unmuteCrew(crew);
    setBusy(false);
  };
  return (
    <span className="relative flex shrink-0">
      <AnimatePresence mode="popLayout" initial={false}>
        {muted ? (
          <motion.span key="unmute" className="flex" {...swap(reduce, 0.18)}>
            <Button
              size="sm"
              variant="secondary"
              icon={<Bell size={15} />}
              disabled={busy}
              onClick={() => void unmute()}
            >
              {t("teams.mute.undo")}
            </Button>
          </motion.span>
        ) : (
          <motion.span key="mute" className="flex" {...swap(reduce, 0.18)}>
            <Menu
              items={muteItems(t, crew)}
              trigger={
                <Button
                  size="sm"
                  variant="secondary"
                  icon={<BellSlash size={15} />}
                  iconRight={<CaretDown size={12} weight="bold" className="text-ash-300" />}
                >
                  {all ? t("crews.mute.all") : t("teams.mute.action")}
                </Button>
              }
            />
          </motion.span>
        )}
      </AnimatePresence>
    </span>
  );
}

/** One notification: its switch beside its words in the bell's panel, a row of the page in Settings. */
function NotifySwitch({
  row,
  label,
  checked,
  onChange,
}: {
  row: boolean;
  label: string;
  checked: boolean;
  onChange: (on: boolean) => void;
}) {
  if (!row) return <Switch checked={checked} onCheckedChange={onChange} label={label} />;
  return (
    <Row title={label}>
      <Switch checked={checked} onCheckedChange={onChange} label={label} hideLabel />
    </Row>
  );
}

/** The crew's own switches: crew calls (the service's where it keeps them) and crewmates joining
 * Projects (this computer's). `rows`: as Settings' rows. */
export function CrewNotifySwitches({ rows = false }: { rows?: boolean }) {
  const { t } = useTranslation();
  const localCalls = useSocialPrefs((s) => s.notifyCrewCalls);
  const projects = useSocialPrefs((s) => s.notifyCrewProjects);
  const offersCalls = useSocialUi((s) => s.view.crew.calls);
  // Crew chat only counts unread unless this is on (CHAT1).
  const chat = useSocialUi((s) => s.view.chat !== undefined);
  const crewChat = useSocialPrefs((s) => s.notifyCrewChat);
  // Join requests and plan reminders (TEAM5), where the service has them.
  const offersRequests = useSocialUi((s) => s.view.crew.requests);
  const offersPlans = useSocialUi((s) => s.view.crew.plans);
  const joinRequests = useSocialPrefs((s) => s.notifyJoinRequests);
  const planReminders = useSocialPrefs((s) => s.notifyPlans);
  const set = useSocialPrefs((s) => s.set);
  const { settings } = useCrewMute();
  // The switch moves at once; the service's answer (or its failure) settles it.
  const [pending, setPending] = useState<boolean | null>(null);
  const kept = settings?.calls;
  useEffect(() => {
    if (pending !== null && kept === pending) setPending(null);
  }, [pending, kept]);
  const calls = kept === undefined ? localCalls : (pending ?? kept);
  const setCalls = async (on: boolean) => {
    if (kept === undefined) {
      set("notifyCrewCalls", on);
      return;
    }
    setPending(on);
    const done = await attempt(() => api.social.setCrewNotifications({ calls: on }));
    if (done === undefined) setPending(null);
  };
  return (
    <div className={rows ? undefined : "space-y-3.5"}>
      {offersCalls ? (
        <NotifySwitch
          row={rows}
          checked={calls}
          onChange={(on) => void setCalls(on)}
          label={t("teams.notify.calls")}
        />
      ) : null}
      <NotifySwitch
        row={rows}
        checked={projects}
        onChange={(on) => set("notifyCrewProjects", on)}
        label={t("teams.notify.projects")}
      />
      {chat ? (
        <NotifySwitch
          row={rows}
          checked={crewChat}
          onChange={(on) => set("notifyCrewChat", on)}
          label={t("chat.settings.crewChat")}
        />
      ) : null}
      {offersRequests ? (
        <NotifySwitch
          row={rows}
          checked={joinRequests}
          onChange={(on) => set("notifyJoinRequests", on)}
          label={t("crewWave2.notify.requests")}
        />
      ) : null}
      {offersPlans ? (
        <NotifySwitch
          row={rows}
          checked={planReminders}
          onChange={(on) => set("notifyPlans", on)}
          label={t("crewWave2.notify.plans")}
        />
      ) : null}
    </div>
  );
}

/** Every crew muted at once, said on one crew's bell panel, with "Sesi aç" for all of them. */
function AllMutedLine({ state }: { state: string | null }) {
  const { t } = useTranslation();
  const { reduce } = useSocialMotion();
  const [busy, setBusy] = useState(false);
  const unmute = async () => {
    setBusy(true);
    await unmuteCrew();
    setBusy(false);
  };
  return (
    <AnimatePresence initial={false}>
      {state ? (
        <motion.div
          key="all"
          className="mt-2 flex items-center gap-2 rounded-md bg-white/[0.04] py-1 pr-1 pl-2.5 text-[12.5px] text-ash-300"
          {...rise(reduce, 4, 0.22)}
        >
          <BellSlash size={13} aria-hidden className="shrink-0" />
          <span className="min-w-0 flex-1 truncate">{state}</span>
          <Button size="sm" variant="ghost" disabled={busy} onClick={() => void unmute()}>
            {t("teams.mute.undo")}
          </Button>
        </motion.div>
      ) : null}
    </AnimatePresence>
  );
}

/**
 * "Ekip bildirimleri" with "Sessize al" beside it (where the service keeps the crew's settings),
 * what is muted until when, and the switches. The bell's panel and Settings show the same; with
 * several crews the bell's panel is its crew's (`crew`) and Settings' (`rows`: a group of the page,
 * a row for each switch) is every crew's.
 */
function CrewNotifyGroup({ crew, rows = false }: { crew?: string; rows?: boolean }) {
  const { t } = useTranslation();
  const { reduce } = useSocialMotion();
  const { settings, own, target, all, muted, now } = useCrewMute(crew);
  const state = target
    ? muteState(t, own, now)
    : muteState(t, settings, now, all ? t("crews.mute.allMuted") : undefined);
  const mute =
    target || settings ? <MuteControl muted={muted} crew={target} all={all} /> : undefined;
  const body = (
    <>
      <AnimatePresence initial={false}>
        {state ? (
          <motion.p
            key="muted"
            className="mt-1 flex items-center gap-1.5 text-[12.5px] text-ash-300"
            {...rise(reduce, 4, 0.22)}
          >
            <BellSlash size={13} aria-hidden className="shrink-0" />
            <span className="min-w-0 truncate">{state}</span>
          </motion.p>
        ) : null}
      </AnimatePresence>
      {target ? (
        <AllMutedLine state={muteState(t, settings, now, t("crews.mute.allMuted"))} />
      ) : null}
      <div className={rows ? undefined : "mt-3.5"}>
        <CrewNotifySwitches rows={rows} />
      </div>
    </>
  );
  if (rows) {
    return (
      <Group title={t("teams.notify.title")} setting="crew-alerts" action={mute}>
        {body}
      </Group>
    );
  }
  return (
    <div>
      <div className="flex min-h-8 items-center gap-3">
        <p className="min-w-0 flex-1 font-display text-[15px] font-semibold text-bone-50">
          {t("teams.notify.title")}
        </p>
        {mute}
      </div>
      {body}
    </div>
  );
}

/** Settings' "Ekip Bildirimleri": every crew's at once. */
export function CrewNotifySettings() {
  return <CrewNotifyGroup rows />;
}

/** The bell in the crew page's header: struck through while muted, its name says until when.
 * With several crews it is the crew's on screen (`crew`). */
export function CrewNotifyButton({ crew }: { crew?: string }) {
  const { t } = useTranslation();
  const calm = useCalm();
  const [open, setOpen] = useState(false);
  const { settings, own, target, muted, allMuted, now } = useCrewMute(crew);
  const state = target
    ? (muteState(t, own, now) ?? muteState(t, settings, now, t("crews.mute.allMuted")))
    : muteState(t, settings, now);
  const title = t("teams.notify.title");
  return (
    <Popover.Root open={open} onOpenChange={setOpen}>
      <Popover.Trigger asChild>
        <IconButton
          label={state ? `${title}: ${state}` : title}
          icon={<MuteBell muted={muted || (Boolean(target) && allMuted)} size={19} />}
        />
      </Popover.Trigger>
      <AnimatePresence>
        {open ? (
          <Popover.Portal forceMount>
            <Popover.Content
              onPointerDownOutside={swallowDismissClick}
              forceMount
              asChild
              side="bottom"
              align="end"
              sideOffset={6}
              collisionPadding={12}
              aria-label={title}
            >
              <motion.div
                className="z-50 w-[320px] rounded-[var(--radius-panel)] border border-white/8 bg-obsidian-900/96 p-4 shadow-[inset_0_1px_0_rgb(255_255_255/0.06),0_24px_60px_rgb(34_6_6/0.55)] backdrop-blur-xl outline-none [html[data-perf=on]_&]:backdrop-blur-none"
                style={{ transformOrigin: "var(--radix-popover-content-transform-origin)" }}
                initial={calm({ opacity: 0, scale: 0.96, y: -4 })}
                animate={calm({
                  opacity: 1,
                  scale: 1,
                  y: 0,
                  transition: { duration: 0.18, ease: easeOutExpo },
                })}
                exit={calm({ opacity: 0, scale: 0.98, transition: { duration: 0.12 } })}
              >
                <CrewNotifyGroup crew={crew} />
              </motion.div>
            </Popover.Content>
          </Popover.Portal>
        ) : null}
      </AnimatePresence>
    </Popover.Root>
  );
}
