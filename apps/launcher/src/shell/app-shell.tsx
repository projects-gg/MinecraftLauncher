import { SeasonTrim } from "@pl/ui";
import { useQuery, useQueryClient } from "@tanstack/react-query";
import { Outlet, useNavigate, useRouterState, useSearch } from "@tanstack/react-router";
import { useEffect } from "react";
import { flushSync } from "react-dom";
import { useSelectedAccountMirror } from "@/features/accounts/use-own-launch";
import { DropHost } from "@/features/drop/drop-host";
import { GameSwitchDialog } from "@/features/game-switch/switch-dialog";
import { EventReminders } from "@/features/home/event-reminders";
import { ImportHost } from "@/features/import/import-host";
import { JavaPromptDialog } from "@/features/java/java-prompt";
import { OfficialOfferDialog } from "@/features/library/official-ui";
import { ScreenshotNotice } from "@/features/library/screenshot-notice";
import { MigrationDialog } from "@/features/migrate/migration-dialog";
import { ModFlowDialog } from "@/features/modhealth/flow-dialog";
import { NewsReader } from "@/features/news/news-reader";
import { Onboarding, shouldShowOnboarding } from "@/features/onboarding/onboarding";
import { useCleanupReminder } from "@/features/settings/cleanup/reminder";
import {
  MandatoryUpdate,
  PackNotesDialog,
  useUpdateChecks,
  WhatsNew,
} from "@/features/updates/update-ui";
import { api } from "@/lib/api";
import { seasonPicture } from "@/lib/hero-art";
import { detectOs } from "@/lib/platform";
import { homeParticles, pageClock, startSeasonClock, wearSeason } from "@/lib/season";
import {
  hasOpenOverlay,
  isBrowserKey,
  isTypingTarget,
  matchShortcut,
  pressPlayButton,
  SHORTCUT_PAGES,
  shortcutAllowed,
} from "@/lib/shortcuts";
import { usePrefs } from "@/stores/prefs";
import { useUi } from "@/stores/ui";
import { Backdrop } from "./backdrop";
import { CommandBar } from "./command-bar";
import { CommandPalette } from "./command-palette";
import { NavRail } from "./nav-rail";
import { TitleBar } from "./title-bar";
import { useDesktopEvents } from "./use-desktop-events";
import { usePresenceSync } from "./use-presence";
import { useSeason } from "./use-season";
import { useTaskbarProgress } from "./use-taskbar";
import { useTrayInGame } from "./use-tray-in-game";

// Hooks that follow fast-changing state (the launch's phase and progress, add-on downloads) live
// in leaf components that render nothing: called in AppShell they re-rendered the whole app,
// the open page included, on OYNA and on every progress tick (G6-P, item 8).
function PresenceSync() {
  usePresenceSync();
  return null;
}

function TaskbarProgress() {
  useTaskbarProgress();
  return null;
}

function TrayInGame() {
  useTrayInGame();
  return null;
}

/** The selected account for the play rules outside React (PLAY-AGAIN: several games at once). */
function SelectedAccountMirror() {
  useSelectedAccountMirror();
  return null;
}

/**
 * SEASON-AUTO: asks for the home content again when the season may change (one timer to that
 * moment; nothing while the window is out of sight), so a season starts and ends on its own.
 */
function SeasonClock({ until }: { until: string | undefined }) {
  const queryClient = useQueryClient();
  useEffect(
    () =>
      startSeasonClock(
        until,
        () => void queryClient.invalidateQueries({ queryKey: ["home-content"] }),
        pageClock,
      ),
    [until, queryClient],
  );
  return null;
}

/**
 * Global keyboard shortcuts (lib/shortcuts.ts): Ctrl+K the palette, Ctrl+Enter OYNA, Ctrl+1 to
 * Ctrl+4 the rail's pages, Ctrl+, Settings; nothing while the welcome flow runs. The state is
 * read at the key press, so a shortcut never renders the app from here. Outside development
 * WebView2's reload, print and caret browsing keys do nothing.
 */
