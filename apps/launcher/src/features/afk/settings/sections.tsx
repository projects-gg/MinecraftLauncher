// The single fields of the settings of an account of this computer (AFK-PAGE): "Nereye girsin?" and
// "Diğer Ayarlar", whose switches stand in four groups (the connection, the game, commands on a clock,
// alerts and the log). A feature's own fields show only while it is on. The lists are in
// list-sections.tsx.
import { ArrowCounterClockwise } from "@phosphor-icons/react";
import { Button, Input, Segmented, Select, Slider } from "@pl/ui";
import { type ReactNode, useState } from "react";
import { useTranslation } from "react-i18next";
import type { AfkSettingsView, ChatLogFilter, SettingsPage } from "@/lib/api";
import type { PatternSuggestion } from "../cloud/api";
import {
  AddressField,
  Block,
  Fold,
  FolderLink,
  Hint,
  LinesField,
  NumberField,
  RangeRow,
  SettingRow,
  ToggleRow,
  WideRow,
} from "./controls";
import { SchedulerList } from "./list-sections";
import { DEFAULT_RETRIES, type Draft, LIMITS } from "./model";

/**
 * "ProBot AI ile kalıp kur" in the rules (PATTERN-L): 7/24 Bulut's helper without a cloud account,
 * offered while the service has it for this player (signed in to Friends, its model on).
 */
export interface RulePatterns {
  /** Whose rules: a pattern it made reads as its sentence, kept on this computer per account. */
  accountId: string;
  /** The player's words in, a trigger out (only the words go to the service). */
  suggest: (text: string, fresh: boolean) => Promise<PatternSuggestion>;
}

export interface SectionProps {
  draft: Draft;
  setDraft: (update: (draft: Draft) => Draft) => void;
  /** Visible problem of a field, already translated. */
  errorFor: (field: string) => string | null;
  view: AfkSettingsView;
  /** The account's name, for the chat its rules answer in. */
  name: string;
  /** Opens the account's folder (where the chat log and the alerts are written). */
  onOpenFolder: () => void;
  /** Changes when a save is taken or the edits are dropped (the address field's `revision`). */
  revision: number;
  /** ProBot AI in the rules; undefined: not offered, a pattern is written by hand as before. */
  patterns?: RulePatterns;
}

type Nested = {
  [K in keyof SettingsPage]: SettingsPage[K] extends object ? K : never;
}[keyof SettingsPage];

/** Setters for the page's top-level fields and its nested option groups. */
export function usePage(setDraft: SectionProps["setDraft"]) {
  return {
    set<K extends keyof SettingsPage>(key: K, value: SettingsPage[K]) {
      setDraft((d) => ({ ...d, page: { ...d.page, [key]: value } }));
    },
    patch<K extends Nested>(key: K, patch: Partial<SettingsPage[K]>) {
      setDraft((d) => ({ ...d, page: { ...d.page, [key]: { ...d.page[key], ...patch } } }));
    },
  };
}

/** Where an account without an address of its own goes (`form.rs`). */
const DEFAULT_HOST = "play.projects.gg";

/** "Nereye girsin?": the server it joins and the game version. */
export function ServerPart({ draft, setDraft, errorFor, view, revision }: SectionProps) {
  const { t } = useTranslation();
  const page = usePage(setDraft);
  const p = draft.page;
  // The `revision` the address was last typed in: emptied by hand it stays empty.
  const [typedAt, setTypedAt] = useState<number | null>(null);
  const versions = view.versions;
  const recommended = versions.find((v) => v.recommended) ?? versions[0];
  const current = versions.find((v) => v.value === p.minecraftVersion);
  const isDefault = !recommended || p.minecraftVersion === recommended.value;
  // Said only where the choice can go wrong: a saved version the list no longer knows (it shows as
  // the recommended one), or one picked by hand.
  const hint =
    isDefault && view.unknownVersion
      ? t("afkSettings.server.versionUnknown", { version: view.unknownVersion })
      : isDefault || current?.auto
        ? null
        : t("afkSettings.server.versionHintPinned");
  return (
    <>
      <WideRow lead>
        <AddressField
          id="afk-host"
          label={t("afkSettings.server.host")}
          // Never changed: the server it goes to is Projects', shown as the value it is.
          host={p.serverHost || (typedAt === revision ? "" : DEFAULT_HOST)}
          port={p.serverPort}
          placeholder={DEFAULT_HOST}
          error={errorFor("serverHost") ?? errorFor("serverPort")}
          revision={revision}
          onChange={(host, port) => {
            setTypedAt(revision);
            setDraft((d) => ({
              ...d,
              page: {
                ...d.page,
                // Typed back over a setting never made, it is still not one.
                serverHost: host === DEFAULT_HOST && !view.settings.serverHost ? "" : host,
                // Empty: the server's own port (0); more than five digits fails its range check.
                serverPort: port === "" ? 0 : Number(port),
              },
            }));
          }}
        />
      </WideRow>
      <SettingRow title={t("afkSettings.server.version")} help={hint}>
        {!isDefault && recommended ? (
          <Button
            variant="ghost"
            size="sm"
            icon={<ArrowCounterClockwise size={15} />}
            onClick={() => page.set("minecraftVersion", recommended.value)}
          >
            {t("afkSettings.server.versionReset")}
          </Button>
        ) : null}
        <Select
          value={p.minecraftVersion}
          onValueChange={(v) => page.set("minecraftVersion", v)}
          label={t("afkSettings.server.version")}
          className="w-[240px]"
          searchable={{
            searchLabel: t("afkSettings.server.versionSearch"),
            emptyText: t("afkSettings.server.versionNone"),
          }}
          options={versions.map((v) => ({
            value: v.value,
            label: v.auto ? t("afkSettings.server.versionAuto") : v.label,
            badge: v.recommended ? t("afkSettings.server.recommended") : undefined,
          }))}
        />
      </SettingRow>
    </>
  );
}

