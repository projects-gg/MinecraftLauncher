// One AFK account, full page (AFK-PAGE; the web's account page in the launcher): an account of this
// computer or a 7/24 Bulut one, with its settings, what it does live, and AFK+ where it applies.
import { ArrowsClockwise, DotsThreeVertical, Play } from "@phosphor-icons/react";
import { Button, IconButton, Menu, Segmented, Skeleton, TabPanel, Tooltip } from "@pl/ui";
import { useQuery } from "@tanstack/react-query";
import { getRouteApi } from "@tanstack/react-router";
import { type ReactNode, useEffect } from "react";
import { useTranslation } from "react-i18next";
import { useSocialUi } from "@/features/social/store";
import { type AfkAccount, api } from "@/lib/api";
import { AfkConsole } from "../afk-console";
import { ClientRow, LiveStats } from "../card-parts";
import type { CloudAccount } from "../cloud/api";
import { autoShown } from "../cloud/auto/model";
import { CloudPrimaryAction, TimeRow } from "../cloud/card";
import { CloudConsole } from "../cloud/console";
import { useCloudMenu, useTwinMove } from "../cloud/menu";
import { ModerationLine } from "../cloud/moderation-bits";
import { PlusEnded } from "../cloud/plus/ended";
import { PlusItemArt } from "../cloud/plus/item-icon";
import { isPlusAccount, wasPlusAccount } from "../cloud/plus/membership";
import { PlusTab } from "../cloud/plus/plus-tab";
import { plusShown, usePlusUi } from "../cloud/plus/use-plus";
import { usePlusWaiting } from "../cloud/plus/waiting";
import { useMachineAway } from "../cloud/reach";
import { useCloudCardActions } from "../cloud/section";
import { CloudSettings, useStoredCloudSettings } from "../cloud/settings";
import { CloudStateLine } from "../cloud/state-line";
import { cloudPrimary, isInGame, serverLabel } from "../cloud/status";
import { twinPlace } from "../cloud/twins";
import { useCloudPage } from "../cloud/use-cloud";
import { useHereMenu } from "../here-menu";
import { AfkPrimaryAction } from "../primary-action";
import { useAfkReconnect } from "../reconnect";
import { useHasDraft } from "../settings/drafts";
import { HereSettings, useStoredSettings } from "../settings/here-settings";
import { StateLine } from "../state-line";
import { shortReason } from "../watch";
import { AccountFrame, SurfacePanel, useAccountSearch } from "./frame";
import { useBackToList, useOpenAccount } from "./nav";
import { askRemove } from "./remove";
import { type AccountPlace, accountPlace } from "./search";
import { type Sibling, siblingsOf, subjectOf } from "./subject";

const route = getRouteApi("/afk/$place/$accountId");

type Siblings = Array<Sibling & { current: boolean }>;

/** "Bu Bilgisayar" or "Bulut": the two sets of an account this computer has too. */
function PlaceSwitch({
  place,
  hereId,
  cloudId,
}: {
  place: AccountPlace;
  hereId: string;
  cloudId: string;
}) {
  const { t } = useTranslation();
  const open = useOpenAccount();
  const { search } = useAccountSearch();
  return (
    <Segmented<AccountPlace>
      label={t("afkPage.place.label")}
      value={place}
      onValueChange={(next) =>
        open({
          place: next,
          id: next === "here" ? hereId : cloudId,
          tab: search.tab === "live" ? "live" : undefined,
        })
      }
      options={[
        { value: "here", label: t("afkPage.place.here") },
        { value: "cloud", label: t("afkPage.place.cloud") },
      ]}
      className="shrink-0"
    />
  );
}

function MoreMenu({ items, name }: { items: Parameters<typeof Menu>[0]["items"]; name: string }) {
  const { t } = useTranslation();
  return (
    <Menu
      trigger={
        <IconButton label={t("afk.more")} icon={<DotsThreeVertical size={18} weight="bold" />} />
      }
      items={items}
      title={name}
    />
  );
}

