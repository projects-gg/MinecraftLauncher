import { AppWindow, GithubLogo, SidebarSimple } from "@phosphor-icons/react";
import {
  Button,
  cn,
  easeOutExpo,
  Field,
  Input,
  MORE_BELOW_MASK,
  SEGMENTED_GLIDE_MS,
  Segmented,
  Select,
  Slider,
  Switch,
  toast,
  useInteractionMotion,
  useMoreBelow,
  useMotionPrefs,
  useReduceMotion,
  useSystemReducedMotion,
} from "@pl/ui";
import { useQuery } from "@tanstack/react-query";
import { useNavigate, useSearch } from "@tanstack/react-router";
import type { TFunction } from "i18next";
import { AnimatePresence, motion } from "motion/react";
import { type ReactNode, useCallback, useLayoutEffect, useMemo, useRef } from "react";
import { useTranslation } from "react-i18next";
import grass from "@/assets/art/icons/icon-grass.webp";
import logo from "@/assets/brand/logo-96.webp";
import { FastPackRow } from "@/features/fastpack/settings-row";
import { HelpSection } from "@/features/help/help-panel";
import { platformName } from "@/features/home/community-links";
import { SOURCE_URL } from "@/features/home/stars";
import { IasSyncRow } from "@/features/ias-sync/settings-row";
import {
  CrewCapesRow,
  DialogFocusRow,
  DialogWheelRow,
  EmojiRow,
  OverlayRow,
  PasswordEyeRow,
  TooltipFitRow,
} from "@/features/overlay/settings-row";
import { FriendsSettingsSection } from "@/features/social/settings-section";
import { useSocialUi } from "@/features/social/store";
import { UpdateChannelRow } from "@/features/updates/channel-row";
import { UpdateSettingsAction } from "@/features/updates/update-settings";
import { VoiceSettingsSection } from "@/features/voice/settings";
import { useVoiceUi } from "@/features/voice/store";
import { api } from "@/lib/api";
import { applyStartOnBoot } from "@/lib/autostart";
import { formatMemory, formatPercent } from "@/lib/format";
import {
  automaticLanguage,
  LANGUAGE_NAMES,
  type LanguageChoice,
  loadEnglish,
  setLanguage,
} from "@/lib/i18n";
import { openLink, openWebLink } from "@/lib/links";
import { detectOs } from "@/lib/platform";
import { playSound } from "@/lib/sound";
import { type Place, usePlace, usePlacement } from "@/stores/placement";
import { type CloseBehavior, type GameStartBehavior, usePrefs } from "@/stores/prefs";
import { AccountsSection } from "./accounts-section";
import { DataSection } from "./data-section";
import { GraphicsSection } from "./graphics-section";
import { JavaSection } from "./java-section";
import {
  Group,
  Nest,
  Row,
  SettingArrival,
  STEP_IN,
  SwapLine,
  useSettingLanding,
  WideRow,
} from "./row";
import { type SectionId, sections, sectionTitle } from "./sections";

/** The section list's room above its first row (the focus ring) and its fade at the bottom, px. */
const LIST_TOP = 5;
const LIST_FADE = 28;

/**
 * "Otomatik" says what it gives on this computer (Turkish in Turkey or on a Turkish system,
 * English otherwise); the languages are named in their own language. The pick answers at once:
 * the plate glides to it, and as it arrives the window cross-fades to the new words
 * (lib/i18n.ts; under reduced motion the plate jumps and the fade starts right away). English
 * starts loading as soon as the pointer or the focus reaches the control.
 */
function LanguageRow() {
  const { t } = useTranslation();
  const choice = usePrefs((s) => s.language);
  const set = usePrefs((s) => s.set);
  const glide = useInteractionMotion();
  const automatic = useMemo(() => automaticLanguage(), []);
  const warm = () => void loadEnglish().catch(() => {});
  return (
    <Row title={t("settings.general.language")} setting="language">
      <Segmented<LanguageChoice>
        value={choice}
        onValueChange={(v) => {
          set("language", v);
          void setLanguage(v, { settle: glide ? SEGMENTED_GLIDE_MS : 0 });
        }}
        onIntent={warm}
        label={t("settings.general.language")}
        options={[
          {
            value: "auto",
            label: t("settings.general.languageAuto"),
            hint: `(${LANGUAGE_NAMES[automatic]})`,
            hintLang: automatic,
          },
          { value: "tr", label: LANGUAGE_NAMES.tr, lang: "tr" },
          { value: "en", label: LANGUAGE_NAMES.en, lang: "en" },
        ]}
      />
    </Row>
  );
}

