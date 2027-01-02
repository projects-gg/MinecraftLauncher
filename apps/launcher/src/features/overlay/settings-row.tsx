import { ARM_MS, cn, focusPanel, Kbd, SwapLabel, Switch, toast, usePressGuard } from "@pl/ui";
import { useQuery } from "@tanstack/react-query";
import { type MouseEvent, type ReactNode, useEffect, useRef } from "react";
import { useTranslation } from "react-i18next";
import { hasOfficial, officialStatusQuery } from "@/features/library/official";
import { useInstallOfficial } from "@/features/library/official-ui";
import { usePlayInstance } from "@/features/settings/graphics-section";
import { Row } from "@/features/settings/row";
import { settingId } from "@/features/settings/setting-rows";
import { useSocialUi } from "@/features/social/store";
import { api, type InstanceSummary } from "@/lib/api";
import { usePrefs } from "@/stores/prefs";
import { overlayApi } from "./api";
import {
  modRows,
  OVERLAY_LINES,
  type OverlayLineKind,
  overlayHome,
  tweakRow,
  versionRange,
} from "./line";
import type { TweakKey } from "./tweaks";

/** Before the instance list is read. */
const NO_INSTANCES: InstanceSummary[] = [];

/**
 * The overlay's and the emoji picker's default keys (key bindings of the game's Controls, under
 * "Projects"; the owner, 26 Oct: the picker's is F9). The player may bind others there, which the
 * launcher cannot see, so the lines name them as the defaults they are.
 */
const OVERLAY_KEY = "F7";
const EMOJI_KEY = "F9";

/** Where the key cap goes in the sentence that names the shortcut. */
const KEY_SLOT = "@@key@@";

/**
 * The longest install name a line shows in full. The lines never wrap (a second line would make
 * the cell taller for every line); with two names this long the widest, in English, is about
 * 570 px, inside the ~610 px the row's words have at the launcher's narrowest window.
 */
const NAME_MAX = 16;

/** A long install name in a line: cut so the words around it stay ("Arkadaşlarla Sur… kurulumuna geç"). */
function shortName(name: string): string {
  return name.length > NAME_MAX ? `${name.slice(0, NAME_MAX - 1).trimEnd()}…` : name;
}

/**
 * Marks the settings row while the pointer is on a line that carries an action: Chromium hands a
 * label's :hover to the switch it names, and the switch would lift as if a click there flipped it
 * (`hovered:` in `@pl/ui` styles.css leaves a marked row out).
 */
function markRow(from: Element | null, on: boolean) {
  from?.closest(".switch-row")?.toggleAttribute("data-action-hover", on);
}

/**
 * Settings → Genel "Oyun içi katman" (OVL2, on by default): the overlay's mod, which the launcher
 * ships and puts in every Fabric instance on a version it supports (OVL-B), and a bridge to it at
 * each game start. Its one place: no mod list shows the mod.
 */
export function OverlayRow() {
  return <ModSwitchRow which="overlay" />;
}

/**
 * Settings → Genel "Sohbette emoji seçici" (CHAT-EMOJI, on by default), right under the overlay's
 * switch: the chat screen's emoji button, which lives in the same mod. The mod goes into an
 * install for it too; with the overlay off it runs the picker alone, which needs no launcher
 * during the game, so "Kapansın" is no blocker here. Where the mod cannot go its switch is held
 * off with the overlay's (`modRows`); the overlay's line says why (and its action fixes both), so
 * this line keeps its sentence, unless that line speaks of "Kapansın".
 */
export function EmojiRow() {
  return <ModSwitchRow which="emoji" />;
}

/**
 * Settings → Genel, "Sunucu Pencereleri" → "İlk Yazı Kutusu Seçilsin" (DIALOG-FOCUS, on by default):
 * the first of the mod's client tweaks. A server window with a text box opens with its first box
 * ready to type in. Not under "Oyun İçi Katman": a player with the panel off keeps it.
 */
export function DialogFocusRow() {
  return <TweakSwitchRow tweak="dialogFocus" />;
}

/**
 * Settings → Genel, "Sunucu Pencereleri" → "Şifreler Gizlensin" (TIP-EYE, on by default): a server
 * window's text box under a text that asks for a password shows dots,
 * with an eye beside it that shows what was typed.
 */
