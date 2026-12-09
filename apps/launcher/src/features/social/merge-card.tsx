// HESAP-KURTARMA under "Bağlı Hesaplar": a link refused because its way in is on another Projects
// account shows that account (picture, name, when it was opened and last used, its ways in) where
// the link buttons stood. When the player may merge it: what moves into this account and
// "Hesapları Birleştirin", asked once more in a dialog that says what is lost. When not: why, and
// the steps (another way in on that account) or the support channel (staff only). The sealed offer
// never reaches this screen; the backend sends it.
import { Lifebuoy } from "@phosphor-icons/react";
import { Button, Dialog, toast } from "@pl/ui";
import { useQuery } from "@tanstack/react-query";
import { motion } from "motion/react";
import { useState } from "react";
import { useTranslation } from "react-i18next";
import { announce } from "@/features/accounts/use-accounts";
import { supportPlace } from "@/features/help/model";
import { CommunityMark } from "@/features/home/community-links";
import { api } from "@/lib/api";
import type { MergeOffer, MergeResult } from "@/lib/api/social-types";
import { currentLanguage } from "@/lib/i18n";
import { openLink } from "@/lib/links";
import {
  linkedDate,
  mergeBringsLines,
  mergeErrorKey,
  mergeOtherWay,
  mergeWhyKey,
  waysList,
} from "./identity";
import { useIdentityUi } from "./identity-store";
import { rise, useSocialMotion } from "./motion";
import { SocialFace } from "./social-face";

/** The other account: its face, name and handle, its dates and ways in. */
function OtherAccount({ offer }: { offer: MergeOffer }) {
  const { t } = useTranslation();
  const lang = currentLanguage();
  const { account } = offer;
  const created = account.createdOn ? linkedDate(account.createdOn, lang) : null;
  const seen = account.lastSeenOn ? linkedDate(account.lastSeenOn, lang) : null;
  const ways = account.ways.map((way) => t(`identity.providers.${way}`));
  const handle = account.username && account.username !== account.name ? account.username : null;
  return (
    <div className="mt-3 flex items-start gap-3">
      <SocialFace source={{ name: account.name, avatarUrl: account.avatar }} size={40} />
      <div className="min-w-0 flex-1">
        <p className="flex min-w-0 items-baseline gap-2">
          <span className="min-w-0 truncate text-[14px] font-semibold text-bone-50" data-selectable>
            {account.name}
          </span>
          {handle ? (
            <span className="min-w-0 truncate text-[13px] text-ash-400" data-selectable>
              @{handle}
            </span>
          ) : null}
        </p>
        {created ? (
          <p className="text-[12.5px] text-ash-400">
            {t("identity.merge.created", { date: created })}
          </p>
        ) : null}
        {seen ? (
          <p className="text-[12.5px] text-ash-400">
            {t("identity.merge.lastSeen", { date: seen })}
          </p>
        ) : null}
        {ways.length ? (
          <p className="text-[12.5px] text-ash-400">
            {t("identity.merge.ways", { ways: waysList(ways, lang) })}
          </p>
        ) : null}
      </div>
    </div>
  );
}

/** "Bu Hesaba Taşınanlar": the way in first, then what the other account brings. */
function Brings({ offer }: { offer: MergeOffer }) {
  const { t } = useTranslation();
  const provider = t(`identity.providers.${offer.provider}`);
  return (
    <div className="mt-4">
      <h4 className="text-[12.5px] font-semibold text-ash-300">
        {t("identity.merge.bringsTitle")}
      </h4>
      <ul className="mt-1.5 space-y-1 text-[13px] text-bone-100">
        {mergeBringsLines(offer.brings).map((line) => (
          <li key={line.key}>
            {line.key === "way"
              ? t("identity.merge.brings.way", { provider })
              : line.key === "minecraft"
                ? t("identity.merge.brings.minecraft")
                : t(`identity.merge.brings.${line.key}`, { count: line.count })}
          </li>
        ))}
      </ul>
    </div>
  );
}

