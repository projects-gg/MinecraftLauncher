import {
  ArrowLeft,
  ArrowsLeftRight,
  DotsThreeVertical,
  Export,
  FolderOpen,
  MonitorPlay,
  Play,
} from "@phosphor-icons/react";
import { Button, IconButton, Menu, Skeleton, TabPanel, Tabs, Tooltip } from "@pl/ui";
import { useQuery } from "@tanstack/react-query";
import { Link, useNavigate, useParams, useSearch } from "@tanstack/react-router";
import { useEffect, useState } from "react";
import { useTranslation } from "react-i18next";
import { useSelectedAccountId } from "@/features/accounts/use-own-launch";
import { ContentBrowser } from "@/features/content/content-browser";
import { ExportDialog } from "@/features/content/export-dialog";
import { ModCenter } from "@/features/modcenter/mod-center";
import { VersionDialog } from "@/features/modcenter/version-dialog";
import { api, type ContentKind } from "@/lib/api";
import { formatDuration, formatRelative } from "@/lib/format";
import { InstanceIcon } from "@/shell/instance-icon";
import { settingsChanged, useDrafts } from "@/stores/drafts";
import { isOpening, useLaunch } from "@/stores/launch";
import { ownLaunch } from "@/stores/launch-owner";
import { usePrefs } from "@/stores/prefs";
import { gameLine } from "./custom-version";
import { type InstanceTab, instanceTab, type ModsSection } from "./instance-tab";
import { OverviewTab } from "./overview/overview-tab";
import { createDesktopShortcut } from "./shortcut";
import { LogsTab } from "./tabs/logs-tab";
import { PacksTab } from "./tabs/packs-tab";
import { ScreenshotsTab } from "./tabs/screenshots-tab";
import { ServersTab } from "./tabs/servers-tab";
import { SettingsTab } from "./tabs/settings-tab";
import { WorldsTab } from "./tabs/worlds-tab";

export type { InstanceTab } from "./instance-tab";

/** Kinds browsed on a page of their own; mods are found in "Modlar" → "Keşfet" (MODHUB2). */
const browseKinds: ContentKind[] = ["resourcePack", "shaderPack"];
/** The tab the browser of each kind returns to. */
const tabOfKind: Record<ContentKind, InstanceTab> = {
  mod: "mods",
  resourcePack: "resourcePacks",
  shaderPack: "shaders",
};