function HereAccount({
  account,
  twin,
  siblings,
}: {
  account: AfkAccount;
  twin: CloudAccount | null;
  siblings: Siblings;
}) {
  const { t } = useTranslation();
  const { search, change } = useAccountSearch();
  const { data: cloud } = useCloudPage();
  const stored = useStoredSettings(account.id);
  const reconnect = useAfkReconnect();
  const unsaved = useHasDraft("desktop", account.id);
  const fixLogin = () => change({ fix: "login" });
  const menu = useHereMenu(account, { onFixLogin: fixLogin, onRemove: () => askRemove(account) });
  const tab = search.tab === "live" ? "live" : "settings";
  return (
    <AccountFrame
      place="here"
      id={account.id}
      name={account.nickname}
      server={account.server}
      siblings={siblings}
      aside={twin ? <PlaceSwitch place="here" hereId={account.id} cloudId={twin.id} /> : null}
      status={
        <>
          <StateLine state={account.state} autoStart={account.autoStart} />
          {account.state.kind === "reconnecting" && account.state.reason ? (
            <span className="truncate text-[12.5px] text-ash-300" title={account.state.reason}>
              {shortReason(account.state.reason)}
            </span>
          ) : null}
          <LiveStats account={account} />
          <ClientRow account={account} />
        </>
      }
      actions={
        <>
          {/* A wait may last minutes: going in now comes first. Before "Durdurun", which stays
              where it is when this one goes. */}
          {account.state.kind === "reconnecting" ? (
            <Button
              variant="bone"
              icon={<Play size={15} weight="fill" />}
              disabled={reconnect.isPending}
              onClick={() => reconnect.mutate(account.id)}
            >
              {t("afkReconnect.now")}
            </Button>
          ) : null}
          <AfkPrimaryAction account={account} size="md" card onFixPassword={fixLogin} />
          {account.state.kind === "connected" ? (
            <Tooltip content={t("afk.reconnect")}>
              <IconButton
                label={t("afk.reconnect")}
                icon={<ArrowsClockwise size={17} />}
                disabled={reconnect.isPending}
                onClick={() => reconnect.mutate(account.id)}
              />
            </Tooltip>
          ) : null}
          <MoreMenu items={menu} name={account.nickname} />
        </>
      }
      tab={tab}
      onTab={(next) => change({ tab: next === "settings" ? undefined : next })}
      tabs={[
        {
          value: "settings",
          label: t("afkPage.tabs.settings"),
          marker: unsaved ? t("afkPanel.settingsUnsaved") : undefined,
        },
        { value: "live", label: t("afkPage.tabs.live") },
      ]}
    >
      {(focus) => (
        <>
          <TabPanel value="settings" className="flex flex-col overflow-visible pt-0">
            <HereSettings
              account={account}
              stored={stored}
              // "ProBot AI ile kalıp kur" in its rules, as in a 7/24 Bulut rule (PATTERN-L).
              aiPatterns={Boolean(cloud?.overview.desktopPatterns)}
              fix={search.fix === "login"}
              onFixTaken={() => change({})}
            />
          </TabPanel>
          <SurfacePanel value="live">
            <AfkConsole account={account} focus={focus} onFixPassword={fixLogin} />
          </SurfacePanel>
        </>
      )}
    </AccountFrame>
  );
}

function CloudAccountPage({
  account,
  twin,
  siblings,
  desktop,
}: {
  account: CloudAccount;
  twin: AfkAccount | null;
  siblings: Siblings;
  desktop: AfkAccount[];
}) {
  const { t } = useTranslation();
  const { search, change } = useAccountSearch();
  const { data, skewMs } = useCloudPage();
  const stored = useStoredCloudSettings(account.id);
  const unsaved = useHasDraft("cloud", account.id);
  const plusDraft = usePlusUi((s) => Boolean(s.drafts[account.id]));
  const away = useMachineAway(account);
  const actions = useCloudCardActions(desktop)(account);
  const move = useTwinMove(account, twin, twin ? twinPlace(account, twin) : "cloud");
  const fixLogin = () => change({ fix: "login" });
  const plus = plusShown(data) && isPlusAccount(account);
  // AFK+ that ended keeps its tab: when it ended, the way back to it and what is kept.
  const plusEnded = plusShown(data) && wasPlusAccount(account);
  const plusTab = plus || plusEnded;
  const tab = search.tab === "plus" && !plusTab ? "settings" : (search.tab ?? "settings");
  const waiting = usePlusWaiting(account, { on: plus, open: tab === "plus" });
  const menu = useCloudMenu(account, {
    here: twin,
    local: null,
    away,
    move,
    onStart: actions.onStart,
    onStop: actions.onStop,
    onRestart: actions.onRestart,
    onFixLogin: fixLogin,
    onUpgrade: actions.onUpgrade,
    onHereRemove: twin ? () => askRemove(twin) : undefined,
    site: tab === "plus" ? "plusAccount" : "account",
  });
  const features = account.features;
  return (
    <AccountFrame
      place="cloud"
      id={account.id}
      name={account.name}
      server={serverLabel(account.server)}
      siblings={siblings}
      aside={twin ? <PlaceSwitch place="cloud" hereId={twin.id} cloudId={account.id} /> : null}
      status={
        <>
          <CloudStateLine
            account={account}
            skewMs={skewMs}
            showHint={cloudPrimary(account) !== "fixPassword"}
          />
          <TimeRow account={account} skewMs={skewMs} className="mt-0 min-h-0 pl-0" />
          <ModerationLine account={account} />
        </>
      }
      actions={
        <>
          <CloudPrimaryAction
            account={account}
            away={away}
            size="md"
            plus={plus}
            onStart={actions.onStart}
            onStop={actions.onStop}
            onFixPassword={fixLogin}
          />
          {isInGame(account) ? (
            <Tooltip content={t("cloudAfk.actions.reconnect")}>
              <IconButton
                label={t("cloudAfk.actions.reconnect")}
                icon={<ArrowsClockwise size={17} />}
                disabled={away}
                onClick={actions.onRestart}
              />
            </Tooltip>
          ) : null}
          <MoreMenu items={menu} name={account.name} />
        </>
      }
      tab={tab}
      onTab={(next) => change({ tab: next === "settings" ? undefined : next })}
      tabs={[
        {
          value: "settings",
          label: t("afkPage.tabs.settings"),
          marker: unsaved ? t("afkPanel.settingsUnsaved") : undefined,
        },
        { value: "live", label: t("afkPage.tabs.live") },
        ...(plusTab
          ? [
              {
                value: "plus" as const,
                label: t("afkPlus.name"),
                count: (plus && waiting.approvals + waiting.messages) || undefined,
                marker: plus && plusDraft ? t("afkPlus.settings.dirty") : undefined,
              },
            ]
          : []),
      ]}
    >
      {(focus) => (
        <>
          <TabPanel value="settings" className="flex flex-col overflow-visible pt-0">
            <CloudSettings
              stored={stored}
              fix={search.fix === "login"}
              onFixTaken={() => change({})}
            />
          </TabPanel>
          <SurfacePanel
            value="live"
            solid={
              (features?.inventory?.mode ?? "off") !== "off" ||
              autoShown(account, "fishing") ||
              autoShown(account, "mining")
            }
          >
            <CloudConsole
              account={account}
              skewMs={skewMs}
              view={search.view ?? "console"}
              onView={(view) =>
                change({ tab: "live", view: view === "console" ? undefined : view })
              }
              focus={focus}
              onStart={actions.onStart}
              onRestart={actions.onRestart}
              onOpenSettings={fixLogin}
            />
          </SurfacePanel>
          {plusTab ? (
            <SurfacePanel value="plus">
              {plus ? <PlusTab account={account} /> : <PlusEnded account={account} />}
            </SurfacePanel>
          ) : null}
        </>
      )}
    </AccountFrame>
  );
}