/**
 * What the close button does (TRAY1): quit unless a game or AFK accounts keep the launcher (a job
 * the player started finishes first), or always stay in the tray, for friends' notifications. Next
 * to "Oyun Açılınca", worded the same way. macOS has no such row: its red button only
 * hides the window (shell::close_requested).
 */
function CloseBehaviorRow() {
  const { t } = useTranslation();
  const choice = usePrefs((s) => s.closeBehavior);
  const set = usePrefs((s) => s.set);
  const mac = useMemo(() => detectOs() === "macos", []);
  if (mac) return null;
  return (
    <Row title={t("tray.closeSetting")} setting="close-window">
      <div className="w-64">
        <Select<CloseBehavior>
          value={choice}
          onValueChange={(v) => set("closeBehavior", v)}
          label={t("tray.closeSetting")}
          options={[
            { value: "quit", label: t("tray.closeQuit") },
            { value: "tray", label: t("tray.closeTray") },
          ]}
        />
      </div>
    </Row>
  );
}

/** The launcher itself: its language, its window, its start with the computer, its notifications. */
function LauncherRows() {
  const { t } = useTranslation();
  const p = usePrefs();
  return (
    <>
      <LanguageRow />
      {/* "Kapansın" really quits (SMALL7): its line says what that gives up; the others keep the
          AFK rule. Both share one cell, so nothing moves when the choice changes. */}
      <Row
        title={t("settings.general.onGameStart")}
        setting="game-start"
        help={
          <SwapLine
            lines={[t("settings.general.onGameStartHelp"), t("small7.gameStart.closeHelp")]}
            active={p.onGameStart === "close" ? 1 : 0}
          />
        }
      >
        {/* Wide enough for "Simge durumuna küçülsün" on one line. */}
        <div className="w-64">
          <Select<GameStartBehavior>
            value={p.onGameStart}
            onValueChange={(v) => p.set("onGameStart", v)}
            label={t("settings.general.onGameStart")}
            options={[
              { value: "keep", label: t("settings.general.keep") },
              { value: "minimize", label: t("settings.general.minimize") },
              { value: "tray", label: t("settings.general.tray") },
              { value: "close", label: t("settings.general.close") },
            ]}
          />
        </div>
      </Row>
      <CloseBehaviorRow />
      <Row title={t("settings.general.startOnBoot")} setting="start-on-boot">
        <Switch
          checked={p.startOnBoot}
          onCheckedChange={(v) => {
            p.set("startOnBoot", v);
            applyStartOnBoot(v).catch(() => {
              p.set("startOnBoot", !v);
              toast.error(t("settings.general.startOnBootFailed"));
            });
          }}
          label={t("settings.general.startOnBoot")}
          hideLabel
        />
      </Row>
      <Row title={t("settings.general.notifications")} setting="notifications">
        <Switch
          checked={p.desktopNotifications}
          onCheckedChange={(v) => p.set("desktopNotifications", v)}
          label={t("settings.general.notifications")}
          hideLabel
        />
      </Row>
    </>
  );
}

/** Screenshots taken in the game on the clipboard too. */
function ScreenshotCopyRow() {
  const { t } = useTranslation();
  const p = usePrefs();
  return (
    <Row title={t("shotCopy.setting")} help={t("shotCopy.settingHelp")} setting="screenshot-copy">
      <Switch
        checked={p.copyScreenshots}
        onCheckedChange={(v) => {
          p.set("copyScreenshots", v);
          // A game that runs now follows the switch at once; the next launch brings it anyway.
          void api.setScreenshotCopy(v).catch(() => {});
        }}
        label={t("shotCopy.setting")}
        hideLabel
      />
    </Row>
  );
}

/**
 * Genel, by topic (SET-GROUPS): the launcher, then what it adds to the game. The game's part stays on
 * this page, the one Settings opens on: a page of its own cost a click and a fifteenth row in the list.
 */
