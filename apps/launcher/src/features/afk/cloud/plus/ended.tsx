// An account whose AFK+ ended (the site's plus-tab.tsx UpgradeCard): when it ended, the one way to
// have it back, and what is kept, to read. It asks the service only for what stays readable (the
// settings, the trades) and shows the activity this computer kept; the machine is never asked, so
// nothing here waits for a connection, and nothing runs while it is open.
import { ArrowSquareOut } from "@phosphor-icons/react";
import { Button } from "@pl/ui";
import { useQuery } from "@tanstack/react-query";
import { type ReactNode, useState } from "react";
import { useTranslation } from "react-i18next";
import { afkFailed } from "../../errors";
import { type CloudAccount, cloudApi } from "../api";
import { PLUS_ITEMS, type PlusQuestion, plusAnswers } from "../setup/answers";
import { ItemSlot } from "../setup/item-slot";
import { useCloudPage } from "../use-cloud";
import { type PlusOrder, type PlusSettings, plusApi } from "./api";
import { KeptActivity } from "./audit-section";
import { PlusItemIcon } from "./item-icon";
import { itemLabel, type Namer, usePlusItemData } from "./items";
import { type PlusRefusal, plusRefusal } from "./membership";
import { moneyText } from "./orders";
import { PanelSkeleton, RAIL, RailNav } from "./rail";
import { ReportSection, recentReceipts, useReceipts } from "./report-section";
import { moneyNameOf } from "./setup-parts";
import { endedDay, untilPhrase } from "./time";
import { type PlusSection, usePlusFeatures } from "./use-plus";
import { currentLang, qtyItem } from "./words";

/** Why AFK+ cannot be bought now, in one sentence. */
export function useRefusalText(refusal: PlusRefusal | null): string | null {
  const { t } = useTranslation();
  if (!refusal) return null;
  const when = refusal.until ? untilPhrase(refusal.until, Date.now(), currentLang()) : "";
  return t(`afkPlus.refusal.${refusal.key}`, { when });
}

function Rows({ label, children }: { label: string; children: ReactNode }) {
  return (
    <ul
      aria-label={label}
      className="divide-y divide-white/6 rounded-[var(--radius-panel)] bg-white/[0.03] ring-1 ring-white/7 ring-inset"
    >
      {children}
    </ul>
  );
}

function KeptOrder({
  order,
  got,
  namer,
  server,
}: {
  order: PlusOrder;
  got: number;
  namer: Namer;
  server: PlusSettings["server"];
}) {
  const { t } = useTranslation();
  const lang = currentLang();
  const price =
    order.pay === "money"
      ? moneyText(order.limit, server, lang)
      : qtyItem(order.limit, itemLabel(order.pay, namer, lang), lang);
  const limit = t(
    order.side === "buy" ? "afkPlus.orders.metaAtMost" : "afkPlus.orders.metaAtLeast",
    { price },
  );
  const terms =
    order.qty > 1
      ? t(order.unit === "each" ? "afkPlus.orders.perPiece" : "afkPlus.orders.inTotal", {
          terms: limit,
        })
      : limit;
  return (
    <li className="flex items-center gap-3 px-3.5 py-2.5">
      <PlusItemIcon item={order.item} custom={namer.custom} size={32} />
      <span className="min-w-0 flex-1">
        <span className="block truncate text-[13.5px] font-medium text-bone-50">
          {itemLabel(order.item, namer, lang)}
        </span>
        <span className="block text-[12px] text-pretty text-ash-300 tabular-nums">
          {t(order.side === "buy" ? "afkPlus.card.toBuy" : "afkPlus.card.toSell")}, {terms}
        </span>
      </span>
      <span className="shrink-0 text-[13px] text-ash-300 tabular-nums">
        {t(
          order.side === "sell" ? "afkPlus.orders.progressSold" : "afkPlus.orders.progressBought",
          { got: Math.min(got, order.qty), qty: order.qty },
        )}
      </span>
    </li>
  );
}

/** The settings as they are stored: the questions of "Ayarlar" with their answers, to read. */
function KeptSettings({ settings, namer }: { settings: PlusSettings; namer: Namer }) {
  const { t } = useTranslation();
  const features = usePlusFeatures();
  const lang = currentLang();
  const answers = plusAnswers(
    settings.config,
    {
      lang,
      money: moneyNameOf(settings.server, lang),
      itemName: (ref) => itemLabel(ref, namer, lang),
      breakUntil: null,
      schedule: features.schedule,
      saver: features.saver,
      preview: null,
      notify: null,
      orderMenu: settings.rules.features.orderMenu,
    },
    t,
  );
  const questions: PlusQuestion[] = [
    "money",
    "act",
    "chat",
    "talk",
    "who",
    ...(features.schedule ? (["time"] as const) : []),
    "more",
  ];
  return (
    <Rows label={t("afkPlus.panel.sections.settings")}>
      {questions.map((question) => (
        <li key={question} className="flex items-start gap-3.5 px-3.5 py-3">
          <ItemSlot item={PLUS_ITEMS[question]} />
          <span className="flex min-w-0 flex-1 flex-col gap-[3px] pt-[2px]">
            <span className="text-[13.5px] leading-snug font-semibold text-bone-50">
              {question === "more" ? t("setup.other") : t(`setup.plus.questions.${question}`)}
            </span>
            <span className="text-[13px] leading-[1.45] text-pretty text-ash-300">
              {answers[question]}
            </span>
          </span>
        </li>
      ))}
    </Rows>
  );
}