export function PasswordEyeRow() {
  return <TweakSwitchRow tweak="passwordEye" />;
}

/**
 * Settings → Genel "İpuçları Ekrana Sığsın" (TIP-EYE, on by default), with the in-game features: a
 * tooltip that would run off the top of the screen (Minecraft 26.2+, with room below) stays
 * readable on it.
 */
export function TooltipFitRow() {
  return <TweakSwitchRow tweak="tooltipFit" />;
}

/**
 * Settings → Genel, "Sunucu Pencereleri" → "Fare Tekerleği Çalışsın" (DIALOG-WHEEL, on by default):
 * in a server window whose list scrolls with arrows (ProLib's
 * dialog menus mark them), a wheel notch does what one click on the arrow does.
 */
export function DialogWheelRow() {
  return <TweakSwitchRow tweak="dialogWheel" />;
}

/**
 * Settings → Genel "Ekip Pelerinleri Görünsün" (CREW-CAPE, on by default): the crews' capes on players in
 * the player's own game. Shown while the friends service offers them; a running game follows at once.
 */
export function CrewCapesRow() {
  const { t } = useTranslation();
  const offered = useSocialUi((s) => s.view.crew.capes === true);
  const on = usePrefs((s) => s.crewCapes);
  const set = usePrefs((s) => s.set);
  if (!offered) return null;
  return (
    <Row title={t("crewCape.setting")} setting="crew-capes">
      <Switch
        checked={on}
        onCheckedChange={(value) => set("crewCapes", value)}
        label={t("crewCape.setting")}
        hideLabel
      />
    </Row>
  );
}

/**
 * A client tweak's switch (`tweak`): the mod's jar carries it and it needs no launcher during the
 * game, so it follows the picker's rule (`tweakRow`): held off and dimmed where the mod cannot go,
 * the player's choice kept; the overlay's or the picker's line above says why. Its name says what
 * it does, so it has no line of its own. A game that runs keeps the tweaks it started with; the
 * switch counts from the next start.
 */
function TweakSwitchRow({ tweak }: { tweak: TweakKey }) {
  const { t } = useTranslation();
  const on = usePrefs((s) => s[tweak]);
  const set = usePrefs((s) => s.set);
  // The overlay's rows ask the same (one request each, shared).
  const { data: instances } = useQuery({
    queryKey: ["instances"],
    queryFn: () => api.instances(),
  });
  const { data: official } = useQuery(officialStatusQuery);
  const { data: overlay } = useQuery({
    queryKey: ["overlay-state"],
    queryFn: () => overlayApi.state(),
  });
  const { instance: play, busy } = usePlayInstance(instances ?? NO_INSTANCES);
  const row = tweakRow({
    on,
    instances,
    official,
    versions: overlay?.versions,
    play,
    locked: busy,
  });
  const title = t(`tweaks.${tweak}`);
  return (
    <Row title={title} setting={settingId(tweak)}>
      <Switch
        checked={row.checked}
        onCheckedChange={(v) => set(tweak, v)}
        label={title}
        hideLabel
        disabled={row.held}
      />
    </Row>
  );
}

/**
 * A switch of the overlay's mod (`which`): the overlay or its emoji picker. The line under it says
 * how it opens; where the overlay cannot work it says why instead, in the same cell, so nothing
 * below moves (`overlayLine`, the most basic blocker first): no install can carry it (LIB1: the
 * player deleted the official pack and has no Fabric install of a supported version), with
 * "Resmî paketi kur"; "Oyun açılınca launcher: Kapansın" while the switch is on, with "Kapanmak
 * yerine küçülsün" (its default); or the install Play opens is not Fabric, or not a version the
 * mod is made for (OVL-SEL1), or a release whose tested jar is still to come (OVL-AUTO), with
 * "Resmî pakete geç" (or the player's own install it works in, by name), which selects it for Play
 * (while that install's game is prepared or open, the line says it can switch after the game).
 * Where the mod cannot go, the switch is held off and dimmed and the player's choice kept, the
 * rule FASTPACK's row follows too (`modRows`): it is back on by itself where the mod works. A
 * reason is a plain sentence (the launcher's one gold is OYNA). A line with an action is not the
 * switch's label: a click beside the action does nothing. The shortcut itself is set in the
 * game's Controls.
 */