function General() {
  const { t } = useTranslation();
  return (
    <>
      <Group title={t("settingGroups.launcher")}>
        <LauncherRows />
      </Group>
      <Group title={t("settingGroups.inGame")}>
        <OverlayRow />
        {/* The same mod's emoji picker in the game's chat (CHAT-EMOJI), right under its switch. */}
        <EmojiRow />
        <CrewCapesRow />
        <TooltipFitRow />
        <ScreenshotCopyRow />
        {/* The launcher's username accounts in the official pack's account switcher mod (SRV-ACC; only
            while Studio's flag is on). */}
        <IasSyncRow />
      </Group>
      {/* The overlay mod's client tweaks for a server's windows (DIALOG-FOCUS, TIP-EYE,
          DIALOG-WHEEL): not under the overlay's switch, so a player with the panel off keeps them. */}
      <Group title={t("settingGroups.serverWindows")} note={t("settingGroups.serverWindowsNote")}>
        <DialogFocusRow />
        <PasswordEyeRow />
        <DialogWheelRow />
      </Group>
      {/* The official pack's other launcher-owned mods (FASTPACK; only while Studio's flag is on).
          Last: they come once their state is read, and nothing under them moves. */}
      <Group title={t("settingGroups.packs")}>
        <FastPackRow />
      </Group>
    </>
  );
}

/** Lets the player hear the new volume while dragging, at most a few times a second. */
let lastPreview = 0;
function previewVolume() {
  const now = Date.now();
  if (now - lastPreview < 180) return;
  lastPreview = now;
  playSound("success");
}

/**
 * Where the friends button sits: the title bar (its home) or the side menu. The same choice as
 * the button's right-click menu; the button moves while the plate glides.
 */
function FriendsButtonRow() {
  const { t } = useTranslation();
  const place = usePlace("friends");
  const move = usePlacement((s) => s.move);
  return (
    <Row title={t("placement.friendsButton")} setting="friends-button">
      <Segmented<Place>
        value={place}
        onValueChange={(v) => move("friends", v)}
        label={t("placement.friendsButton")}
        // The same marks as the button's right-click menu.
        options={[
          {
            value: "titlebar",
            label: t("placement.titleBar"),
            icon: <AppWindow size={15} aria-hidden />,
          },
          {
            value: "rail",
            label: t("placement.rail"),
            icon: <SidebarSimple size={15} aria-hidden />,
          },
        ]}
      />
    </Row>
  );
}

/** The system's name where its settings are meant ("Windows ayarlarında açık."). */
const SYSTEM_NAMES = { windows: "Windows", macos: "macOS", linux: "Linux" } as const;

/**
 * "Animasyonları azalt" (BETA-FB): fades only, as the system's own reduced motion gives (@pl/ui
 * reduced-motion). Performance mode and the system's setting hold it on, and the line under it
 * says which (a switch held on without a reason read as broken; TASTE-SWEEP); otherwise the line
 * says what it does, apart from Performance mode above it. One cell, so nothing below moves.
 */
function ReduceMotionRow() {
  const { t } = useTranslation();
  const p = usePrefs();
  const system = useSystemReducedMotion();
  const os = useMemo(() => detectOs(), []);
  const kept = system || p.performanceMode;
  return (
    <Row
      title={t("motion.title")}
      help={
        <SwapLine
          lines={[
            t("motion.help"),
            t("motion.perfOn"),
            t("motion.systemOn", { system: SYSTEM_NAMES[os] }),
          ]}
          active={system ? 2 : p.performanceMode ? 1 : 0}
        />
      }
      setting="reduce-motion"
    >
      <Switch
        checked={p.reduceMotion || kept}
        onCheckedChange={(v) => p.set("reduceMotion", v)}
        label={t("motion.title")}
        hideLabel
        disabled={kept}
      />
    </Row>
  );
}

/**
 * The embers on Home are ambient motion: Performance mode and reduced motion (the system's, or
 * "Animasyonları azalt") stop them, so the switch shows them off and fixed then, with the reason
 * under it (it showed them on in gold while Home had none; TASTE-SWEEP).
 */
function ParticlesRow() {
  const { t } = useTranslation();
  const p = usePrefs();
  const reduced = useReduceMotion();
  const held = p.performanceMode || reduced;
  return (
    <Row
      title={t("settings.appearance.particles")}
      help={
        p.performanceMode ? t("motion.embersPerf") : reduced ? t("motion.embersReduced") : undefined
      }
      setting="particles"
    >
      <Switch
        checked={p.particles && !held}
        onCheckedChange={(v) => p.set("particles", v)}
        label={t("settings.appearance.particles")}
        hideLabel
        disabled={held}
      />
    </Row>
  );
}

