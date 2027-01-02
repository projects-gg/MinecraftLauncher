// "Premium Club Gerekli" (CREW-CAPE) for a leader or a moderator whose crew has no right to a cape yet:
// what is needed, the price, and the way to buy it. The payment is made on mc.projects.gg in the
// browser; the membership goes to the player's Discord account, so that comes first. Nothing polls: the
// service says when the payment is confirmed (the player's badges change), and coming back to the
// launcher asks once.
import { Button, toast } from "@pl/ui";
import { useQuery, useQueryClient } from "@tanstack/react-query";
import { useEffect, useState } from "react";
import { useTranslation } from "react-i18next";
import { formatPrice } from "@/features/afk/cloud/status";
import { capesApi } from "@/lib/api/capes-api";
import { attempt } from "../actions";
import { DiscordMark } from "../discord-button";
import { openLinkedAccounts } from "../identity-store";

export const CLUB_KEY = ["premium-club"] as const;

export function ClubOffer({ marks, asleep }: { marks: string; asleep: boolean }) {
  const { t } = useTranslation();
  const queryClient = useQueryClient();
  const [busy, setBusy] = useState(false);
  const { data: club, refetch } = useQuery({
    queryKey: [...CLUB_KEY, marks],
    queryFn: () => capesApi.club(),
    staleTime: 0,
    retry: 1,
    refetchOnWindowFocus: false,
    placeholderData: (before) => before,
  });

  const paying = club?.paying === true;
  useEffect(() => {
    if (!paying) return;
    const ask = () => void refetch();
    window.addEventListener("focus", ask);
    return () => window.removeEventListener("focus", ask);
  }, [paying, refetch]);

  // In the club now: the crew's page asks again and shows the picker.
  const member = club?.member === true;
  useEffect(() => {
    if (!member) return;
    void queryClient.invalidateQueries({ queryKey: ["crew-cape"] });
  }, [member, queryClient]);

  const buy = async () => {
    setBusy(true);
    const opened = await attempt(() => capesApi.buyClub());
    setBusy(false);
    if (opened === undefined) return;
    toast(t("crewCape.club.opened"));
    void refetch();
  };

  const sale = club && !club.member && club.priceKurus !== null ? club : null;
  const line = !sale
    ? null
    : !sale.discord
      ? t("crewCape.club.needsDiscord")
      : paying
        ? t("crewCape.club.waiting")
        : t("crewCape.club.goesTo");
  return (
    <div>
      <p className="text-[13.5px] font-medium text-bone-100">{t("crewCape.club.title")}</p>
      <p className="mt-0.5 text-[12.5px] leading-snug text-ash-400">
        {asleep ? t("crewCape.club.asleep") : t("crewCape.club.why")}
        {line ? ` ${line}` : null}
      </p>
      {sale ? (
        <div className="mt-3 flex flex-wrap items-center gap-x-3 gap-y-2">
          {sale.discord ? (
            <Button size="sm" variant="secondary" disabled={busy} onClick={() => void buy()}>
              {paying ? t("crewCape.club.again") : t("crewCape.club.buy")}
            </Button>
          ) : (
            <Button
              size="sm"
              variant="secondary"
              icon={<DiscordMark height={11} />}
              onClick={openLinkedAccounts}
            >
              {t("crewCape.club.linkDiscord")}
            </Button>
          )}
          <span className="text-[13.5px] font-medium text-bone-50 tabular-nums">
            {t("crewCape.club.price", {
              price: formatPrice(String((sale.priceKurus ?? 0) / 100)),
            })}
          </span>
        </div>
      ) : null}
    </div>
  );
}