function ModSwitchRow({ which }: { which: "overlay" | "emoji" }) {
  const { t } = useTranslation();
  const overlayOn = usePrefs((s) => s.inGameOverlay);
  const emojiOn = usePrefs((s) => s.chatEmoji);
  const prefKey = which === "overlay" ? "inGameOverlay" : "chatEmoji";
  const title = which === "overlay" ? t("overlay.setting") : t("overlay.emojiSetting");
  // The picker needs no launcher during the game: "Kapansın" stands in the overlay's way only.
  const leaves = usePrefs((s) => s.onGameStart === "close");
  const set = usePrefs((s) => s.set);
  const selectInstance = usePrefs((s) => s.selectInstance);
  const { data: instances } = useQuery({
    queryKey: ["instances"],
    queryFn: () => api.instances(),
  });
  const { data: official } = useQuery(officialStatusQuery);
  // The Minecraft versions the launcher has the mod for: its own jars', then the signed content's
  // (OVL-AUTO), which a content refresh can add, so the page asks again when it opens.
  const { data: overlay } = useQuery({
    queryKey: ["overlay-state"],
    queryFn: () => overlayApi.state(),
  });
  // The install Play opens: the command bar's rule, the one "Grafik ve FPS" shows.
  const { instance: play, busy } = usePlayInstance(instances ?? NO_INSTANCES);
  const install = useInstallOfficial();
  const installing = install.isPending;
  const rows = modRows({
    overlayOn,
    emojiOn,
    leaves,
    instances,
    official,
    versions: overlay?.versions,
    play,
    locked: busy,
  });
  const row = which === "overlay" ? rows.overlay : rows.emoji;
  const line = row.line;
  // The install the switch selects: the same on both install lines and whichever install Play
  // opens, so the hidden lines carry it too and it is in place before its line shows (a switch
  // that came with its line under a resting pointer must not take that pointer's double click).
  const home =
    instances && overlay ? overlayHome(instances, official, overlay.versions) : undefined;
  // The official pack is called that ("Resmî pakete geç"), the player's own install by its name.
  const homeIsPack = home !== undefined && hasOfficial([home], official);
  const homeName = shortName(home?.name ?? "");
  // The install the install lines named last: fading out after a switch, they keep their words.
  // Before they ever showed, Play's own.
  const named = useRef("");
  // The Minecraft version the "not out yet" line named last (OVL-AUTO), kept the same way.
  const namedVersion = useRef("");
  if (
    (line.kind === "notFabric" ||
      line.kind === "version" ||
      line.kind === "notYet" ||
      line.kind === "waits") &&
    play
  ) {
    named.current = play.name;
    namedVersion.current = play.mcVersion;
  }
  const shownName = shortName(named.current || (play?.name ?? ""));
  const shownVersion = namedVersion.current || (play?.mcVersion ?? "");
  const hasAction = (kind: OverlayLineKind) =>
    kind === "noHome" ||
    kind === "closes" ||
    ((kind === "notFabric" || kind === "version" || kind === "notYet") && home !== undefined);
  const grid = useRef<HTMLSpanElement>(null);
  const words = useLineWords(hasAction(line.kind));
  // A line that goes takes the pointer's mark with it (no pointerleave reaches an inert line).
  const markedFor = useRef(line.kind);
  useEffect(() => {
    if (markedFor.current === line.kind) return;
    markedFor.current = line.kind;
    markRow(grid.current, false);
  }, [line.kind]);

  const range = versionRange(overlay?.versions ?? []);
  const keyName = which === "overlay" ? OVERLAY_KEY : EMOJI_KEY;
  const opensKey = which === "overlay" ? "overlay.settingHelp" : "overlay.emojiHelp";
  const sentence: Record<OverlayLineKind, string> = {
    opens: t(opensKey, { key: keyName }),
    noHome: t("overlay.packMissing"),
    closes: t("overlay.closeHelp"),
    // One need for both: a Fabric install on a version the overlay is made for.
    notFabric: t("overlay.needs", { name: shownName, range }),
    version: t("overlay.needs", { name: shownName, range }),
    // OVL-AUTO: a newer release whose tested jar is still to come.
    notYet: t("overlay.notYet", { version: shownVersion }),
    // The reason gives way to where it can switch after the game: both would not fit one line.
    waits: homeIsPack
      ? t("overlay.waitsOfficial", { name: shownName })
      : t("overlay.waitsInstall", { name: shownName, target: homeName }),
  };
  /** The sentence as shown: the default key as a key cap. */
  const shownSentence = (kind: OverlayLineKind): ReactNode => {
    if (kind !== "opens") return sentence[kind];
    const [before, after] = t(opensKey, { key: KEY_SLOT }).split(KEY_SLOT);
    return (
      <>
        {before}
        <Kbd>{keyName}</Kbd>
        {after}
      </>
    );
  };

  /**
   * The fix a line carries: "Resmî paketi kur", "Kapanmak yerine küçülsün", or the switch to an
   * install the overlay works in. (`waits` says its fix in its sentence: nothing switches then.)
   */
  const action = (kind: OverlayLineKind, active: boolean): ReactNode => {
    if (kind === "noHome") {
      return (
        <LineAction
          shown={active}
          name={t("lib1.install")}
          busy={installing}
          onPress={(refocus) =>
            install.mutate(undefined, {
              onSuccess: (made) => {
                toast.success(t("official.added", { name: made.name }));
                refocus();
              },
            })
          }
        >
          <SwapLabel
            labels={[t("lib1.install"), t("lib1.installing")]}
            active={installing ? 1 : 0}
          />
        </LineAction>
      );
    }
    if (kind === "closes") {
      // "Oyun Açılınca" goes back to its default; the line follows it.
      return (
        <LineAction
          shown={active}
          onPress={(refocus) => {
            refocus();
            set("onGameStart", "minimize");
          }}
        >
          {t("overlay.toMinimize")}
        </LineAction>
      );
    }
    // Nothing else carries the overlay: the line says why, with no action.
    if (!hasAction(kind) || !home) return null;
    return (
      <LineAction
        shown={active}
        // The whole name when the words cut it.
        name={
          homeIsPack || homeName === home.name
            ? undefined
            : t("overlay.toInstall", { name: home.name })
        }
        onPress={(refocus) => {
          refocus();
          selectInstance(home.id);
        }}
      >
        {homeIsPack ? t("overlay.toOfficial") : t("overlay.toInstall", { name: homeName })}
      </LineAction>
    );
  };

  return (
    <Row
      title={title}
      setting={which}
      help={
        <>
          {/* Heard when the switch, the close choice, the pack or the install changes the line;
              first, so the switch's description reads the line before its action. */}
          <span className="sr-only" aria-live="polite">
            {sentence[line.kind]}
          </span>
          {/* As `SwapLine` does, with an action in a line: hidden lines are inert. */}
          <span ref={grid} className="grid" {...words}>
            {OVERLAY_LINES.map((kind) => {
              const active = kind === line.kind;
              const withAction = hasAction(kind);
              return (
                <span
                  key={kind}
                  inert={!active}
                  // A line with an action is not the switch's label (`useLineWords`): no hand, and
                  // the switch does not lift under the pointer.
                  onPointerEnter={
                    withAction ? (event) => markRow(event.currentTarget, true) : undefined
                  }
                  onPointerLeave={
                    withAction ? (event) => markRow(event.currentTarget, false) : undefined
                  }
                  // One line each, never wrapped: a second line would make the cell taller for
                  // every line (the row's words have room past the help's measure).
                  className={cn(
                    "[grid-area:1/1] whitespace-nowrap transition-opacity",
                    withAction && "cursor-default",
                    active ? "opacity-100 delay-[60ms] duration-150" : "opacity-0 duration-100",
                  )}
                >
                  <span aria-hidden>{shownSentence(kind)}</span>
                  {action(kind, active)}
                </span>
              );
            })}
          </span>
        </>
      }
    >
      <Switch
        checked={row.checked}
        onCheckedChange={(v) => set(prefKey, v)}
        label={title}
        hideLabel
        disabled={row.held}
      />
    </Row>
  );
}

