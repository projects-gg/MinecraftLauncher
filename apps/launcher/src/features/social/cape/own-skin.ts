// The skin the cape picker's figure wears (CREW-CAPE): the active account's, as the appearance panels
// show it. Asked only while the picker is open.
import { useQuery } from "@tanstack/react-query";
import { useAccounts } from "@/features/accounts/use-accounts";
import {
  useDefaultLook,
  useProjectsSkinOverview,
  useProjectsSkinState,
} from "@/features/projects-skin/queries";
import { api, type SkinVariant } from "@/lib/api";

export interface OwnSkin {
  /** A data URL; null while it is read, and when there is none to show (the cape stands alone). */
  picture: string | null;
  variant: SkinVariant;
}

export function useOwnSkin(): OwnSkin {
  const { data: accounts } = useAccounts();
  const active = accounts?.find((account) => account.active);
  const premium = active?.kind === "microsoft";
  const { data: official } = useQuery({
    queryKey: ["crew-cape", "skin", active?.id],
    queryFn: async () => {
      const { skin } = await api.skins.appearance(active?.id ?? "");
      return skin ? { picture: await api.skins.texture(skin.url), variant: skin.variant } : null;
    },
    enabled: premium,
    staleTime: 5 * 60_000,
    retry: false,
    refetchOnWindowFocus: false,
  });
  const { data: overview } = useProjectsSkinOverview();
  const ours = active?.kind === "offline" && overview?.shown === true;
  const state = useProjectsSkinState(active?.id ?? "", ours);
  const skin = state.data?.skin;
  const bare = ours && !state.isPending && !skin?.picture;
  const { data: usual } = useDefaultLook(active?.id ?? "", bare);
  if (premium) return official ?? NO_SKIN;
  if (skin?.picture) return { picture: skin.picture, variant: skin.variant };
  return usual ?? NO_SKIN;
}

const NO_SKIN: OwnSkin = { picture: null, variant: "classic" };