function Appearance() {
  const { t } = useTranslation();
  const p = usePrefs();
  const friendsOn = useSocialUi((s) => s.view.enabled);
  return (
    <>
      <Group title={t("settingGroups.look")}>
        <Row
          title={t("settings.appearance.performance")}
          help={t("settings.appearance.performanceHelp")}
          setting="performance"
        >
          <Switch
            checked={p.performanceMode}
            onCheckedChange={p.setPerformanceMode}
            label={t("settings.appearance.performance")}
            hideLabel
          />
        </Row>
        <ReduceMotionRow />
        <ParticlesRow />
        <Row title={t("season.title")} help={t("season.help")} setting="season">
          <Switch
            checked={p.seasonTheme}
            onCheckedChange={(v) => p.set("seasonTheme", v)}
            label={t("season.title")}
            hideLabel
          />
        </Row>
        {friendsOn ? <FriendsButtonRow /> : null}
      </Group>
      <Group title={t("settingGroups.sound")}>
        <Nest
          lead={
            <Row title={t("settings.appearance.sounds")} setting="sounds">
              <Switch
                checked={p.sounds}
                onCheckedChange={(v) => p.set("sounds", v)}
                label={t("settings.appearance.sounds")}
                hideLabel
              />
            </Row>
          }
        >
          {/* Always there (dimmed while sounds are off), so nothing jumps. */}
          <div className={STEP_IN}>
            <WideRow setting="volume">
              <Slider
                label={t("settings.appearance.volume")}
                value={p.soundVolume}
                onValueChange={(v) => {
                  p.set("soundVolume", v);
                  previewVolume();
                }}
                min={0}
                max={100}
                step={5}
                format={formatPercent}
                disabled={!p.sounds}
              />
            </WideRow>
          </div>
        </Nest>
      </Group>
    </>
  );
}

function Downloads() {
  const { t } = useTranslation();
  const p = usePrefs();
  return (
    <>
      <WideRow setting="concurrent-downloads">
        <Slider
          label={t("settings.downloads.concurrent")}
          value={p.concurrentDownloads}
          onValueChange={(v) => p.set("concurrentDownloads", v)}
          min={4}
          max={48}
          step={4}
        />
        <p className="mt-2 text-[12.5px] text-ash-300">{t("settings.downloads.concurrentHelp")}</p>
      </WideRow>
      <Row
        title={t("settings.downloads.verify")}
        help={t("settings.downloads.verifyHelp")}
        setting="verify-files"
      >
        <Switch
          checked={p.verifyOnLaunch}
          onCheckedChange={(v) => p.set("verifyOnLaunch", v)}
          label={t("settings.downloads.verify")}
          hideLabel
        />
      </Row>
      <Row title={t("prepare.setting")} help={t("prepare.settingHelp")} setting="prepare">
        <Switch
          checked={p.backgroundPrepare}
          onCheckedChange={(v) => p.set("backgroundPrepare", v)}
          label={t("prepare.setting")}
          hideLabel
        />
      </Row>
    </>
  );
}

function Updates() {
  const { t } = useTranslation();
  const p = usePrefs();
  const { data: info } = useQuery({ queryKey: ["app-info"], queryFn: () => api.appInfo() });
  return (
    <>
      {/* BETA-GATE: Beta asks first; a no says why under the title. */}
      <UpdateChannelRow />
      <Row title={t("settings.updates.autoDownload")} setting="update-download">
        <Switch
          checked={p.autoDownloadUpdates}
          onCheckedChange={(v) => p.set("autoDownloadUpdates", v)}
          label={t("settings.updates.autoDownload")}
          hideLabel
        />
      </Row>
      <Row
        title={
          info
            ? t("settings.updates.current", { version: info.version })
            : t("settings.about.version")
        }
      >
        <UpdateSettingsAction />
      </Row>
    </>
  );
}

