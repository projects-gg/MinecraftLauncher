// The AFK routes of the app over the preview's accounts, for the tests of the account's page.
import { TooltipProvider } from "@pl/ui";
import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import {
  createMemoryHistory,
  createRootRoute,
  createRoute,
  createRouter,
  Outlet,
  RouterProvider,
} from "@tanstack/react-router";
import { fireEvent, render, screen } from "@testing-library/react";
import { AfkLayout } from "../afk-layout";
import { AfkPage } from "../afk-page";
import { AccountPage } from "./account-page";
import { accountSearch } from "./search";

// happy-dom rejects a cancelled animation's `finished` (motion's own, at unmount) and nobody
// listens there (as afk-console.test.tsx).
const cancel = Animation.prototype.cancel;
export function quietAnimations() {
  Animation.prototype.cancel = function (this: Animation) {
    this.finished.catch(() => undefined);
    cancel.call(this);
  };
}

export function open(...entries: string[]) {
  const root = createRootRoute({ component: Outlet });
  const home = createRoute({ getParentRoute: () => root, path: "/", component: () => null });
  const afk = createRoute({ getParentRoute: () => root, path: "/afk", component: AfkLayout });
  const list = createRoute({ getParentRoute: () => afk, path: "/", component: AfkPage });
  const account = createRoute({
    getParentRoute: () => afk,
    path: "$place/$accountId",
    validateSearch: accountSearch,
    component: AccountPage,
  });
  const router = createRouter({
    routeTree: root.addChildren([home, afk.addChildren([list, account])]),
    history: createMemoryHistory({ initialEntries: entries }),
  });
  const client = new QueryClient({ defaultOptions: { queries: { retry: false } } });
  render(
    <QueryClientProvider client={client}>
      <TooltipProvider>
        {/* biome-ignore lint/suspicious/noExplicitAny: the app's router type, not this small one */}
        <RouterProvider router={router as any} />
      </TooltipProvider>
    </QueryClientProvider>,
  );
  return router;
}

export const at = (router: ReturnType<typeof open>) => router.state.location.pathname;
export const heading = (name: string) => screen.findByRole("heading", { level: 1, name });
export const tab = (name: string) => screen.findByRole("tab", { name: new RegExp(`^${name}`) });
export const question = (name: string) =>
  screen.findByRole("button", { name: (label) => label.startsWith(name) });
export const press = (element: HTMLElement) => {
  fireEvent.pointerDown(element);
  fireEvent.mouseDown(element);
  fireEvent.focus(element);
  fireEvent.click(element);
};