/** Why the player cannot merge, and what to do: the steps, or the support channel. */
function Why({ offer }: { offer: MergeOffer }) {
  const { t } = useTranslation();
  const { data: home } = useQuery({ queryKey: ["home-content"], queryFn: () => api.homeContent() });
  const support = supportPlace(home?.links ?? {}, true);
  const provider = t(`identity.providers.${offer.provider}`);
  const otherWay = mergeOtherWay(offer);
  const other = otherWay ? t(`identity.providers.${otherWay}`) : null;
  const key = mergeWhyKey(offer) ?? "identity.merge.why.other";
  const steps = offer.why === "otherWays";
  return (
    <div className="mt-4">
      <p className="text-[13px] leading-relaxed text-pretty text-bone-100">
        {t(key, { provider, other: other ?? "" })}
      </p>
      {steps ? (
        <>
          <ol className="mt-2 list-decimal space-y-1 pl-5 text-[13px] leading-relaxed text-pretty text-bone-100 marker:text-ash-400">
            <li>
              {other ? t("identity.merge.why.step1", { other }) : t("identity.merge.why.step1Any")}
            </li>
            <li>{t("identity.merge.why.step2", { provider })}</li>
            <li>{t("identity.merge.why.step3", { provider })}</li>
          </ol>
          <p className="mt-2 text-[12.5px] text-ash-400">{t("identity.merge.why.otherWaysHelp")}</p>
        </>
      ) : null}
      <div className="mt-3.5 flex flex-wrap gap-2">
        <Button
          size="sm"
          variant="secondary"
          icon={
            support.kind === "page" ? (
              <Lifebuoy size={15} />
            ) : (
              <CommunityMark platform={support.kind} />
            )
          }
          onClick={() => openLink(support.url)}
        >
          {t(`help.footer.${support.kind === "page" ? "support" : support.kind}`)}
        </Button>
        <Button size="sm" variant="ghost" onClick={() => void api.social.dismissMerge()}>
          {t("identity.merge.ok")}
        </Button>
      </div>
    </div>
  );
}

/** The merge card, in the link buttons' place while a refused link offers one. */
export function MergeCard({ offer }: { offer: MergeOffer }) {
  const { t } = useTranslation();
  const { reduce } = useSocialMotion();
  const setMergeError = useIdentityUi((s) => s.setMergeError);
  const [asking, setAsking] = useState(false);
  const [busy, setBusy] = useState(false);
  const provider = t(`identity.providers.${offer.provider}`);

  const merge = async () => {
    setBusy(true);
    setMergeError(null);
    const result = await api.social.mergeAccounts().catch((): MergeResult => "failed");
    setBusy(false);
    setAsking(false);
    if (result === "merged") {
      const text = t("identity.merge.done", { provider });
      toast.success(text);
      announce(text);
      return;
    }
    if (mergeErrorKey(result)) setMergeError({ provider: offer.provider, result });
  };

  return (
    <motion.div
      className="mt-3 rounded-[var(--radius-panel)] bg-obsidian-950/40 px-4 py-4 ring-1 ring-white/8"
      {...rise(reduce)}
    >
      <p className="text-[13px] text-bone-100">{t("identity.merge.lead", { provider })}</p>
      <OtherAccount offer={offer} />
      {offer.allowed ? (
        <>
          <Brings offer={offer} />
          <div className="mt-4 flex flex-wrap gap-2">
            <Button size="sm" variant="secondary" disabled={busy} onClick={() => setAsking(true)}>
              {t("identity.merge.merge")}
            </Button>
            <Button
              size="sm"
              variant="ghost"
              disabled={busy}
              onClick={() => {
                setMergeError(null);
                void api.social.dismissMerge();
              }}
            >
              {t("identity.merge.cancel")}
            </Button>
          </div>
        </>
      ) : (
        <Why offer={offer} />
      )}
      <Dialog
        open={asking}
        onOpenChange={(open) => !busy && !open && setAsking(false)}
        title={t("identity.merge.confirm.title")}
        closeLabel={t("common.close")}
        width={420}
        dismissible={!busy}
        footer={
          <>
            <Button variant="ghost" disabled={busy} onClick={() => setAsking(false)}>
              {t("identity.merge.confirm.cancel")}
            </Button>
            <Button variant="primary" disabled={busy} onClick={() => void merge()}>
              {t("identity.merge.confirm.merge")}
            </Button>
          </>
        }
      >
        <p className="text-[14px] leading-relaxed text-pretty text-bone-100">
          {t("identity.merge.confirm.body", { name: offer.account.name })}
        </p>
      </Dialog>
    </motion.div>
  );
}