/** A few settings of one kind under their name. */
function Group({ title, children }: { title: string; children: ReactNode }) {
  return (
    <Block>
      <h3 className="pt-3 pb-2 text-[12.5px] font-semibold text-ash-300">{title}</h3>
      {children}
    </Block>
  );
}

function RelogRows({ draft, setDraft, errorFor }: SectionProps) {
  const { t } = useTranslation();
  const page = usePage(setDraft);
  const r = draft.page.autoRelog;
  const sec = t("afkSettings.seconds");
  const unlimited = r.retries === -1;
  const noKickMessages = !r.kickMessages.some((m) => m.trim());
  // A number that is wrong stays in sight, also with its switch off: it holds the save.
  const wrong = ["relog.min", "relog.max", "relog.retries"].some((field) => errorFor(field));
  return (
    <>
      <ToggleRow
        title={t("afkSettings.sections.relog")}
        checked={r.enabled}
        onCheckedChange={(v) => page.patch("autoRelog", { enabled: v })}
      />
      <Fold open={r.enabled || wrong}>
        <SettingRow title={t("afkSettings.relog.when")}>
          <Segmented<"any" | "listed">
            value={r.ignoreKickMessage ? "any" : "listed"}
            onValueChange={(v) => page.patch("autoRelog", { ignoreKickMessage: v === "any" })}
            label={t("afkSettings.relog.when")}
            options={[
              { value: "any", label: t("afkSettings.relog.whenAny") },
              { value: "listed", label: t("afkSettings.relog.whenListed") },
            ]}
          />
        </SettingRow>
        <Fold open={!r.ignoreKickMessage}>
          <WideRow>
            <LinesField
              label={t("afkSettings.relog.kickMessages")}
              help={t("afkSettings.onePerLine")}
              value={r.kickMessages}
              onChange={(v) => page.patch("autoRelog", { kickMessages: v })}
              rows={5}
            />
            {noKickMessages ? (
              <Hint tone="warn" className="mt-2">
                {t("afkSettings.relog.kickEmpty")}
              </Hint>
            ) : null}
          </WideRow>
        </Fold>
        <RangeRow
          title={t("afkSettings.relog.delay")}
          errors={[errorFor("relog.min"), errorFor("relog.max")]}
        >
          <NumberField
            label={t("afkSettings.min")}
            value={r.delayMin}
            onChange={(v) => page.patch("autoRelog", { delayMin: v })}
            limit={LIMITS.relogDelay}
            unit={sec}
            invalid={Boolean(errorFor("relog.min"))}
          />
          <NumberField
            label={t("afkSettings.max")}
            value={r.delayMax}
            onChange={(v) => page.patch("autoRelog", { delayMax: v })}
            limit={LIMITS.relogDelay}
            unit={sec}
            invalid={Boolean(errorFor("relog.max"))}
          />
        </RangeRow>
        <ToggleRow
          title={t("afkSettings.relog.unlimited")}
          checked={unlimited}
          onCheckedChange={(v) => page.patch("autoRelog", { retries: v ? -1 : DEFAULT_RETRIES })}
        />
        <Fold open={!unlimited}>
          <SettingRow title={t("afkSettings.relog.retries")} error={errorFor("relog.retries")}>
            <NumberField
              label={t("afkSettings.relog.retries")}
              value={r.retries}
              onChange={(v) => page.patch("autoRelog", { retries: v })}
              limit={LIMITS.relogRetries}
              invalid={Boolean(errorFor("relog.retries"))}
            />
          </SettingRow>
        </Fold>
      </Fold>
    </>
  );
}

