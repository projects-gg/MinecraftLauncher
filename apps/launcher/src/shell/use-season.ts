import { useQuery } from "@tanstack/react-query";
import { api } from "@/lib/api";
import { heroArt } from "@/lib/hero-art";
import { firstSeason, lookOf, type SeasonLook } from "@/lib/season";
import { usePrefs } from "@/stores/prefs";

/**
 * The season's look and Home's picture, from the home content (one shared read). Until that is
 * here it is the last run's season, so the first paint is already dressed. The brand's own look
 * while the player has "Sezon Teması" off.
 */
export function useSeason(): { look: SeasonLook; heroUrl: string } {
  const { data } = useQuery({ queryKey: ["home-content"], queryFn: () => api.homeContent() });
  const on = usePrefs((s) => s.seasonTheme);
  const season = data ? data.season : firstSeason;
  return {
    look: lookOf(on ? season : undefined),
    heroUrl: data?.hero.imageUrl ?? heroArt,
  };
}
