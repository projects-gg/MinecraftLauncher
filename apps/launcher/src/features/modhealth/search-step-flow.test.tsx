// @vitest-environment happy-dom
// CRASH-HEAL: the search step follows the search as its starts end (REL-2214: the dialog kept the
// first start's mods after the search had moved on). Each start that ends bumps the flow's search
// tick (the launch's `crashSearch` and `exited` events); the step reads the search again, with
// no window focus needed, and shows the next start, then the mod found.
import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import { act, renderHook, waitFor } from "@testing-library/react";
import type { ReactNode } from "react";
import { afterEach, describe, expect, it, vi } from "vitest";
import { api, type CrashSearch } from "@/lib/api";
import "@/lib/i18n";
import { useModFlow } from "./flow";
import { useSearchStep } from "./search-step";

function round(
  starts: number,
  last: CrashSearch["last"],
  outcome: CrashSearch["outcome"] = null,
): CrashSearch {
  return {
    starts,
    left: outcome ? 0 : 3 - starts,
    total: 8,
    suspects: outcome ? 1 : 8 >> starts,
    aside: outcome ? [] : ["Wakes", "Continuity"],
    asideCount: outcome ? 0 : 8 >> (starts + 1),
    last,
    outcome,
  };
}

function setup() {
  const client = new QueryClient({ defaultOptions: { queries: { retry: false } } });
  const wrapper = ({ children }: { children: ReactNode }) => (
    <QueryClientProvider client={client}>{children}</QueryClientProvider>
  );
  const noop = () => {};
  return renderHook(
    () =>
      useSearchStep({
        step: { kind: "search" },
        instanceId: "projects",
        session: 1,
        playStart: noop,
        play: noop,
        close: noop,
        back: noop,
        reinstall: noop,
      }),
    { wrapper },
  );
}

describe("the search step as its starts end", () => {
  afterEach(() => vi.restoreAllMocks());

  it("shows the next start, then the mod found, without a focus change", async () => {
    const state = vi.spyOn(api.modHealth, "searchState").mockResolvedValue(round(1, "opened"));
    const { result } = setup();
    await waitFor(() => expect(result.current?.titleKey).toBe("search:run:1:opened"));

    // The second start crashed the same way: the launch says so, the step reads it again.
    state.mockResolvedValue(round(2, "crashed"));
    act(() => useModFlow.getState().searchChanged());
    await waitFor(() => expect(result.current?.titleKey).toBe("search:run:2:crashed"));

    // The last start opened: what it found shows at once.
    state.mockResolvedValue(
      round(3, "opened", { kind: "found", name: "Wakes", needing: ["Wakes Addon"] }),
    );
    act(() => useModFlow.getState().searchChanged());
    await waitFor(() => expect(result.current?.titleKey).toBe("search:found"));
    expect(state).toHaveBeenCalledTimes(3);
  });

  it("shows when the crash is not in the player's mods", async () => {
    const state = vi.spyOn(api.modHealth, "searchState").mockResolvedValue(round(0, null));
    const { result } = setup();
    await waitFor(() => expect(result.current?.titleKey).toBe("search:run:0:none"));
    state.mockResolvedValue(round(1, "crashed", { kind: "notInMods" }));
    act(() => useModFlow.getState().searchChanged());
    await waitFor(() => expect(result.current?.titleKey).toBe("search:notInMods"));
  });
});