/** What is kept, each part only when there is something in it: an empty one would be a lone line. */
function useKept(account: CloudAccount) {
  const { t } = useTranslation();
  // The settings alone: the tab's first look also asks for the allowance and the approvals, which an
  // ended AFK+ is refused.
  const settings = useQuery({
    queryKey: ["afk-plus", account.id, "ended"],
    queryFn: () => plusApi.settings(account.id),
    staleTime: 60_000,
    refetchOnWindowFocus: false,
    retry: false,
  });
  const receipts = useReceipts(account.id);
  const activity = useQuery({
    queryKey: ["afk-plus", account.id, "kept"],
    queryFn: () => plusApi.auditKept(account.id),
    staleTime: 60_000,
    refetchOnWindowFocus: false,
    retry: false,
  });
  const items = usePlusItemData(settings.data?.server.mc ?? null);
  const stored = settings.data ?? null;
  const namer: Namer = {
    data: items.data,
    custom: stored?.config.customItems ?? [],
    unnamed: t("afkPlus.items.unnamed"),
  };
  const parts: PlusSection[] = stored
    ? [
        ...(activity.data?.length ? (["feed"] as const) : []),
        ...(stored.config.orders.length ? (["orders"] as const) : []),
        ...(stored.aiRev > 0 ? (["settings"] as const) : []),
        ...(recentReceipts(receipts.data).length ? (["report"] as const) : []),
      ]
    : [];
  return {
    loading: settings.isLoading || receipts.isLoading || activity.isLoading,
    settings: stored,
    activity: activity.data ?? [],
    namer,
    parts,
  };
}

export function PlusEnded({ account }: { account: CloudAccount }) {
  const { t } = useTranslation();
  const { data } = useCloudPage();
  const kept = useKept(account);
  const [chosen, setChosen] = useState<PlusSection | null>(null);
  const refusal = useRefusalText(plusRefusal(data?.overview));
  const part = chosen && kept.parts.includes(chosen) ? chosen : kept.parts[0];
  const settings = kept.settings;
  // The account's own time comes first: without it there is nothing to put AFK+ on.
  const open = () =>
    void cloudApi
      .open(account.expired ? "renew" : "plusBuy", account.id)
      .catch((error: unknown) => afkFailed(error, t("cloudAfk.actions.failed")));
  const note = account.expired
    ? t("afkPlus.ended.accountFirst")
    : (refusal ?? (settings && settings.aiRev > 0 ? t("afkPlus.ended.kept") : null));
  const title = t("afkPlus.ended.title", { day: endedDay(account.plusUntil ?? 0, currentLang()) });
  const action =
    account.expired || !refusal ? (
      <Button
        size="sm"
        variant="bone"
        icon={<ArrowSquareOut size={14} weight="bold" />}
        onClick={open}
      >
        {account.expired ? t("cloudAfk.actions.reactivate") : t("afkPlus.ended.renew")}
      </Button>
    ) : null;
  if (kept.loading) return <PanelSkeleton />;
  if (!part || !settings) {
    return (
      <div className="flex flex-1 flex-col items-center justify-center gap-1.5 p-10 text-center">
        <h2 className="font-display text-[17px] font-semibold text-bone-50">{title}</h2>
        {note ? <p className="text-[13px] text-pretty text-ash-300">{note}</p> : null}
        {action ? <div className="mt-3">{action}</div> : null}
      </div>
    );
  }
  return (
    <div className="flex min-h-0 flex-1">
      <aside className={RAIL}>
        <div className="flex flex-col items-start gap-2.5">
          <div>
            <h2 className="text-[13.5px] leading-snug font-medium text-bone-50">{title}</h2>
            {note ? <p className="mt-1 text-[12.5px] text-pretty text-ash-300">{note}</p> : null}
          </div>
          {action}
        </div>
        <div className="border-t border-white/7 pt-4">
          <RailNav sections={kept.parts} section={part} onSection={setChosen} />
        </div>
      </aside>
      <div className="min-w-0 flex-1 overflow-y-auto [scrollbar-gutter:stable] [scrollbar-width:thin]">
        <div key={part} className="panel-in px-6 pt-5 pb-6">
          {part === "orders" ? (
            <Rows label={t("afkPlus.panel.sections.orders")}>
              {settings.config.orders.map((order) => (
                <KeptOrder
                  key={order.id}
                  order={order}
                  got={settings.orders[order.id]?.got ?? 0}
                  namer={kept.namer}
                  server={settings.server}
                />
              ))}
            </Rows>
          ) : part === "settings" ? (
            <KeptSettings settings={settings} namer={kept.namer} />
          ) : part === "report" ? (
            <ReportSection
              account={account}
              namer={kept.namer}
              server={settings.server}
              week={false}
            />
          ) : (
            <KeptActivity entries={kept.activity} namer={kept.namer} server={settings.server} />
          )}
        </div>
      </div>
    </div>
  );
}
