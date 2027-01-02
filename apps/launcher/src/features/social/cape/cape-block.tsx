// "Ekip Pelerini" on the crew page (CREW-CAPE; Studio's switch): the crew's cape and, for each member,
// putting it on. The leader and the moderators choose it in the picker once one of them is in Premium
// Club; until then the block says so, shows a few designs in the crew's own colours and sells the
// membership (club-offer.tsx). A member of a crew without a cape sees no block.
import { Button, cn, Skeleton } from "@pl/ui";
import { useQuery, useQueryClient } from "@tanstack/react-query";
import { useMemo, useState } from "react";
import { useTranslation } from "react-i18next";
import { useAccountsUi } from "@/features/accounts/store";
import { announce } from "@/features/accounts/use-accounts";
import { capeFront } from "@/features/skins/skin-art";
import { type CrewCape, capesApi } from "@/lib/api/capes-api";
import type { SocialTeam } from "@/lib/api/social-types";
import { attempt } from "../actions";
import { useSocialUi } from "../store";
import { CapeDialog } from "./cape-dialog";
import { ClubOffer } from "./club-offer";

/** The designs the block shows a crew that cannot pick yet. */
const SAMPLES = 7;

/** A cape's outside, pixel-sharp; `className` gives the height. */
function CapeArt({ picture, className }: { picture: string; className?: string }) {
  return (
    <span
      aria-hidden
      className={cn("aspect-[10/16] shrink-0 rounded-[3px] bg-obsidian-950/70", className)}
      style={capeFront(picture)}
    />
  );
}

export function CrewCapes({ team }: { team: SocialTeam }) {
  const { t } = useTranslation();
  const queryClient = useQueryClient();
  const [picking, setPicking] = useState(false);
  const [busy, setBusy] = useState(false);
  const look = useMemo(
    () => ({ color: team.color, emblem: team.emblem }),
    [team.color, team.emblem],
  );
  // A membership bought or ended shows as a badge of the player: asked again then, and when their
  // role changes.
  const marks = useSocialUi((s) =>
    [...(s.view.me?.marks ?? []), ...(s.view.me?.marksHidden ?? [])].sort().join(),
  );
  const key = ["crew-cape", team.id, look, team.role, team.moderator, marks];
  const { data: cape, isPending } = useQuery({
    queryKey: key,
    queryFn: () => capesApi.crew(team.id, look),
    staleTime: 30_000,
    retry: 1,
    refetchOnWindowFocus: false,
    placeholderData: (before) => before,
  });
  const mayChoose = team.role === "founder" || team.moderator;
  const locked = cape ? cape.may && !cape.entitled : false;
  const { data: designs } = useQuery({
    queryKey: ["crew-cape-designs", look],
    queryFn: () => capesApi.designs(look),
    enabled: locked && cape?.cape === null,
    staleTime: 5 * 60_000,
    retry: 1,
    refetchOnWindowFocus: false,
  });

  if (!cape) {
    return isPending && mayChoose ? (
      <Block title={t("crewCape.title")}>
        <Skeleton className="h-4 w-36" />
        <Skeleton className="mt-2 h-3 w-full" />
      </Block>
    ) : null;
  }
  if (!cape.cape && !cape.may) return null;

  const keep = (next: CrewCape) => queryClient.setQueryData(key, next);
  const wear = async (on: boolean) => {
    setBusy(true);
    const next = await attempt(() => capesApi.wear(team.id, look, on));
    setBusy(false);
    if (!next) return;
    keep(next);
    announce(on ? t("crewCape.worn") : t("crewCape.takenOff"));
  };
  const asleep = cape.cape !== null && !cape.entitled;

  return (
    <Block title={t("crewCape.title")}>
      {cape.cape && cape.picture ? (
        <div className="flex gap-4">
          <CapeArt picture={cape.picture} className={cn("h-24", asleep && "opacity-45")} />
          <div className="flex min-w-0 flex-1 flex-col">
            <p className="truncate text-[13.5px] font-medium text-bone-100">
              {cape.name ?? t("crewCape.own.name")}
            </p>
            <p className="mt-0.5 text-[12.5px] leading-snug text-ash-400">
              {asleep
                ? t(cape.may ? "crewCape.hidden" : "crewCape.club.asleep")
                : cape.gameName
                  ? t("crewCape.seen")
                  : t("crewCape.needsAccount")}
            </p>
            <div className="mt-auto flex flex-wrap gap-2 pt-3">
              {asleep ? null : cape.gameName ? (
                <Button
                  size="sm"
                  variant="secondary"
                  disabled={busy}
                  onClick={() => void wear(!cape.worn)}
                >
                  {cape.worn ? t("crewCape.takeOff") : t("crewCape.wear")}
                </Button>
              ) : (
                <Button
                  size="sm"
                  variant="secondary"
                  onClick={(event) => {
                    const accounts = useAccountsUi.getState();
                    accounts.openCenter({ from: event.currentTarget });
                    accounts.wantLinkRow(true);
                  }}
                >
                  {t("crewCape.linkAccount")}
                </Button>
              )}
              {cape.may && cape.entitled ? (
                <Button size="sm" variant="ghost" onClick={() => setPicking(true)}>
                  {t("crewCape.change")}
                </Button>
              ) : null}
            </div>
          </div>
        </div>
      ) : cape.entitled ? (
        <div className="flex flex-wrap items-center justify-between gap-x-4 gap-y-3">
          <p className="min-w-0 flex-1 basis-52 text-[12.5px] leading-snug text-ash-400">
            {t("crewCape.empty")}
          </p>
          <Button size="sm" variant="secondary" onClick={() => setPicking(true)}>
            {t("crewCape.pick")}
          </Button>
        </div>
      ) : null}

      {locked ? (
        <>
          {cape.cape === null ? (
            // The height is kept while they load: nothing under it moves.
            <div className="mb-3.5 flex h-[72px] gap-2.5 overflow-hidden">
              {designs?.slice(0, SAMPLES).map((design) => (
                <CapeArt key={design.id} picture={design.picture} className="h-full" />
              ))}
            </div>
          ) : (
            <div aria-hidden className="my-3.5 h-px bg-white/8" />
          )}
          <ClubOffer marks={marks} asleep={asleep} />
        </>
      ) : null}

      {cape.may ? (
        <CapeDialog
          open={picking}
          onOpenChange={setPicking}
          team={team}
          look={look}
          cape={cape}
          onCape={keep}
        />
      ) : null}
    </Block>
  );
}

function Block({ title, children }: { title: string; children: React.ReactNode }) {
  return (
    <section className="mt-5">
      <h3 className="mb-2.5 px-4 text-[13px] font-semibold text-ash-300">{title}</h3>
      <div className="rounded-[var(--radius-panel)] bg-obsidian-950/40 px-4 py-3.5 ring-1 ring-white/8">
        {children}
      </div>
    </section>
  );
}
