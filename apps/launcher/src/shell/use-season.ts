import { useQuery } from "@tanstack/react-query";
import { api } from "@/lib/api";
import { heroArt } from "@/lib/hero-art";
import { firstSeason, type SeasonLook, seasonLook } from "@/lib/season";

/**
 * The season's look and Home's picture, from the home content (one shared read). Until that is
 * here it is the last run's season, so the first paint is already dressed.
 */
export function useSeason(): { look: SeasonLook; heroUrl: string } {
  const { data } = useQuery({ queryKey: ["home-content"], queryFn: () => api.homeContent() });
  return {
    look: seasonLook(data ? data.season?.kind : firstSeason),
    heroUrl: data?.hero.imageUrl ?? heroArt,
  };
}