/** The page's shape while the account is read. */
function AccountSkeleton() {
  return (
    <div className="flex min-h-0 flex-1 flex-col px-page pt-2" aria-busy>
      <Skeleton className="mb-2 h-[30px] w-28" />
      <div className="flex items-center gap-4">
        <Skeleton className="size-[52px] shrink-0" />
        <div className="min-w-0 flex-1 space-y-2">
          <Skeleton className="h-6 w-48" />
          <Skeleton className="h-3.5 w-72" />
        </div>
        <Skeleton className="h-[34px] w-28 shrink-0" />
      </div>
      <Skeleton className="mt-3 h-[34px] w-full max-w-[880px]" />
    </div>
  );
}

/** No account to show: why, the way on (`children`), and the way back. */
function Without({ title, children }: { title: string; children: ReactNode }) {
  const { t } = useTranslation();
  const back = useBackToList();
  return (
    <div className="flex flex-1 flex-col items-center justify-center gap-4 px-page text-center">
      <p className="font-display text-[17px] font-semibold text-bone-50">{title}</p>
      <div className="flex gap-2">
        <Button variant="ghost" onClick={back}>
          {t("afk.title")}
        </Button>
        {children}
      </div>
    </div>
  );
}

export function AccountPage() {
  const { t } = useTranslation();
  const params = route.useParams();
  const back = useBackToList();
  const place = accountPlace(params.place);
  const id = params.accountId;
  const here = useQuery({ queryKey: ["afk"], queryFn: () => api.afkAccounts() });
  const cloud = useCloudPage();
  const reading = place === "cloud" ? cloud.isFetching : here.isFetching;
  const subject = place
    ? subjectOf(place, id, here.data, cloud.data, reading)
    : ({ kind: "gone" } as const);
  const gone = subject.kind === "gone";
  useEffect(() => {
    if (gone) back();
  }, [gone, back]);

  if (subject.kind === "signedOut") {
    return (
      <Without title={t("afkPage.signedOut")}>
        <Button variant="primary" onClick={() => useSocialUi.getState().openPanel()}>
          {t("cloudAfk.intro.signInAction")}
        </Button>
      </Without>
    );
  }
  if (subject.kind === "unread") {
    return (
      <Without title={t("cloudAfk.loadFailed")}>
        <Button
          variant="secondary"
          onClick={() => void cloud.refetch()}
          disabled={cloud.isFetching}
        >
          {t("common.retry")}
        </Button>
      </Without>
    );
  }
  if (!place || subject.kind === "loading" || subject.kind === "gone") return <AccountSkeleton />;
  const desktop = here.data ?? [];
  const siblings = siblingsOf(desktop, cloud.data, place, id);
  // Another account starts afresh: its own drafts, streams and scroll.
  return subject.kind === "here" ? (
    <PlusItemArt
      key={`here:${id}`}
      minecraft={subject.account.mcVersion ?? null}
      server={subject.account.server}
    >
      <HereAccount account={subject.account} twin={subject.twin} siblings={siblings} />
    </PlusItemArt>
  ) : (
    <PlusItemArt
      key={`cloud:${id}`}
      minecraft={subject.account.version === "auto" ? null : subject.account.version}
      server={serverLabel(subject.account.server)}
    >
      <CloudAccountPage
        account={subject.account}
        twin={subject.twin}
        siblings={siblings}
        desktop={desktop}
      />
    </PlusItemArt>
  );
}