function AntiAfkRows({ draft, setDraft, errorFor }: SectionProps) {
  const { t } = useTranslation();
  const page = usePage(setDraft);
  const a = draft.page.antiAfk;
  const sec = t("afkSettings.seconds");
  const range = errorFor("antiAfk.walkRange") ?? errorFor("antiAfk.walkRetries");
  const wrong = Boolean(range ?? errorFor("antiAfk.min") ?? errorFor("antiAfk.max"));
  return (
    <>
      <ToggleRow
        title={t("afkSettings.sections.antiAfk")}
        checked={a.enabled}
        onCheckedChange={(v) => page.patch("antiAfk", { enabled: v })}
      />
      <Fold open={a.enabled || wrong}>
        <RangeRow
          title={t("afkSettings.antiAfk.interval")}
          errors={[errorFor("antiAfk.min"), errorFor("antiAfk.max")]}
        >
          <NumberField
            label={t("afkSettings.min")}
            value={a.delayMin}
            onChange={(v) => page.patch("antiAfk", { delayMin: v })}
            limit={LIMITS.antiAfkDelay}
            unit={sec}
            invalid={Boolean(errorFor("antiAfk.min"))}
          />
          <NumberField
            label={t("afkSettings.max")}
            value={a.delayMax}
            onChange={(v) => page.patch("antiAfk", { delayMax: v })}
            limit={LIMITS.antiAfkDelay}
            unit={sec}
            invalid={Boolean(errorFor("antiAfk.max"))}
          />
        </RangeRow>
        <SettingRow title={t("afkSettings.antiAfk.command")} htmlFor="afk-anti-command">
          <Input
            id="afk-anti-command"
            value={a.command}
            placeholder={t("afkSettings.antiAfk.commandPlaceholder")}
            spellCheck={false}
            autoComplete="off"
            className="w-[240px] font-mono text-[13px]"
            onChange={(e) => page.patch("antiAfk", { command: e.target.value })}
          />
        </SettingRow>
        <ToggleRow
          title={t("afkSettings.antiAfk.sneak")}
          checked={a.useSneak}
          onCheckedChange={(v) => page.patch("antiAfk", { useSneak: v })}
        />
        <ToggleRow
          title={t("afkSettings.antiAfk.walk")}
          help={t("afkSettings.antiAfk.walkHelp")}
          checked={a.useTerrainHandling}
          onCheckedChange={(v) => page.patch("antiAfk", { useTerrainHandling: v })}
        />
        {/* The client's tries to find a spot to walk to stay as they are: a number with no
            meaning for a player ("Deneme sayısı 20"; SHEET-UX). */}
        <Fold open={a.useTerrainHandling || Boolean(range)}>
          <SettingRow title={t("afkSettings.antiAfk.walkRange")} error={range}>
            <NumberField
              label={t("afkSettings.antiAfk.walkRange")}
              value={a.walkRange}
              onChange={(v) => page.patch("antiAfk", { walkRange: v })}
              limit={LIMITS.walkRange}
              unit={t("afkSettings.antiAfk.blocks")}
              invalid={Boolean(errorFor("antiAfk.walkRange"))}
              className="w-[116px]"
            />
          </SettingRow>
        </Fold>
      </Fold>
    </>
  );
}

function EatRows({ draft, setDraft }: SectionProps) {
  const { t } = useTranslation();
  const page = usePage(setDraft);
  const e = draft.page.autoEat;
  return (
    <>
      <ToggleRow
        title={t("afkSettings.sections.eat")}
        checked={e.enabled}
        onCheckedChange={(v) => page.patch("autoEat", { enabled: v })}
      />
      <Fold open={e.enabled}>
        <WideRow>
          <Slider
            label={t("afkSettings.eat.threshold")}
            value={e.threshold}
            onValueChange={(v) => page.patch("autoEat", { threshold: v })}
            min={LIMITS.threshold.min}
            max={LIMITS.threshold.max}
            step={1}
            format={(v) => t("afkSettings.eat.thresholdValue", { value: v })}
            marks={[
              { value: 0, label: "0" },
              { value: 10, label: "10" },
              { value: 20, label: "20" },
            ]}
            className="max-w-[360px]"
          />
        </WideRow>
      </Fold>
    </>
  );
}

