// @vitest-environment happy-dom
// AFK-PAGE: an account's page over the preview's accounts: the way in and back, the tabs, the login
// question of "Şifreyi Düzeltin", edits that wait, and streams that end with their tab.
import { toast } from "@pl/ui";
import { act, cleanup, fireEvent, screen, waitFor, within } from "@testing-library/react";
import { afterEach, beforeAll, beforeEach, describe, expect, it, vi } from "vitest";
import { api } from "@/lib/api";
import i18n from "@/lib/i18n";
import { cloudApi } from "../cloud/api";
import { draftKey, useAfkDrafts } from "../settings/drafts";
import { at, heading, open, press, question, quietAnimations, tab } from "./page-harness";

vi.hoisted(() => window.history.replaceState(null, "", "/?cloud=accounts&feat=on&plus=on"));

const t = i18n.t.bind(i18n);
const DESKTOP = "/afk/here/afk1";

beforeAll(quietAnimations);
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

  it("saves with Ctrl+S, and a refused save opens the question to fix", async () => {
    const save = vi.spyOn(api, "afkSaveSettings");
    open("/afk", DESKTOP);
    await heading("KasaBekcisi");
    fireEvent.click(await question(t("setup.other")));
    press(await screen.findByRole("switch", { name: t("afkSettings.server.autoStart") }));
    await screen.findByRole("region", { name: t("afkPanel.barLabel") });
    save.mockResolvedValueOnce({ status: "invalid", issues: ["invalidServerHost"] });
    const keys = { key: "s", ctrlKey: true };
    fireEvent.keyDown(document.body, keys);
    const server = await question(t("setup.account.questions.server"));
    await waitFor(() => expect(server.getAttribute("aria-expanded")).toBe("true"));
    // The caret waits in the field to fix.
    await waitFor(() => expect(document.activeElement?.getAttribute("aria-invalid")).toBe("true"));
    expect(draftKey("desktop", "afk1") in useAfkDrafts.getState().held).toBe(true);
    // Any edit takes the service's mark away; the next save goes through and nothing waits.
    fireEvent.click(await question(t("setup.other")));
    press(await screen.findByRole("switch", { name: t("afkSettings.sections.antiAfk") }));
    fireEvent.keyDown(document.body, keys);
    await waitFor(() => expect(save).toHaveBeenCalledTimes(2));
    await waitFor(() =>
      expect(draftKey("desktop", "afk1") in useAfkDrafts.getState().held).toBe(false),
    );
  });

  it("opens from anywhere on its card, but not from the card's buttons", async () => {
    vi.spyOn(cloudApi, "restart").mockResolvedValue(undefined as never);
    const router = open("/afk");
    const name = await screen.findByRole("button", { name: "TarlaBot_1" });
    const card = name.closest(".glass") as HTMLElement;
    const [action] = within(card)
      .getAllByRole("button")
      .filter((button) => button !== name);
    if (!action) throw new Error("the card has its buttons");
    fireEvent.click(action);
    expect(at(router)).toBe("/afk");
    fireEvent.click(card);
    await heading("TarlaBot_1");
    expect(at(router)).toBe("/afk/here/afk2");
  });

  it("opens an account of both places where its card speaks for it", async () => {
    const router = open("/afk");
    const name = await screen.findByRole("button", { name: "Madenci07" });
    fireEvent.click(name.closest(".glass") as HTMLElement);
    await heading("Madenci07");
    expect(at(router)).toBe("/afk/cloud/a_7KQ2MZ3P9TW4XB1C");
    // The copy on this computer is one press away.
    const places = screen.getByRole("radiogroup", { name: t("afkPage.place.label") });
    press(within(places).getByRole("radio", { name: t("afkPage.place.here") }));
    await waitFor(() => expect(at(router)).toBe("/afk/here/afk3"));
  });

  it("reaches what waits in AFK+ with one press on the card", async () => {
    const router = open("/afk");
    const line = await screen.findByRole("button", {
      name: t("afkPlus.card.openLabel", { name: "Firtina_AFK" }),
    });
    expect(line.textContent).toContain(t("afkPlus.card.approvals", { count: 4 }));
    press(line);
    await heading("Firtina_AFK");
    expect(router.state.location.search).toMatchObject({ tab: "plus" });
    await screen.findByRole("heading", { name: t("afkPlus.audit.approvalsTitle") });
  });

  it("keeps a new login line where it was put, also after another tab", async () => {
    open("/afk", DESKTOP);
    await heading("KasaBekcisi");
    const login = () => question(t("setup.account.questions.login"));
    fireEvent.click(await login());
    press(await screen.findByRole("button", { name: t("setup.account.loginAdd") }));
    const fields = await screen.findAllByRole("textbox");
    const field = fields.find((one) => (one as HTMLInputElement).value === "");
    if (!field) throw new Error("the new line has a field");
    // Nothing in it says it logs in: only where it was added does.
    fireEvent.change(field, { target: { value: "/lobi" } });
    press(await tab(t("afkPage.tabs.live")));
    await screen.findByRole("textbox");
    press(await tab(t("afkPage.tabs.settings")));
    expect((await login()).getAttribute("aria-expanded")).toBe("true");
    expect(await screen.findByDisplayValue("/lobi")).toBeTruthy();
    const join = await question(t("setup.account.questions.join"));
    expect(join.textContent).not.toContain("/lobi");
  });

  it("says a save failed once its tab is left, and the edits wait", async () => {
    let refuse = (_: Error) => {};
    vi.spyOn(api, "afkSaveSettings").mockReturnValueOnce(
      new Promise((_, reject) => {
        refuse = reject;
      }),
    );
    const said = vi.spyOn(toast, "error");
    open("/afk", DESKTOP);
    await heading("KasaBekcisi");
    fireEvent.click(await question(t("setup.other")));
    press(await screen.findByRole("switch", { name: t("afkSettings.server.autoStart") }));
    await screen.findByRole("region", { name: t("afkPanel.barLabel") });
    fireEvent.keyDown(document.body, { key: "s", ctrlKey: true });
    press(await tab(t("afkPage.tabs.live")));
    await waitFor(() =>
      expect(screen.queryByRole("region", { name: t("afkPanel.barLabel") })).toBeNull(),
    );
    await act(async () => refuse(new Error("disk")));
    await waitFor(() =>
      expect(said).toHaveBeenCalledWith(
        t("afkPanel.unsaved.title", { name: "KasaBekcisi" }),
        expect.anything(),
      ),
    );
    expect(draftKey("desktop", "afk1") in useAfkDrafts.getState().held).toBe(true);
  });

  it("puts the keyboard on the page's title, and back on the card it came from", async () => {
    open("/afk");
    const card = await screen.findByRole("button", { name: "TarlaBot_1" });
    fireEvent.click(card);
    const title = await heading("TarlaBot_1");
    await waitFor(() => expect(document.activeElement).toBe(title));
    fireEvent.keyDown(document.body, { key: "Escape" });
    await heading(t("afk.title"));
    await waitFor(() =>
      expect(document.activeElement).toBe(screen.getByRole("button", { name: "TarlaBot_1" })),
    );
  });

  it("counts on the AFK+ tab what waits in it, the same on every tab", async () => {
    open("/afk", "/afk/cloud/a_5RT8KQ2MZ7WD4XB9");
    await heading("Firtina_AFK");
    const count = async () => (await tab(t("afkPlus.name"))).textContent?.replace(/\D/g, "");
    await waitFor(async () => expect(Number(await count())).toBeGreaterThan(4));
    const before = await count();
    press(await tab(t("afkPlus.name")));
    await screen.findByRole("heading", { name: t("afkPlus.audit.approvalsTitle") });
    await waitFor(async () => expect(await count()).toBe(before));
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