export function InstancePage() {
  const { t } = useTranslation();
  const navigate = useNavigate();
  const { instanceId } = useParams({ from: "/library/$instanceId" });
  const search = useSearch({ from: "/library/$instanceId" });
  const browse = browseKinds.find((k) => k === search.browse);
  const [exporting, setExporting] = useState(false);
  const [versionsOpen, setVersionsOpen] = useState(false);
  // PACK-OFFER: the version the dialog opens on (a link's `switchTo`, a newer version told once).
  const [versionTarget, setVersionTarget] = useState<string | undefined>();
  const openVersions = (target?: string) => {
    setVersionTarget(target);
    setVersionsOpen(true);
  };

  const { data, isPending } = useQuery({
    queryKey: ["instance", instanceId],
    queryFn: () => api.instance(instanceId),
  });
  const selectInstance = usePrefs((s) => s.selectInstance);
  const play = useLaunch((s) => s.play);
  // Hazırlanıyor (files), Açılıyor (until the game's window is on screen), Oyunda: for the
  // selected account's own game (PLAY-ACCT); another account's game leaves its "Oyna" pressable.
  const selectedAccount = useSelectedAccountId();
  const launchKind = useLaunch((s) => {
    const own = ownLaunch(s, selectedAccount);
    if (own.owner !== "mine" || own.instanceId !== instanceId) return "idle";
    if (own.phase.kind === "working") return "preparing";
    return isOpening(own.phase) ? "opening" : own.phase.kind;
  });
  // Unsaved settings and unapplied mod choices wait in their tabs (stores/drafts.ts): the tab
  // shows a small marker so they are not forgotten.
  const settingsDraft = useDrafts((s) => s.settings[instanceId]);
  const modsPending = useDrafts((s) => Boolean(s.mods[instanceId]));
  // A link aimed at a version opens the dialog on it once (when the instance is in), then leaves
  // the address.
  const switchTo = search.switchTo;
  const loaded = Boolean(data);
  useEffect(() => {
    if (!switchTo || !loaded) return;
    setVersionTarget(switchTo);
    setVersionsOpen(true);
    void navigate({
      to: "/library/$instanceId",
      params: { instanceId },
      search: (prev) => ({ ...prev, switchTo: undefined }),
      replace: true,
    });
  }, [switchTo, loaded, instanceId, navigate]);
  // A launch that found no such version, or no loader for it (VER-MISS), opens the version list
  // once (another installer's version has none), then leaves the address.
  const pickVersion = search.versions === "pick";
  const custom = Boolean(data?.customVersion);
  useEffect(() => {
    if (!pickVersion || !loaded) return;
    if (!custom) {
      setVersionTarget(undefined);
      setVersionsOpen(true);
    }
    void navigate({
      to: "/library/$instanceId",
      params: { instanceId },
      search: (prev) => ({ ...prev, versions: undefined }),
      replace: true,
    });
  }, [pickVersion, loaded, custom, instanceId, navigate]);

  const setTab = (next: InstanceTab) =>
    void navigate({
      to: "/library/$instanceId",
      params: { instanceId },
      search: { tab: next },
      replace: true,
    });
  const openBrowser = (kind: ContentKind) =>
    void navigate({
      to: "/library/$instanceId",
      params: { instanceId },
      search:
        kind === "mod"
          ? { tab: "mods", focus: "discover" }
          : { tab: tabOfKind[kind], browse: kind },
    });
  /** "Modlar" on one of its sections (the version switch's new recommendations). */
  const openMods = (section: ModsSection) =>
    void navigate({
      to: "/library/$instanceId",
      params: { instanceId },
      search: { tab: "mods", focus: section },
      replace: true,
    });

  if (isPending || !data) {
    // Shaped like the page: back link, the header (icon, name, meta, actions), the tab row and
    // the overview's two columns (its card, its side panel).
    return (
      <div className="flex min-h-0 flex-1 flex-col px-page pt-2" aria-busy>
        <Skeleton className="mb-2 h-[26px] w-24" />
        <div className="flex items-center gap-4">
          <Skeleton className="size-14 shrink-0" />
          <div className="min-w-0 flex-1 space-y-2">
            <Skeleton className="h-6 w-56" />
            <Skeleton className="h-3.5 w-72" />
          </div>
          <Skeleton className="h-8 w-64 shrink-0" />
        </div>
        <Skeleton className="mt-3.5 h-[34px] w-full max-w-[880px]" />
        <div className="mt-4 grid max-w-[980px] items-start gap-x-6 md:grid-cols-[minmax(0,1fr)_clamp(264px,32%,320px)]">
          <Skeleton className="h-[83px] rounded-[var(--radius-panel)]" />
          <Skeleton className="hidden h-[245px] rounded-[var(--radius-panel)] md:block" />
        </div>
      </div>
    );
  }

  const loader = data.loader === "vanilla" ? "Minecraft" : t(`loaders.${data.loader}`);
  // The tab a link asked for, when this instance has it (else the overview).
  const tab = instanceTab(search.tab, search.browse);

  return (
    <div className="flex min-h-0 flex-1 flex-col px-page pt-2">
      <Link
        to="/library"
        className="-ml-1.5 mb-2 flex w-fit items-center gap-1.5 rounded-md px-1.5 py-1 text-[12.5px] text-ash-300 transition-colors hover:text-bone-50"
      >
        <ArrowLeft size={14} /> {t("instance.back")}
      </Link>
      <header className="flex items-center gap-4">
        <InstanceIcon icon={data.icon} size={56} />
        <div className="min-w-0 flex-1">
          <h1 className="page-title truncate">{data.name}</h1>
          {/* Said the way the command bar says it ("… oynandı", "Son oynama …"): bare figures
              side by side read as one number. The loader's own version is on "Genel". "Resmî
              paket" leads the line: a fact about the instance, not a pill beside its name
              (projects-taste, SMALL11). */}
          <p className="mt-0.5 flex flex-wrap gap-x-3 text-[12.5px] text-ash-300 tabular-nums">
            {data.managed ? <span>{t("instances.managed")}</span> : null}
            {/* CUSTOM-VER: another installer's version names itself. */}
            <span>{gameLine(data, () => loader)}</span>
            {data.playTimeSecs > 0 ? (
              <span>{t("play.playTime", { time: formatDuration(data.playTimeSecs) })}</span>
            ) : null}
            <span>
              {data.lastPlayedAt
                ? t("play.lastPlayed", { when: formatRelative(data.lastPlayedAt) })
                : t("play.neverPlayed")}
            </span>
          </p>
        </div>
        <div className="flex shrink-0 gap-1.5">
          {/* Another installer's version is made for its own game version: no switch (CUSTOM-VER). */}
          {data.customVersion ? null : (
            <Tooltip content={t("modCenter.version.change")} side="bottom">
              <Button
                variant="ghost"
                icon={<ArrowsLeftRight size={16} />}
                aria-label={t("modCenter.version.changeFor", { version: data.mcVersion })}
                onClick={() => openVersions()}
              >
                {data.mcVersion}
              </Button>
            </Tooltip>
          )}
          <Button
            variant="ghost"
            icon={<FolderOpen size={16} />}
            onClick={() => void api.openInstanceFolder(data.id)}
          >
            {t("instance.openFolder")}
          </Button>
          <Menu
            trigger={
              <IconButton
                label={t("library.card.more")}
                icon={<DotsThreeVertical size={18} weight="bold" />}
              />
            }
            items={[
              {
                label: t("modpack.export.menu"),
                icon: <Export size={16} />,
                onSelect: () => setExporting(true),
              },
              {
                label: t("shortcut.action"),
                icon: <MonitorPlay size={16} />,
                onSelect: () => void createDesktopShortcut(data),
              },
            ]}
          />
          {/* Follows this account's launch of this instance like OYNA does. One more game of it
              is OYNA's "Oyunda" (PLAY-AGAIN); this one stays a state while it runs. */}
          <Button
            variant="primary"
            icon={<Play size={15} weight="fill" />}
            disabled={launchKind !== "idle"}
            onClick={() => {
              selectInstance(data.id);
              void play(data.id);
            }}
          >
            {launchKind === "running"
              ? t("play.running")
              : launchKind === "opening"
                ? t("playOpen.opening")
                : launchKind === "preparing"
                  ? t("playOpen.preparing")
                  : t("instance.play")}
          </Button>
        </div>
      </header>

      {browse ? (
        <ContentBrowser instance={data} kind={browse} onBack={() => setTab(tabOfKind[browse])} />
      ) : (
        <Tabs
          value={tab}
          onValueChange={setTab}
          label={data.name}
          className="mt-3.5"
          items={[
            { value: "overview", label: t("instance.tabs.overview") },
            // What is installed, recommended and findable, in one place (MODHUB2).
            {
              value: "mods",
              label: t("instance.tabs.mods"),
              count: data.loader === "vanilla" ? undefined : data.mods.length || undefined,
              marker: modsPending ? t("instance.tabs.pendingMarker") : undefined,
            },
            {
              value: "resourcePacks",
              label: t("instance.tabs.resourcePacks"),
              count: data.resourcePacks.length || undefined,
            },
            {
              value: "shaders",
              label: t("instance.tabs.shaders"),
              count: data.shaderPacks.length || undefined,
            },
            {
              value: "worlds",
              label: t("instance.tabs.worlds"),
              count: data.worlds.length || undefined,
            },
            { value: "screenshots", label: t("instance.tabs.screenshots") },
            {
              value: "servers",
              label: t("instance.tabs.servers"),
              count: data.servers.length || undefined,
            },
            { value: "logs", label: t("instance.tabs.logs") },
            {
              value: "settings",
              label: t("instance.tabs.settings"),
              marker:
                settingsDraft && settingsChanged(settingsDraft, data.settings)
                  ? t("instance.tabs.unsavedMarker")
                  : undefined,
            },
          ]}
        >
          {/* Play time and the last session are the header's; the tab says where to play next
              and what the instance is (overview/overview-tab.tsx). The lists scroll as a page's
              list does (`page-scroll`, design.md "Scroll bars"; QOL-209): at 1024 px a "Tümü"
              or a button's focus ring on the right edge reached past the panel and drew a
              sideways scroll bar under the tab. Nothing here scrolls sideways. */}
          <TabPanel value="overview" className="page-scroll overflow-x-hidden pb-8">
            <OverviewTab instance={data} onOpenTab={setTab} onBrowse={openBrowser} />
          </TabPanel>
          <TabPanel
            value="mods"
            className="flex flex-col pb-0 [mask-image:linear-gradient(to_bottom,black_calc(100%-10px),transparent)]"
          >
            <ModCenter instance={data} onSwitchVersion={openVersions} />
          </TabPanel>
          <TabPanel value="resourcePacks" className="page-scroll overflow-x-hidden pb-8">
            <PacksTab
              instanceId={data.id}
              kind="resourcePack"
              packs={data.resourcePacks}
              onBrowse={() => openBrowser("resourcePack")}
            />
          </TabPanel>
          <TabPanel value="shaders" className="page-scroll overflow-x-hidden pb-8">
            <PacksTab
              instanceId={data.id}
              kind="shaderPack"
              packs={data.shaderPacks}
              needsLoader={data.loader === "vanilla"}
              onBrowse={() => openBrowser("shaderPack")}
            />
          </TabPanel>
          <TabPanel value="worlds" className="page-scroll overflow-x-hidden pb-8">
            <WorldsTab instance={data} />
          </TabPanel>
          <TabPanel value="screenshots" className="page-scroll overflow-x-hidden pb-8">
            <ScreenshotsTab instance={data} />
          </TabPanel>
          <TabPanel value="servers" className="page-scroll overflow-x-hidden pb-8">
            <ServersTab instance={data} />
          </TabPanel>
          <TabPanel value="logs" className="overflow-hidden pb-6">
            <LogsTab instance={data} />
          </TabPanel>
          {/* No bottom padding: the save bar's anchor sticks to the panel's bottom edge. A page's
              list as well: a group's title reaches 4 px left of the column for its hover plate. */}
          <TabPanel value="settings" className="page-scroll flex flex-col overflow-x-hidden pb-0">
            <SettingsTab instance={data} />
          </TabPanel>
        </Tabs>
      )}
      <ExportDialog
        instance={exporting ? { id: data.id, name: data.name } : null}
        onClose={() => setExporting(false)}
      />
      <VersionDialog
        instance={data}
        open={versionsOpen}
        initialTarget={versionTarget}
        onClose={() => setVersionsOpen(false)}
        onOpenModCenter={data.managed ? () => openMods("recommended") : undefined}
      />
    </div>
  );
}