function AlertRows({ draft, setDraft, onOpenFolder }: SectionProps) {
  const { t } = useTranslation();
  const page = usePage(setDraft);
  const a = draft.page.alerts;
  const noWords = !a.matches.some((m) => m.trim());
  // Words are the client's only trigger here: one switch for both (a second "Kelimelerde
  // tetikle" switched the same thing on), the words first, then what an alert does (SHEET-UX).
  const on = a.enabled && a.triggerByWords;
  return (
    <>
      <ToggleRow
        title={t("afkSettings.alerts.title")}
        checked={on}
        onCheckedChange={(v) =>
          page.patch("alerts", v ? { enabled: true, triggerByWords: true } : { enabled: false })
        }
      />
      <Fold open={on}>
        <WideRow>
          <div className="grid grid-cols-2 gap-4">
            <LinesField
              label={t("afkSettings.alerts.matches")}
              help={t("afkSettings.onePerLine")}
              value={a.matches}
              onChange={(v) => page.patch("alerts", { matches: v })}
              rows={4}
            />
            <LinesField
              label={t("afkSettings.alerts.excludes")}
              value={a.excludes}
              onChange={(v) => page.patch("alerts", { excludes: v })}
              rows={4}
            />
          </div>
          {noWords ? (
            <Hint tone="warn" className="mt-2">
              {t("afkSettings.alerts.noWords")}
            </Hint>
          ) : null}
        </WideRow>
        <ToggleRow
          title={t("afkSettings.alerts.beep")}
          checked={a.beepEnabled}
          onCheckedChange={(v) => page.patch("alerts", { beepEnabled: v })}
        />
        <ToggleRow
          title={t("afkSettings.alerts.file")}
          help={a.logToFile ? <FolderLink onOpen={onOpenFolder} /> : null}
          checked={a.logToFile}
          onCheckedChange={(v) => page.patch("alerts", { logToFile: v })}
        />
      </Fold>
    </>
  );
}

function ChatLogRows({ draft, setDraft, onOpenFolder }: SectionProps) {
  const { t } = useTranslation();
  const page = usePage(setDraft);
  const c = draft.page.chatLog;
  return (
    <>
      <ToggleRow
        title={t("afkSettings.chatLog.title")}
        help={c.enabled ? <FolderLink onOpen={onOpenFolder} /> : null}
        checked={c.enabled}
        onCheckedChange={(v) => page.patch("chatLog", { enabled: v })}
      />
      <Fold open={c.enabled}>
        <SettingRow title={t("afkSettings.chatLog.filter")}>
          <Select<ChatLogFilter>
            value={c.filter}
            onValueChange={(v) => page.patch("chatLog", { filter: v })}
            label={t("afkSettings.chatLog.filter")}
            className="w-[240px]"
            options={[
              { value: "all", label: t("afkSettings.chatLog.filterAll") },
              { value: "messages", label: t("afkSettings.chatLog.filterMessages") },
              { value: "chat", label: t("afkSettings.chatLog.filterChat") },
            ]}
          />
        </SettingRow>
        <ToggleRow
          title={t("afkSettings.chatLog.dateTime")}
          checked={c.addDateTime}
          onCheckedChange={(v) => page.patch("chatLog", { addDateTime: v })}
        />
      </Fold>
      {/* The console's dates follow this even with the log off. */}
      <ToggleRow
        title={t("afkSettings.chatLog.showDate")}
        checked={c.showDate}
        onCheckedChange={(v) => page.patch("chatLog", { showDate: v })}
      />
    </>
  );
}

/** "Diğer Ayarlar": what no question holds. */
export function MorePart(props: SectionProps) {
  const { t } = useTranslation();
  const { draft, setDraft } = props;
  const page = usePage(setDraft);
  return (
    <>
      <Group title={t("afkPage.groups.connection")}>
        <ToggleRow
          title={t("afkSettings.server.autoStart")}
          checked={draft.page.autoStart}
          onCheckedChange={(v) => page.set("autoStart", v)}
        />
        <RelogRows {...props} />
        <ToggleRow
          title={t("afkSettings.server.resourcePacks")}
          checked={draft.page.allowResourcePacks}
          onCheckedChange={(v) => page.set("allowResourcePacks", v)}
        />
      </Group>
      <Group title={t("afkPage.groups.game")}>
        <AntiAfkRows {...props} />
        <EatRows {...props} />
      </Group>
      <Group title={t("afkPage.groups.tasks")}>
        <SchedulerList {...props} />
      </Group>
      <Group title={t("afkPage.groups.log")}>
        <AlertRows {...props} />
        <ChatLogRows {...props} />
      </Group>
    </>
  );
}
