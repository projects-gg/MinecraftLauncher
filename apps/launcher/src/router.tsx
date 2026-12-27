import { observeSkippedViewTransitions } from "@pl/ui";
import {
  createRootRoute,
  createRoute,
  createRouter,
  lazyRouteComponent,
} from "@tanstack/react-router";
import { accountSearch } from "./features/afk/account/search";
import { HomePage } from "./features/home/home-page";
import { createHashRouteHistory } from "./lib/hash-history";
import { AppShell } from "./shell/app-shell";

// Pages other than Home load when first opened, or as the pointer heads for their link
// (`defaultPreload: "intent"`): the start reads only what Home needs (LIGHT).
const LibraryPage = lazyRouteComponent(
  () => import("./features/library/library-page"),
  "LibraryPage",
);
const InstancePage = lazyRouteComponent(
  () => import("./features/library/instance-page"),
  "InstancePage",
);
const NewsPage = lazyRouteComponent(() => import("./features/news/news-page"), "NewsPage");
const AfkLayout = lazyRouteComponent(() => import("./features/afk/routes"), "AfkLayout");
const AfkPage = lazyRouteComponent(() => import("./features/afk/routes"), "AfkPage");
const AfkAccountPage = lazyRouteComponent(() => import("./features/afk/routes"), "AccountPage");
const SettingsPage = lazyRouteComponent(
  () => import("./features/settings/settings-page"),
  "SettingsPage",
);

interface RootSearch {
  /** Open news article overlay (works on every page, also for projects:// deep links). */
  news?: string;
}

const rootRoute = createRootRoute({
  component: AppShell,
  validateSearch: (search: Record<string, unknown>): RootSearch => ({
    news: typeof search.news === "string" ? search.news : undefined,
  }),
});

const homeRoute = createRoute({ getParentRoute: () => rootRoute, path: "/", component: HomePage });

const libraryRoute = createRoute({
  getParentRoute: () => rootRoute,
  path: "/library",
  validateSearch: (
    search: Record<string, unknown>,
  ): { create?: boolean; source?: "import" | "sets" } => ({
    create: search.create === true || search.create === "true" ? true : undefined,
    // The create dialog opens on its file import ("İçe aktar") or its ready-made sets.
    source: search.source === "import" || search.source === "sets" ? search.source : undefined,
  }),
  component: LibraryPage,
});

const instanceRoute = createRoute({
  getParentRoute: () => rootRoute,
  path: "/library/$instanceId",
  validateSearch: (
    search: Record<string, unknown>,
  ): {
    tab?: string;
    browse?: string;
    log?: string;
    focus?: string;
    switchTo?: string;
    versions?: "pick";
  } => ({
    tab: typeof search.tab === "string" ? search.tab : undefined,
    // Modrinth browser for "mod" | "resourcePack" | "shaderPack".
    browse: typeof search.browse === "string" ? search.browse : undefined,
    // Logs tab: the captured session to show first (the crash dialog's "show log").
    log: typeof search.log === "string" ? search.log : undefined,
    // Settings tab: the group the command palette came for ("graphics" | "memory"); mod center:
    // its sets ("sets", the crash dialog's set update). Taken once.
    focus: typeof search.focus === "string" ? search.focus : undefined,
    // PACK-OFFER: the version dialog opens on this Minecraft version (the official pack's offer
    // after a version picked by hand). Taken once.
    switchTo:
      typeof search.switchTo === "string" && /^[A-Za-z0-9._-]{1,40}$/.test(search.switchTo)
        ? search.switchTo
        : undefined,
    // VER-MISS: the version list opens (a launch's "Sürümü Değiştir"). Taken once.
    versions: search.versions === "pick" ? "pick" : undefined,
  }),
  component: InstancePage,
});

const newsRoute = createRoute({
  getParentRoute: () => rootRoute,
  path: "/news",
  component: NewsPage,
});

const afkRoute = createRoute({
  getParentRoute: () => rootRoute,
  path: "/afk",
  component: AfkLayout,
});

const afkListRoute = createRoute({
  getParentRoute: () => afkRoute,
  path: "/",
  component: AfkPage,
});

// One account's page (AFK-PAGE): `here` for this computer's, `cloud` for a 7/24 Bulut one.
const afkAccountRoute = createRoute({
  getParentRoute: () => afkRoute,
  path: "$place/$accountId",
  validateSearch: accountSearch,
  component: AfkAccountPage,
});

const settingsRoute = createRoute({
  getParentRoute: () => rootRoute,
  path: "/settings",
  // `focus`: a row to land on (`Row`'s `setting`, the command palette's settings rows), a plain
  // name, as it goes into a selector.
  validateSearch: (search: Record<string, unknown>): { section?: string; focus?: string } => ({
    section: typeof search.section === "string" ? search.section : undefined,
    focus:
      typeof search.focus === "string" && /^[a-z][a-z-]{0,39}$/.test(search.focus)
        ? search.focus
        : undefined,
  }),
  component: SettingsPage,
});

const routeTree = rootRoute.addChildren([
  homeRoute,
  libraryRoute,
  instanceRoute,
  newsRoute,
  afkRoute.addChildren([afkListRoute, afkAccountRoute]),
  settingsRoute,
]);

interface LocationChange {
  fromLocation?: unknown;
  pathChanged: boolean;
}

/**
 * Page changes cross-fade as a view transition of type "page" (styles.css): the browser keeps a
 * picture of the leaving page, so only the new page is ever mounted. Not for search-only changes
 * (tabs, the news overlay, settings sections) or the first render, which animate on their own,
 * and not while a dialog, sheet or menu is open or closing: the page picture is drawn above the
 * rest of the window for the moment it runs, and would cover the overlay's own exit.
 * Engines without view transition types change pages in place.
 */
function pageTransition(): false | { types: (change: LocationChange) => string[] | false } {
  if (typeof document === "undefined" || typeof document.startViewTransition !== "function") {
    return false;
  }
  if (!globalThis.CSS?.supports?.("selector(:active-view-transition-type(a))")) return false;
  return {
    types: ({ fromLocation, pathChanged }) => {
      if (!fromLocation || !pathChanged) return false;
      // A tooltip (a rail link's label, still fading out after the click) does not count.
      const overlay = document.querySelector(
        '[role="dialog"], [role="alertdialog"], [role="menu"], [data-radix-popper-content-wrapper]:not(:has([role="tooltip"]))',
      );
      return overlay ? false : ["page"];
    },
  };
}

// A page change that starts mid-transition skips the older one; its rejection is expected and
// observed (`@pl/ui`), not reported as an uncaught "AbortError: Transition was skipped".
observeSkippedViewTransitions();

// Hash history: the webview serves static files, so deep paths must not hit the asset server.
// The route is read from the hash alone (lib/hash-history.ts): deep links to a tab work on load.
export const router = createRouter({
  routeTree,
  history: createHashRouteHistory(),
  defaultPreload: "intent",
  defaultViewTransition: pageTransition(),
});

declare module "@tanstack/react-router" {
  interface Register {
    router: typeof router;
  }
}