function GlobalShortcuts({ disabled }: { disabled: boolean }) {
  const navigate = useNavigate();
  useEffect(() => {
    const os = detectOs();
    const onKey = (event: KeyboardEvent) => {
      if (isBrowserKey(event, os)) {
        if (!import.meta.env.DEV) event.preventDefault();
        return;
      }
      const id = matchShortcut(event, os);
      if (!id) return;
      const ui = useUi.getState();
      const allowed = shortcutAllowed(id, {
        blocked: disabled,
        overlay: hasOpenOverlay(document),
        paletteOpen: ui.paletteOpen,
        typing: isTypingTarget(event.target),
        handled: event.defaultPrevented,
      });
      if (!allowed) return;
      // Ctrl+Enter on a focused button or link would press it as well.
      event.preventDefault();
      if (id === "palette") {
        ui.setPaletteOpen(!ui.paletteOpen);
      } else if (id === "play") {
        pressPlayButton(document);
      } else {
        if (ui.paletteOpen) ui.setPaletteOpen(false);
        void navigate({ to: SHORTCUT_PAGES[id] });
      }
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [disabled, navigate]);
  return null;
}

export function AppShell() {
  const pathname = useRouterState({ select: (s) => s.location.pathname });
  // Only the news reader's id: a tab, a settings section or a dialog in the address leaves the
  // shell alone (it drew the rail, the title bar and the command bar again for each; POLISH4).
  const newsId = useSearch({ strict: false, select: (s) => (s as { news?: string }).news });
  const navigate = useNavigate();
  const { data } = useQuery({ queryKey: ["home-content"], queryFn: () => api.homeContent() });
  const home = pathname === "/";
  const migrationOpen = useUi((s) => s.migrationOpen);
  const setMigrationOpen = useUi((s) => s.setMigrationOpen);
  // First run (account, v1 import, Projects instance) happens in the welcome flow.
  const onboarding = shouldShowOnboarding(usePrefs((s) => s.onboarded));
  const particlesOn = usePrefs((s) => s.particles);
  const seasonsOn = usePrefs((s) => s.seasonTheme);
  // The last run's season until the home content is read, so the first paint is already dressed.
  const { look: season, heroUrl } = useSeason();
  const picture = seasonPicture(heroUrl, season);
  const loaded = data !== undefined;
  const seasonKind = data?.season?.kind;
  const seasonFeast = data?.season?.feast;
  const seasonUntil = data?.season?.until;
  useEffect(() => {
    if (seasonsOn && !loaded) return;
    const now = { kind: seasonKind ?? "none", feast: seasonFeast, until: seasonUntil };
    wearSeason(seasonsOn ? now : undefined, flushSync);
  }, [seasonsOn, loaded, seasonKind, seasonFeast, seasonUntil]);
  useUpdateChecks();
  useDesktopEvents();
  useCleanupReminder();

  return (
    // Clip, not hidden: a hidden box still scrolls, and a field scrolled into view moved the
    // whole window up by the few pixels its content reaches past the bottom (AFK-CLEAR).
    <div className="flex h-dvh w-dvw overflow-clip text-bone-100">
      <PresenceSync />
      <TaskbarProgress />
      <TrayInGame />
      <SelectedAccountMirror />
      <GlobalShortcuts disabled={onboarding} />
      <EventReminders />
      <SeasonClock until={data?.season?.until} />
      <Backdrop
        imageUrl={picture.url}
        srcSet={picture.srcSet}
        variant={home ? "home" : "page"}
        particles={homeParticles(particlesOn, data?.hero.particles ?? "embers", season)}
        palette={season.palette}
        scrim={season.scrim}
        grade={picture.grade}
        pageGrade={picture.pageGrade}
        density={season.density}
      />
      <NavRail />
      <div className="flex min-w-0 flex-1 flex-col">
        <TitleBar />
        {/* One page at a time: the route change is a view transition (router.tsx, styles.css),
            so the leaving page is a picture, not a second React tree rendering the new route. */}
        <main className="page-transition flex min-h-0 flex-1 flex-col">
          <Outlet />
        </main>
        {/* What the season lays along the bar's top edge (`SeasonTrim`): nothing outside one. It
            ends before OYNA, which wears its own. */}
        <div aria-hidden className="pointer-events-none relative z-[21] mr-[236px] h-0">
          <SeasonTrim place="ledge" seed={11} overText={!home} />
        </div>
        <CommandBar />
      </div>
      {onboarding ? <Onboarding /> : null}
      <CommandPalette disabled={onboarding} />
      <ModFlowDialog />
      <JavaPromptDialog />
      {/* "Oyna" while another account's game, or another installation's, runs (PLAY-ACCT). */}
      <GameSwitchDialog />
      <DropHost disabled={onboarding} />
      <ScreenshotNotice />
      <WhatsNew />
      <PackNotesDialog />
      <MandatoryUpdate />
      <MigrationDialog open={migrationOpen} onOpenChange={setMigrationOpen} />
      <ImportHost onboarding={onboarding} />
      {/* "Resmî paketi kur" when an action needed the deleted official pack (LIB1). */}
      <OfficialOfferDialog />
      <NewsReader
        newsId={newsId}
        onClose={() =>
          void navigate({
            to: ".",
            search: (prev: Record<string, unknown>) => ({ ...prev, news: undefined }),
          })
        }
      />
    </div>
  );
}
