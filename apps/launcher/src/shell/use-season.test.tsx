// @vitest-environment happy-dom
// SEASON-2220: the season's look follows the home content, and the player's "Sezon Teması".

import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import { act, cleanup, renderHook } from "@testing-library/react";
import type { ReactNode } from "react";
import { afterEach, describe, expect, it } from "vitest";
import type { HomeContent } from "@/lib/api/types";
import { usePrefs } from "@/stores/prefs";
import { useSeason } from "./use-season";

function dressed(content: Partial<HomeContent>) {
  const client = new QueryClient({ defaultOptions: { queries: { staleTime: Infinity } } });
  client.setQueryData(["home-content"], { hero: { imageUrl: "hero.webp" }, ...content });
  const wrapper = ({ children }: { children: ReactNode }) => (
    <QueryClientProvider client={client}>{children}</QueryClientProvider>
  );
  return renderHook(() => useSeason(), { wrapper }).result;
}

afterEach(() => {
  cleanup();
  usePrefs.setState({ seasonTheme: true });
});

describe("the window's season", () => {
  it("is the home content's", () => {
    expect(dressed({ season: { kind: "winter" } }).current.look.skin).toBe("winter");
    expect(dressed({}).current.look.skin).toBeUndefined();
  });

  it("is the brand's own look while the player has seasons off", () => {
    const season = dressed({ season: { kind: "holiday", feast: "ramadan" } });
    expect(season.current.look.skin).toBe("ramadan");
    act(() => usePrefs.setState({ seasonTheme: false }));
    expect(season.current.look.skin).toBeUndefined();
    expect(season.current.look.pageGrade).toBeUndefined();
    act(() => usePrefs.setState({ seasonTheme: true }));
    expect(season.current.look.skin).toBe("ramadan");
  });
});
