// An account's AFK+ tab (AFK-PAGE). On the left the rail (the assistant's state and its one control,
// the sections with what waits in them, the AI allowance); on the right one section at a time,
// entering with the tab panels' 4 px rise. It reads once when it opens and after an action; while it
// is on screen its account streams (`usePlusLive`), and nothing runs once it is left. An account
// never set up opens the setup wizard over it; "Sonra" leaves the tab usable. Unsaved "Ayarlar"
// edits wait in the store, so the player may leave at any time.
import { CloudSlash, Wrench } from "@phosphor-icons/react";
import { Button, Skeleton } from "@pl/ui";
import { type ReactNode, useEffect, useState } from "react";
import { useTranslation } from "react-i18next";
import { isFriendly } from "../../errors";
import type { CloudAccount } from "../api";
import { waitingThreads } from "./activity";
import type { PlusApproval } from "./api";
import { useJoinForTrade } from "./approval-card";
import { useApprovalNow, waitsNow } from "./approval-clock";
import { AuditSection } from "./audit-section";
import { type Namer, usePlusItemData } from "./items";
import { OrdersSection } from "./orders-section";
import { PlusRail, visibleSections } from "./rail";
import { ReportSection } from "./report-section";
import { SettingsSection } from "./settings-section";
import { PlusSetupWizard } from "./setup-wizard";
import { plusAi } from "./types";
import { usePlusFeatures, usePlusInbox, usePlusLive, usePlusPanel, usePlusUi } from "./use-plus";

const NONE: PlusApproval[] = [];

function PanelSkeleton() {
  return (
    <div className="flex min-h-0 flex-1" aria-hidden>
      <div className="flex w-[232px] shrink-0 flex-col gap-3 border-r border-white/7 px-4 py-4">
        <Skeleton className="h-4 w-36" />
        <Skeleton className="h-7 w-24" />
        <div className="mt-3 space-y-2 border-t border-white/7 pt-4">
          <Skeleton className="h-[30px] w-full" />
          <Skeleton className="h-[30px] w-full" />
          <Skeleton className="h-[30px] w-full" />
          <Skeleton className="h-[30px] w-full" />
          <Skeleton className="h-[30px] w-full" />
        </div>
      </div>
      <div className="flex-1 space-y-4 px-6 pt-6">
        <Skeleton className="h-5 w-40" />
        <Skeleton className="h-24 w-full" />
        <Skeleton className="h-4 w-[70%]" />
        <Skeleton className="h-4 w-[82%]" />
        <Skeleton className="h-4 w-[64%]" />
      </div>
    </div>
  );
}

/**
 * Said once above the section, in the site's words: the machine cannot be reached (what still
 * works and what waits for it), or AFK+ is under maintenance. A quiet box, never a coloured one.
 */
function PanelNotice({
  icon,
  title,
  children,
}: {
  icon: ReactNode;
  title: string;
  children: ReactNode;
}) {
  return (
    <div
      role="status"
      className="mb-5 flex items-start gap-3 rounded-[var(--radius-panel)] bg-white/[0.04] px-3.5 py-3 ring-1 ring-white/7 ring-inset"
    >
      <span aria-hidden className="mt-px shrink-0 text-ash-300">
        {icon}
      </span>
      <div className="min-w-0">
        <p className="text-[13.5px] font-medium text-bone-50">{title}</p>
        <p className="mt-0.5 text-[12.5px] text-pretty text-ash-300">{children}</p>
      </div>
    </div>
  );
}