/**
 * The line's words belong to the row's label, which flips the switch. A line with an action does
 * not: a click a little beside "Resmî paketi kur" must not turn the overlay off. After a press on
 * an action its line goes (at once for a switch, once the pack is made for "Kur"), and the words
 * that take its place must not take the rest of that double click, nor a press while the pointer
 * still rests there (`ARM_MS`), as with every control that takes another's place (`usePressGuard`).
 */
function useLineWords(actionLine: boolean) {
  const pressedAt = useRef<number | null>(null);
  return {
    onClick(event: MouseEvent<HTMLElement>) {
      if (event.target instanceof Element && event.target.closest("button")) {
        // A line's action (it keeps the switch still itself). The keyboard has no double click.
        pressedAt.current = event.detail > 0 ? performance.now() : null;
        return;
      }
      if (actionLine) {
        event.preventDefault();
        return;
      }
      const at = pressedAt.current;
      if (at === null) return;
      if (event.detail >= 2 || performance.now() - at < ARM_MS) {
        event.preventDefault();
        return;
      }
      // A press of the words' own: they flip the switch again from now on.
      pressedAt.current = null;
    },
    onPointerLeave(event: { pointerType: string }) {
      if (event.pointerType !== "touch") pressedAt.current = null;
    },
  };
}