function Discord() {
  const { t } = useTranslation();
  const p = usePrefs();
  return (
    <>
      <Row title={t("discordPlace.enabled")} setting="discord">
        <Switch
          checked={p.discordEnabled}
          onCheckedChange={(v) => p.set("discordEnabled", v)}
          label={t("discordPlace.enabled")}
          hideLabel
        />
      </Row>
      {/* RPC-PLUS: what does a player no social harm is on by default; another server's address
          stays the player's to share. */}
      <Group title={t("discordPlace.groupGame")}>
        <Nest lead={<DiscordSwitch pref="discordShowServer" title={t("discordPlace.showPlace")} />}>
          <div className={STEP_IN}>
            <DiscordSwitch
              pref="discordShowAddress"
              title={t("discordPlace.showAddress")}
              help={t("discordPlace.showAddressHelp")}
              needs={p.discordShowServer}
            />
          </div>
        </Nest>
        <DiscordSwitch pref="discordShowPack" title={t("discordPlace.showPack")} />
        <DiscordSwitch pref="discordShowElapsed" title={t("discordPlace.showElapsed")} />
      </Group>
      <Group title={t("discordPlace.groupCrew")}>
        <Nest
          lead={
            <DiscordSwitch
              pref="discordShowCrew"
              title={t("discordPlace.showCrew")}
              help={t("discordPlace.showCrewHelp")}
            />
          }
        >
          <div className={STEP_IN}>
            <DiscordSwitch
              pref="discordShowCrewCount"
              title={t("discordPlace.showCrewCount")}
              needs={p.discordShowCrew}
            />
            <DiscordSwitch
              pref="discordShowCrewName"
              title={t("discordPlace.showCrewName")}
              help={t("discordPlace.showCrewNameHelp")}
              needs={p.discordShowCrew}
            />
          </div>
        </Nest>
      </Group>
      {p.discordEnabled ? (
        <Group title={t("discordPlace.preview")}>
          <DiscordPreview />
        </Group>
      ) : null}
    </>
  );
}

type DiscordPref =
  | "discordShowServer"
  | "discordShowAddress"
  | "discordShowPack"
  | "discordShowElapsed"
  | "discordShowCrew"
  | "discordShowCrewCount"
  | "discordShowCrewName";

/** Their names for a landing (`Row`'s `setting`). */
const DISCORD_ROWS: Record<DiscordPref, string> = {
  discordShowServer: "discord-place",
  discordShowAddress: "discord-address",
  discordShowPack: "discord-pack",
  discordShowElapsed: "discord-elapsed",
  discordShowCrew: "discord-crew",
  discordShowCrewCount: "discord-crew-count",
  discordShowCrewName: "discord-crew-name",
};

/** One of the Discord section's switches; off with the status, and with the one it depends on. */
function DiscordSwitch({
  pref,
  title,
  help,
  needs = true,
}: {
  pref: DiscordPref;
  title: string;
  help?: string;
  needs?: boolean;
}) {
  const p = usePrefs();
  return (
    <Row title={title} help={help} setting={DISCORD_ROWS[pref]}>
      <Switch
        checked={p[pref]}
        onCheckedChange={(v) => p.set(pref, v)}
        label={title}
        hideLabel
        disabled={!p.discordEnabled || !needs}
      />
    </Row>
  );
}

/** The activity as Discord shows it with the switches as they are (`commands/discord.rs`). */
function DiscordPreview() {
  const { t } = useTranslation();
  const p = usePrefs();
  const crew = p.discordShowCrew
    ? [
        p.discordShowCrewName
          ? t("discordPlace.withCrewNamed", { name: t("discordPlace.crewName") })
          : t("discordPlace.withCrew"),
        p.discordShowCrewCount ? t("discordPlace.crewCount") : null,
      ]
        .filter(Boolean)
        .join(" ")
    : null;
  const pack = p.discordShowPack ? t("discordPlace.version") : null;
  return (
    <div className="mt-2">
      {p.discordShowServer ? (
        <div className="flex flex-wrap gap-3">
          <DiscordCard
            caption={t("discordPlace.onProjects")}
            picture={logo}
            details={t("discordPlace.playingProjects")}
            state={crew ?? t("discordPlace.projectsState")}
          />
          <DiscordCard
            caption={t("discordPlace.onServer")}
            picture={grass}
            badge
            details={t("discordPlace.playingServer")}
            state={p.discordShowAddress ? t("discordPlace.serverAddress") : pack}
          />
        </div>
      ) : (
        <DiscordCard
          picture={logo}
          details={t("discordPlace.playingMinecraft")}
          state={crew ?? pack}
        />
      )}
    </div>
  );
}

/**
 * What Discord shows while playing: the picture (Projects' logo, or the generic block with the logo
 * in its corner), the application's name on Discord, the place, the crew, the address or the pack,
 * the time.
 */