export function PlusTab({ account }: { account: CloudAccount }) {
  const { t } = useTranslation();
  const features = usePlusFeatures();
  const chosen = usePlusUi((s) => s.section);
  // A section Studio switched off meanwhile falls back to the feed.
  const section = visibleSections(features).includes(chosen) ? chosen : "feed";
  const setSection = usePlusUi((s) => s.setSection);
  const wizardFor = usePlusUi((s) => s.wizardFor);
  const setWizard = usePlusUi((s) => s.setWizard);
  const putOff = usePlusUi((s) => s.setupLater.includes(account.id));
  const putOffSetup = usePlusUi((s) => s.putOffSetup);
  const dirty = usePlusUi((s) => Boolean(s.drafts[account.id]));
  const query = usePlusPanel(account.id);
  const link = usePlusLive(account.id);
  // The conversations' list: who waits for an answer ("Seni bekleyenler", the rail's count).
  const inbox = usePlusInbox(account.id, features.inbox);
  const panel = query.data;
  const needsSetup = panel?.settings.aiRev === 0;
  const items = usePlusItemData(panel?.settings.server.mc ?? null);
  const namer: Namer = {
    data: items.data,
    custom: panel?.settings.config.customItems ?? [],
    unnamed: t("afkPlus.items.unnamed"),
  };
  const join = useJoinForTrade(account);
  // "Ayarlar"'s change bar docks here (change-dock.tsx).
  const [dock, setDock] = useState<HTMLDivElement | null>(null);

  // A first look at an account never set up: the wizard comes first, once per session.
  useEffect(() => {
    if (needsSetup && !putOff) setWizard(account.id);
  }, [needsSetup, putOff, account.id, setWizard]);

  // What still waits (its time not run out), as the feed and the rows count it.
  const now = useApprovalNow(panel?.approvals ?? NONE);
  const waitingNow = panel?.approvals.filter((a) => waitsNow(a, now)) ?? null;
  const pending = waitingNow?.length ?? account.ai?.pendingApprovals ?? 0;
  const toAnswer = features.inbox ? waitingThreads(inbox.data?.threads ?? []).length : 0;
  const ai = plusAi(account);
  const away = Boolean(panel?.machineAway) || ai?.state === "unknown";
  const maintenance = ai?.reason === "service" && ai.state === "paused";
  const awayNotice =
    away && (section === "feed" || section === "orders") ? (
      <PanelNotice icon={<CloudSlash size={18} />} title={t("afkPlus.panel.away.title")}>
        {[t("afkPlus.panel.away.body"), pending ? t("afkPlus.panel.away.approvals") : null]
          .filter(Boolean)
          .join(" ")}
      </PanelNotice>
    ) : null;
  const serviceNotice =
    maintenance && (section === "feed" || section === "orders") ? (
      <PanelNotice icon={<Wrench size={18} />} title={t("afkPlus.panel.service.title")}>
        {t("afkPlus.panel.service.body")}
      </PanelNotice>
    ) : null;
  // The orders that wait for the player (an OK, a first sight, a trade to make): those with
  // something waiting under their row, as the rows say it.
  const waitingOrders = new Set((waitingNow ?? []).map((a) => a.order));
  const waiting = panel
    ? panel.settings.config.orders.filter((order) => waitingOrders.has(order.id)).length
    : 0;

  return (
    <>
      {panel ? (
        <div className="flex min-h-0 flex-1">
          <PlusRail
            account={account}
            section={section}
            onSection={setSection}
            approvals={pending}
            waiting={toAnswer}
            orders={waiting}
            quota={panel.quota}
            saverAt={features.saver ? (panel.settings.config.replies.saveAt ?? null) : null}
            settingsDirty={dirty}
            ready={panel.settings.config.ready === true}
            onSetup={needsSetup ? () => setWizard(account.id) : undefined}
          />
          <div
            data-plus-scroller
            className="min-w-0 flex-1 overflow-y-auto [scrollbar-gutter:stable] [scrollbar-width:thin]"
          >
            <div key={section} className="panel-in flex min-h-full flex-col px-6 pt-5 pb-6">
              {awayNotice ?? serviceNotice}
              {section === "feed" ? (
                <AuditSection
                  account={account}
                  panel={panel}
                  namer={namer}
                  link={link}
                  enabled={features.audit && panel.settings.rules.features.audit}
                  inboxOn={features.inbox}
                  threads={inbox.data?.threads ?? null}
                  canLower={ai?.state === "on"}
                  maintenance={maintenance}
                  onJoin={join.ask}
                />
              ) : section === "orders" ? (
                <OrdersSection account={account} panel={panel} />
              ) : section === "settings" ? (
                <SettingsSection account={account} panel={panel} dock={dock} />
              ) : (
                <ReportSection account={account} namer={namer} server={panel.settings.server} />
              )}
            </div>
            {/* Stuck to the scroller's bottom edge, as wide as its content (not over the scroll bar). */}
            <div ref={setDock} className="sticky bottom-0 z-10 h-0" />
          </div>
        </div>
      ) : query.isError ? (
        <div className="flex flex-1 flex-col items-center justify-center gap-2 p-10 text-center">
          <p className="font-display text-[17px] font-semibold text-bone-50">
            {t("afkPlus.panel.loadFailed")}
          </p>
          {isFriendly(query.error) ? (
            <p className="max-w-[46ch] text-[13px] text-ash-400">{query.error.message}</p>
          ) : null}
          <Button
            variant="secondary"
            className="mt-3"
            onClick={() => void query.refetch()}
            disabled={query.isFetching}
          >
            {t("common.retry")}
          </Button>
        </div>
      ) : (
        <PanelSkeleton />
      )}

      {join.dialog}
      <PlusSetupWizard
        account={account}
        panel={panel}
        open={wizardFor === account.id && Boolean(panel)}
        onLater={() => {
          putOffSetup(account.id);
          setWizard(null);
        }}
        onDone={() => {
          setWizard(null);
          setSection("feed");
        }}
      />
    </>
  );
}