/**
 * The focus after a line's action, which goes with its line: the keyboard stays in the row, on its
 * switch (the label's control), once the key that pressed the action is up (a held Enter would
 * flip the switch). Only while the focus is still on the action or fell to the page with it.
 */
function focusRowSwitch(from: HTMLElement, keyHeld: boolean) {
  const target = from.closest("label")?.control;
  if (!(target instanceof HTMLElement)) return;
  const move = () => {
    const active = document.activeElement;
    if (active === from || active === null || active === document.body) focusPanel(target);
  };
  if (keyHeld) window.addEventListener("keyup", move, { once: true });
  else move();
}

/**
 * A line's action: bone words right after its sentence ("Resmî paketi kur", "Resmî pakete
 * geç"), reaching a little past them (`hit-area`). It comes with its line, maybe under a pointer
 * that was pressing the row's words: it ignores the rest of that double click and presses while
 * the pointer rests there for a moment (`usePressGuard`).
 */
function LineAction({
  shown,
  name,
  busy = false,
  onPress,
  children,
}: {
  /** Its line shows and the action can be taken. */
  shown: boolean;
  /** The name a screen reader says when the words shown are not the whole of it. */
  name?: string;
  /** Its work is under way: a press does nothing more. */
  busy?: boolean;
  /** The press; `refocus` keeps the keyboard's focus in the row once the line is gone. */
  onPress: (refocus: () => void) => void;
  children: ReactNode;
}) {
  const guard = usePressGuard(shown ? "shown" : "hidden");
  // Enter presses on its way down (Space on its way up): the switch takes the focus after it.
  const keyDown = useRef(false);
  return (
    <button
      type="button"
      aria-label={name}
      aria-busy={busy || undefined}
      // The words start right after the sentence (`SwapLabel` centres them). A link like every
      // link (design.md §2): bone, bold and always underlined, the line full under the pointer; a
      // press squeezes them as it does a button. The wider target only while it shows: Chromium
      // reads a hidden line's action into the switch's description when it has the pseudo-element
      // (measured).
      className={cn(
        "relative ml-1.5 cursor-pointer rounded-sm font-semibold text-bone-50 underline decoration-bone-50/45 underline-offset-[3px] outline-none transition-[text-decoration-color,scale] duration-150 hover:decoration-current focus-visible:ring-2 focus-visible:ring-gold-300 active:scale-[0.97] [&_.swap-label]:justify-items-start",
        shown && "hit-area",
      )}
      onPointerLeave={guard.handlers.onPointerLeave}
      onKeyDown={(event) => {
        guard.handlers.onKeyDown(event);
        keyDown.current = true;
      }}
      onKeyUp={() => {
        keyDown.current = false;
      }}
      onClick={(event) => {
        // Inside the row's label: the switch must not flip with it.
        event.preventDefault();
        if (!guard.take(event) || busy) return;
        const button = event.currentTarget;
        const byKeyboard = event.detail === 0;
        onPress(() => {
          if (byKeyboard) focusRowSwitch(button, keyDown.current);
        });
      }}
    >
      {children}
    </button>
  );
}