function DiscordCard({
  caption,
  picture,
  badge = false,
  details,
  state,
}: {
  caption?: string;
  picture: string;
  badge?: boolean;
  details: string;
  state: string | null;
}) {
  const { t } = useTranslation();
  const elapsed = usePrefs((s) => s.discordShowElapsed);
  return (
    <div>
      {caption ? <p className="mb-1.5 text-[12px] text-ash-500">{caption}</p> : null}
      <div className="flex w-fit items-center gap-3 rounded-lg bg-[#232428] p-3 pr-6 ring-1 ring-white/5">
        <div className="relative shrink-0">
          <img src={picture} alt="" className="size-16 rounded-lg bg-obsidian-900 p-1" />
          {badge ? (
            <img
              src={logo}
              alt=""
              className="absolute -right-1 -bottom-1 size-6 rounded-full bg-obsidian-900 p-0.5 ring-2 ring-[#232428]"
            />
          ) : null}
        </div>
        <div className="text-[13px] leading-snug">
          <p className="font-semibold text-white">projects.gg</p>
          <p className="text-[#dbdee1]">{details}</p>
          {state ? <p className="text-[#b5bac1] tabular-nums">{state}</p> : null}
          {elapsed ? (
            <p className="text-[#b5bac1] tabular-nums">{t("discordPlace.elapsed")}</p>
          ) : null}
        </div>
      </div>
    </div>
  );
}

/** Data folder, storage and cleanup, support bundle, moving the folder, v1 import. */
function Data() {
  return <DataSection />;
}

/** "Windows, 64 bit" / "Windows, 64-bit" instead of "windows x86_64". */
function platformLabel(t: TFunction, os: string, arch: string): string {
  const system =
    { windows: "Windows", macos: "macOS", linux: "Linux" }[os] ??
    os.charAt(0).toLocaleUpperCase("en") + os.slice(1);
  const bits = {
    x86_64: t("settings.about.bits", { bits: 64 }),
    aarch64: "ARM",
    x86: t("settings.about.bits", { bits: 32 }),
  }[arch];
  return bits ? `${system}, ${bits}` : system;
}

function About() {
  const { t } = useTranslation();
  const { data: info } = useQuery({ queryKey: ["app-info"], queryFn: () => api.appInfo() });
  // Studio's links (from the home content, cached with it); the built-in addresses stand in.
  const { data: home } = useQuery({ queryKey: ["home-content"], queryFn: () => api.homeContent() });
  const links = home?.links;
  const linkButtons = [
    { label: t("settings.about.website"), url: links?.website ?? "https://projects.gg" },
    { label: t("settings.about.discord"), url: links?.discord ?? "https://projects.gg/discord" },
    ...(links?.store ? [{ label: t("settings.about.store"), url: links.store }] : []),
    ...(links?.support ? [{ label: t("settings.about.support"), url: links.support }] : []),
    // Wiki, forum and the social accounts, as Home's community row shows them.
    ...(links?.community ?? [])
      .filter((link) => link.platform !== "discord")
      .map((link) => ({ label: platformName(link.platform), url: link.url })),
    ...(links?.custom ?? []),
  ];
  return (
    <div>
      <div className="flex items-center gap-4 pb-5">
        <img src={logo} alt="" className="size-16" />
        <div>
          <p className="font-display text-[22px] font-semibold text-bone-50">Projects Launcher</p>
          <p className="flex gap-3 text-ash-300 tabular-nums" data-selectable>
            <span>
              {t("settings.about.version")} {info?.version}
            </span>
            {info ? <span>{platformLabel(t, info.os, info.arch)}</span> : null}
          </p>
        </div>
      </div>
      <div className="flex flex-wrap gap-2.5">
        {linkButtons.map((link) => (
          <Button
            key={`${link.label} ${link.url}`}
            variant="secondary"
            onClick={() => openLink(link.url)}
          >
            {link.label}
          </Button>
        ))}
      </div>
      {/* The only link to the repository: the code is public, and a star helps (STARS). A
          secondary button as tall as the links above (a ghost beside the words read as text). */}
      <div className="mt-3 flex flex-wrap items-center gap-x-3 gap-y-1.5">
        <span className="text-[13px] text-ash-300">{t("stars.code")}</span>
        <Button
          variant="secondary"
          icon={<GithubLogo size={16} weight="fill" aria-hidden />}
          onClick={() => openWebLink(SOURCE_URL)}
        >
          {t("stars.action")}
        </Button>
      </div>
      <p className="mt-6 text-[12.5px] text-ash-400">{t("settings.about.credits")}</p>
      {/* Mojang's usage guidelines ask for it; the owner wants it quiet (18 Oct 2026). */}
      <p className="mt-1 text-[12.5px] text-ash-400">{t("minecraft.notAffiliated")}</p>
    </div>
  );
}

