// @vitest-environment happy-dom
// An account whose AFK+ ended (the owner, 24 Dec 2026: a running account's card and AFK+ tab said
// its state could not be had, and offered to try again): the date it ended, the way back, and what
// is kept, asked only of what the service still answers.
import { cleanup, fireEvent, screen, within } from "@testing-library/react";
import { afterEach, beforeAll, describe, expect, it, vi } from "vitest";
import i18n from "@/lib/i18n";
import { cloudApi } from "../cloud/api";
import { plusApi } from "../cloud/plus/api";
import { at, heading, open, press, quietAnimations, tab } from "./page-harness";

vi.hoisted(() => window.history.replaceState(null, "", "/?cloud=accounts&feat=on&plus=ended"));

const t = i18n.t.bind(i18n);
const ENDED = "/afk/cloud/a_5RT8KQ2MZ7WD4XB9";

beforeAll(quietAnimations);
afterEach(() => {
  cleanup();
  vi.restoreAllMocks();
});

const silent = () => {
  const text = document.body.textContent ?? "";
  // Neither the state that cannot be had, nor a connection to wait for, nor a useless retry.
  expect(text).not.toContain("alınamıyor");
  expect(text).not.toContain("bağlantı");
  expect(text).not.toContain("ulaşılamıyor");
  expect(screen.queryByRole("button", { name: t("common.retry") })).toBeNull();
  expect(screen.queryByRole("button", { name: t("afkPlus.audit.retry") })).toBeNull();
};

describe("an account whose AFK+ ended", () => {
  it("says so on its card in one line, which opens the AFK+ tab", async () => {
    const router = open("/afk");
    const line = await screen.findByRole("button", { name: /^AFK\+ .+ bitti$/ });
    silent();
    press(line);
    await heading("Firtina_AFK");
    expect(at(router)).toBe(ENDED);
    expect(router.state.location.search).toMatchObject({ tab: "plus" });
  });

  it("shows when it ended, one way back and what is kept, and asks for nothing refused", async () => {
    const refused = [
      vi.spyOn(plusApi, "panel"),
      vi.spyOn(plusApi, "quota"),
      vi.spyOn(plusApi, "approvals"),
      vi.spyOn(plusApi, "audit"),
      vi.spyOn(plusApi, "inbox"),
      vi.spyOn(plusApi, "watch"),
    ];
    const site = vi.spyOn(cloudApi, "open").mockResolvedValue(undefined as never);
    open("/afk", `${ENDED}?tab=plus`);
    await screen.findByRole("heading", { level: 2, name: /^AFK\+ .+ bitti$/ });
    const parts = screen.getByRole("navigation", { name: t("afkPlus.panel.sectionsLabel") });
    expect(within(parts).getAllByRole("button")).toHaveLength(4);
    silent();
    for (const part of ["orders", "settings", "report", "feed"]) {
      fireEvent.click(
        within(parts).getByRole("button", { name: t(`afkPlus.panel.sections.${part}`) }),
      );
      silent();
    }
    press(screen.getByRole("button", { name: t("afkPlus.ended.renew") }));
    expect(site).toHaveBeenCalledWith("plusBuy", "a_5RT8KQ2MZ7WD4XB9");
    for (const call of refused) expect(call).not.toHaveBeenCalled();
  });

  it("leaves the tab without a count of what waits", async () => {
    open("/afk", ENDED);
    const plus = await tab("AFK\\+");
    expect(plus.textContent).toBe("AFK+");
  });
});
