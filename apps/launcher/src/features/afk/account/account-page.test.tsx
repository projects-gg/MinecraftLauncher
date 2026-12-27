// @vitest-environment happy-dom
// AFK-PAGE: an account's page over the preview's accounts: the way in and back, the tabs, the login
// question of "Şifreyi Düzeltin", edits that wait, and streams that end with their tab.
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
import { act, cleanup, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, beforeAll, beforeEach, describe, expect, it, vi } from "vitest";
import i18n from "@/lib/i18n";
import { AfkLayout } from "../afk-layout";
import { AfkPage } from "../afk-page";
import { cloudApi } from "../cloud/api";
import { draftKey, useAfkDrafts } from "../settings/drafts";
import { AccountPage } from "./account-page";
import { accountSearch } from "./search";

vi.hoisted(() => window.history.replaceState(null, "", "/?cloud=accounts&feat=on&plus=on"));

const t = i18n.t.bind(i18n);
const DESKTOP = "/afk/here/afk1";

// happy-dom rejects a cancelled animation's `finished` (motion's own, at unmount) and nobody
// listens there (as afk-console.test.tsx).
const cancel = Animation.prototype.cancel;
beforeAll(() => {
  Animation.prototype.cancel = function (this: Animation) {
    this.finished.catch(() => undefined);
    cancel.call(this);
  };
});

function open(...entries: string[]) {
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

const at = (router: ReturnType<typeof open>) => router.state.location.pathname;
const heading = (name: string) => screen.findByRole("heading", { level: 1, name });
const tab = (name: string) => screen.findByRole("tab", { name: new RegExp(`^${name}`) });
const question = (name: string) =>
  screen.findByRole("button", { name: (label) => label.startsWith(name) });
const press = (element: HTMLElement) => {
  fireEvent.pointerDown(element);
  fireEvent.mouseDown(element);
  fireEvent.focus(element);
  fireEvent.click(element);
};

beforeEach(() => useAfkDrafts.setState({ held: {} }));
afterEach(() => {
  cleanup();
  vi.restoreAllMocks();
});

describe("an AFK account's page", () => {
  it("goes back to the list with Escape, out of a field first", async () => {
    const router = open("/afk", DESKTOP);
    await heading("KasaBekcisi");
    press(await tab(t("afkPage.tabs.live")));
    const field = await screen.findByRole("textbox");
    act(() => field.focus());
    fireEvent.keyDown(field, { key: "Escape" });
    expect(document.activeElement).not.toBe(field);
    expect(at(router)).toBe(DESKTOP);
    fireEvent.keyDown(document.body, { key: "Escape" });
    await heading(t("afk.title"));
    expect(at(router)).toBe("/afk");
  });

  it("leaves for the list when the account is not there, and for an unknown place", async () => {
    const gone = open("/afk/here/nobody");
    await waitFor(() => expect(at(gone)).toBe("/afk"));
    cleanup();
    const unknown = open("/afk/elsewhere/afk1");
    await waitFor(() => expect(at(unknown)).toBe("/afk"));
  });

  it("keeps the tab for another account, and one step back still means the list", async () => {
    const router = open("/afk", `${DESKTOP}?tab=live`);
    await heading("KasaBekcisi");
    const others = screen.getByRole("navigation", { name: t("afkPage.others") });
    press(within(others).getByRole("button", { name: "TarlaBot_1" }));
    await heading("TarlaBot_1");
    expect(router.state.location.search).toMatchObject({ tab: "live" });
    act(() => router.history.back());
    await heading(t("afk.title"));
  });

  it("opens the login question for a refused password, once", async () => {
    const router = open(`${DESKTOP}?fix=login`);
    await heading("KasaBekcisi");
    const row = await question(t("setup.account.questions.login"));
    expect(row.getAttribute("aria-expanded")).toBe("true");
    await waitFor(() => expect(router.state.location.search).not.toHaveProperty("fix", "login"));
    expect(at(router)).toBe(DESKTOP);
  });

  it("holds edits while another tab or the list is open", async () => {
    const router = open("/afk", DESKTOP);
    await heading("KasaBekcisi");
    fireEvent.click(await question(t("setup.other")));
    press(await screen.findByRole("switch", { name: t("afkSettings.server.autoStart") }));
    const held = () => draftKey("desktop", "afk1") in useAfkDrafts.getState().held;
    await waitFor(() => expect(held()).toBe(true));
    press(await tab(t("afkPage.tabs.live")));
    await screen.findByRole("textbox");
    press(await tab(t("afkPage.tabs.settings")));
    const bar = await screen.findByRole("region", { name: t("afkPanel.barLabel") });
    expect(within(bar).getByText(t("afkSettings.dirty"))).toBeTruthy();
    fireEvent.keyDown(document.body, { key: "Escape" });
    await heading(t("afk.title"));
    expect(at(router)).toBe("/afk");
    expect(held()).toBe(true);
  });

  it("ends a cloud account's stream with its tab", async () => {
    const watch = vi.spyOn(cloudApi, "watch");
    const unwatch = vi.spyOn(cloudApi, "unwatch");
    const [first] = (await cloudApi.overview()).overview.accounts;
    if (!first) throw new Error("the preview has cloud accounts");
    open("/afk", `/afk/cloud/${first.id}?tab=live`);
    await heading(first.name);
    await waitFor(() => expect(watch).toHaveBeenCalledWith(first.id));
    expect(unwatch).not.toHaveBeenCalled();
    press(await tab(t("afkPage.tabs.settings")));
    await waitFor(() => expect(unwatch).toHaveBeenCalledWith(first.id));
  });
});