/** Defaults applied to instances created from now on. */
function GameDefaults() {
  const { t } = useTranslation();
  const p = usePrefs();
  const { data: info } = useQuery({ queryKey: ["app-info"], queryFn: () => api.appInfo() });
  const total = info?.systemMemoryMb ?? 8192;
  // Leave at least 1 GB to the system, like the per-instance limits.
  const ceiling = Math.max(2048, Math.floor((total - 1024) / 512) * 512);
  const auto = p.defaultMaxMemoryMb === null;
  // The slider fades in place when "Otomatik" goes off; the rows below glide (not in Performance
  // mode or under reduced motion, where they simply move).
  const glides = useMotionPrefs().layout;
  return (
    <>
      {/* The same control as an instance's memory, so "Otomatik" reads the same everywhere. */}
      <Row
        title={t("settings.game.memory")}
        help={auto ? t("settings.game.memoryAutoHelp") : t("settings.game.memoryHelp")}
        setting="default-memory"
      >
        <Segmented
          value={auto ? "auto" : "custom"}
          onValueChange={(v) =>
            p.set("defaultMaxMemoryMb", v === "auto" ? null : Math.min(4096, ceiling))
          }
          label={t("settings.game.memory")}
          options={[
            { value: "auto", label: t("instance.settings.memoryAuto") },
            { value: "custom", label: t("instance.settings.memoryCustom") },
          ]}
        />
      </Row>
      <AnimatePresence initial={false}>
        {auto ? null : (
          <motion.div
            key="max-memory"
            initial={{ opacity: 0 }}
            animate={{ opacity: 1, transition: { duration: 0.2 } }}
            exit={{ opacity: 0, transition: { duration: 0.12 } }}
            className="border-b border-white/6 py-4"
          >
            <Slider
              label={t("settings.game.maxMemory")}
              value={Math.min(p.defaultMaxMemoryMb ?? 4096, ceiling)}
              onValueChange={(v) => p.set("defaultMaxMemoryMb", v)}
              min={1024}
              max={ceiling}
              step={512}
              format={formatMemory}
            />
          </motion.div>
        )}
      </AnimatePresence>
      <motion.div
        layout={glides ? "position" : false}
        transition={{ layout: { duration: 0.3, ease: easeOutExpo } }}
      >
        <Row title={t("settings.game.showSnapshots")} setting="snapshots">
          <Switch
            checked={p.showSnapshots}
            onCheckedChange={(v) => p.set("showSnapshots", v)}
            label={t("settings.game.showSnapshots")}
            hideLabel
          />
        </Row>
        <WideRow setting="jvm-args">
          <Field
            label={t("settings.game.jvmArgs")}
            help={t("settings.game.jvmArgsHelp")}
            htmlFor="default-jvm-args"
          >
            <Input
              id="default-jvm-args"
              value={p.defaultJvmArgs}
              onChange={(e) => p.set("defaultJvmArgs", e.target.value)}
              spellCheck={false}
              autoComplete="off"
            />
          </Field>
        </WideRow>
      </motion.div>
    </>
  );
}

export function SettingsPage() {
  const { t } = useTranslation();
  const navigate = useNavigate();
  const search = useSearch({ strict: false }) as { section?: string; focus?: string };
  const friendsOn = useSocialUi((s) => s.view.enabled);
  const voiceOffered = useVoiceUi((s) => s.state.available);
  const shown = sections.filter(
    (s) => (s.id !== "friends" || friendsOn) && (s.id !== "voice" || voiceOffered),
  );
  const active = (shown.find((s) => s.id === search.section)?.id ?? "general") as SectionId;
  const glide = useMotionPrefs().layout;
  // A row asked for by name (the command palette's settings rows): the page lands on it.
  const arrival = useSettingLanding(search.focus, () => {
    void navigate({ to: "/settings", search: { section: active }, replace: true });
  });
  // The chosen section stays in view when the list scrolls (a short window, and Ctrl+K or a link
  // opening "Hakkında"): the list moves just enough, at once, clear of the top edge's focus ring
  // room and of the fade at the bottom. Again when sections come later (friends and voice chat
  // join the list once their services answer, and pushed "Hakkında" out of sight).
  const list = useRef<HTMLUListElement | null>(null);
  const [moreBelow, watchMore] = useMoreBelow();
  const listRef = useCallback(
    (el: HTMLUListElement | null) => {
      list.current = el;
      watchMore(el);
    },
    [watchMore],
  );
  const shownKey = shown.map((s) => s.id).join(" ");
  // biome-ignore lint/correctness/useExhaustiveDependencies: runs when the list's rows change too
  useLayoutEffect(() => {
    const box = list.current;
    const row = box?.querySelector<HTMLElement>(`[data-section="${active}"]`);
    if (!box || !row) return;
    const top = row.offsetTop - LIST_TOP;
    const bottom = row.offsetTop + row.offsetHeight + LIST_FADE;
    if (top < box.scrollTop) box.scrollTop = top;
    else if (bottom > box.scrollTop + box.clientHeight) {
      // Whole rows leave at the top: no sliver of one is left under the title.
      const need = bottom - box.clientHeight;
      const rows = [...box.querySelectorAll<HTMLElement>("[data-section]")];
      const first = rows.find((r) => r.offsetTop - LIST_TOP >= need);
      box.scrollTop = first ? first.offsetTop - LIST_TOP : need;
    }
  }, [active, shownKey]);

  const body: Record<SectionId, ReactNode> = {
    general: <General />,
    graphics: <GraphicsSection />,
    appearance: <Appearance />,
    game: <GameDefaults />,
    java: <JavaSection />,
    accounts: <AccountsSection />,
    friends: <FriendsSettingsSection />,
    voice: <VoiceSettingsSection />,
    downloads: <Downloads />,
    updates: <Updates />,
    discord: <Discord />,
    data: <Data />,
    help: <HelpSection />,
    about: <About />,
  };

  return (
    <div className="flex min-h-0 flex-1 gap-6 px-page pt-3 pb-5">
      {/* The title stays; the sections scroll under it when the window is short (QOL-209: at
          1280 × 633 "Hakkında" ran under the command bar with no scroll). `page-scroll` puts the
          app's thin bar beside the rows (they keep their width whether it shows or not), the
          padding keeps the focus rings of the first and last rows, and while more follows the
          last visible row fades out as a dialog's body does (keyboard focus stops clear of it). Under
          700 px high the rows close up, as Home's news column does there, so all fourteen fit the
          window's 640 px minimum (at 1024 × 640 "Hakkında" sat below the list's end). */}
      <nav aria-label={t("settings.title")} className="flex w-[184px] shrink-0 flex-col">
        <h1 className="page-title mb-[9px]">{t("settings.title")}</h1>
        <motion.ul
          ref={listRef}
          layoutScroll
          className={cn(
            "page-scroll relative min-h-0 flex-1 space-y-0.5 py-[5px] [scroll-padding-block:5px_28px]",
            moreBelow && MORE_BELOW_MASK,
          )}
        >
          {shown.map((s) => {
            const Icon = s.icon;
            const on = s.id === active;
            return (
              <li key={s.id}>
                <button
                  type="button"
                  data-section={s.id}
                  aria-current={on ? "page" : undefined}
                  onClick={() =>
                    void navigate({ to: "/settings", search: { section: s.id }, replace: true })
                  }
                  className={cn(
                    "relative isolate flex w-full cursor-pointer items-center gap-2.5 rounded-md px-2.5 py-[7px] text-left text-[13px] font-medium [@media(max-height:700px)]:py-[5px] transition-[color,background-color,transform,scale] duration-150 ease-out active:scale-[0.98]",
                    on ? "text-bone-50" : "text-ash-300 hover:bg-white/5 hover:text-bone-50",
                  )}
                >
                  {/* The highlight glides to the chosen section (in place in Performance mode). */}
                  {on ? (
                    <motion.span
                      aria-hidden
                      layoutId={glide ? "settings-section" : undefined}
                      className="absolute inset-0 -z-10 rounded-md bg-white/8"
                      transition={{ type: "spring", stiffness: 480, damping: 40 }}
                    />
                  ) : null}
                  <Icon
                    size={17}
                    weight={on ? "duotone" : "regular"}
                    className={on ? "text-gold-300" : undefined}
                  />
                  {sectionTitle(t, s.id)}
                </button>
              </li>
            );
          })}
        </motion.ul>
      </nav>
      <section className="glass min-h-0 max-w-[740px] flex-1 overflow-y-auto rounded-[var(--radius-panel)] px-6 py-4">
        {/* A new section rises into place; the panel itself stays. */}
        <div key={active} className="panel-in">
          <h2 className="mb-1 font-display text-section font-semibold text-bone-50">
            {sectionTitle(t, active)}
          </h2>
          <SettingArrival.Provider value={arrival}>{body[active]}</SettingArrival.Provider>
        </div>
      </section>
    </div>
  );
}
