// The account settings' "Balık tutsun mu?" and "Maden kazsın mı?" (FISHMINE, README "Auto settings"):
// two questions after "Biri yazınca ne desin?", each only where Studio offers the mode for the account
// (`features.<mode>.mode` on), as on the site (the same questions and order, product.md "Ayarlar").
// A question leads with the mode's switch, its one sentence and the disclaimer; while no slot is free
// the switch waits and the sentence says why; on a limited server it shows the stored setting, may
// only be turned off, and says why with the public reason and the limited servers page. The mode's choices fold in under the switch while it is on,
// the rod's or pickaxe's protection under "Gelişmiş". The whole setting is written at the first
// touch (the contract's defaults) and sent whole. The words are the site's.
import { ArrowSquareOut, ShieldWarning } from "@phosphor-icons/react";
import { cn, Input, Segmented, Switch } from "@pl/ui";
import { ItemSprite } from "@pl/ui/items";
import { type ReactNode, useEffect, useId, useState } from "react";
import { useTranslation } from "react-i18next";
import type { CloudAutoFeature } from "@/bindings";
import { openWebLink } from "@/lib/links";
import { TEXT_LINK } from "@/lib/text-link";
import {
  ErrorText,
  Fold,
  inputClass,
  RangeRow,
  SettingRow,
  ToggleRow,
  WideRow,
} from "../../settings/controls";
import type { CloudEditData } from "../api";
import { PlusItemArt } from "../plus/item-icon";
import { itemLabel, usePlusItemData } from "../plus/items";
import { type Draft, type Issue, issueAt } from "../settings-model";
import { Advanced } from "../setup/question-list";
import { serverLabel } from "../status";
import { Disclaimer, limitedPage } from "./auto-panel";
import { ChoicePlate } from "./choice-plate";
import {
  type AutoMode,
  autoSwitch,
  chosenKinds,
  defaultFishing,
  defaultMining,
  type FishingSetting,
  fishingOf,
  type IdleMoves,
  kindOn,
  limitKey,
  MINING_BLOCKS,
  type MiningSetting,
  miningOf,
  ORE_KINDS,
  orderedBlocks,
  STONE_KINDS,
  slotKey,
  type ToolCare,
  toggleKind,
  type WhenFull,
  type WordKey,
  withAuto,
} from "./model";

interface QuestionProps {
  draft: Draft;
  setDraft: (update: (draft: Draft) => Draft) => void;
  view: CloudEditData;
  issues: Issue[];
}

/** The account's Minecraft version for its item names and textures (none: the newest). */
const versionOf = (view: CloudEditData) =>
  view.account.version && view.account.version !== "auto" ? view.account.version : null;

/** A whole number as typed (NaN while it is not one, which the checks catch), its unit inside. */
function WholeField({
  label,
  value,
  onChange,
  unit,
  invalid,
  className,
}: {
  label: string;
  value: number;
  onChange: (value: number) => void;
  unit?: string;
  invalid?: boolean;
  className?: string;
}) {
  const [text, setText] = useState(() => (Number.isFinite(value) ? String(value) : ""));
  // Follow outside changes (a reset) without fighting the typing.
  useEffect(() => {
    setText((current) =>
      Object.is(current.trim() === "" ? Number.NaN : Number(current), value)
        ? current
        : Number.isFinite(value)
          ? String(value)
          : current,
    );
  }, [value]);
  return (
    <div className={cn("relative w-[96px]", className)}>
      <input
        aria-label={label}
        inputMode="numeric"
        autoComplete="off"
        spellCheck={false}
        value={text}
        aria-invalid={invalid ? true : undefined}
        onChange={(event) => {
          setText(event.target.value);
          const typed = event.target.value.trim();
          onChange(/^\d{1,5}$/.test(typed) ? Number(typed) : Number.NaN);
        }}
        className={cn(
          inputClass,
          "h-[34px] px-3 tabular-nums",
          unit && "pr-9",
          invalid && "border-flare-400/70 focus:border-flare-400 focus:ring-flare-400/25",
        )}
      />
      {unit ? (
        <span className="pointer-events-none absolute top-1/2 right-3 -translate-y-1/2 text-[12.5px] text-ash-400">
          {unit}
        </span>
      ) : null}
    </div>
  );
}

/**
 * The mode's switch row: its name, its one sentence (or why it waits), the one-job note (what turning
 * it on does to the other mode, or did); the disclaimer under the whole row.
 */
function Lead({
  mode,
  on,
  disabled,
  help,
  note,
  limited,
  onChange,
}: {
  mode: AutoMode;
  on: boolean;
  disabled: boolean;
  help: ReactNode;
  note: string | null;
  /** The account's server is limited for the mode: no disclaimer, the reason says it all. */
  limited: boolean;
  onChange: (on: boolean) => void;
}) {
  const { t } = useTranslation();
  const id = useId();
  return (
    <div className="pt-1 pb-3">
      <div className="switch-row flex items-center justify-between gap-6">
        <div className="min-w-0">
          <label
            htmlFor={id}
            className={cn(
              // A row's label: the question above is the heading.
              "block text-[13.5px] font-medium text-bone-100",
              disabled ? "cursor-default opacity-55" : "cursor-pointer",
            )}
          >
            {t(`cloudAfkAuto.${mode}.title`)}
          </label>
          <p
            id={`${id}-help`}
            className="mt-0.5 max-w-[64ch] text-[12.5px] text-pretty text-ash-400"
          >
            {help}
          </p>
          {note ? (
            <p className="mt-0.5 max-w-[64ch] text-[12.5px] text-pretty text-ash-400">{note}</p>
          ) : null}
        </div>
        <Switch
          id={id}
          describedBy={`${id}-help`}
          checked={on}
          onCheckedChange={onChange}
          label={t(`cloudAfkAuto.${mode}.title`)}
          hideLabel
          disabled={disabled}
        />
      </div>
      {limited ? null : <Disclaimer className="mt-2" />}
    </div>
  );
}

/** The rod's or pickaxe's protection: the durability it is put away at, and a spare. */
function CareRows({
  mode,
  care,
  error,
  onChange,
}: {
  mode: AutoMode;
  care: ToolCare;
  error: string | null;
  onChange: (care: ToolCare) => void;
}) {
  const { t } = useTranslation();
  return (
    <>
      <SettingRow
        lead
        title={t("cloudAfkAuto.keep")}
        help={t(`cloudAfkAuto.${mode}.keepHelp`)}
        error={error}
      >
        <WholeField
          label={t("cloudAfkAuto.keep")}
          value={care.keep}
          invalid={Boolean(error)}
          onChange={(keep) => onChange({ ...care, keep })}
        />
      </SettingRow>
      <ToggleRow
        title={t(`cloudAfkAuto.${mode}.switch`)}
        help={t(`cloudAfkAuto.${mode}.switchHelp`)}
        checked={care.switch}
        onCheckedChange={(on) => onChange({ ...care, switch: on })}
      />
    </>
  );
}

/**
 * What a full inventory does, and the command it sends; a command a moderation case paused says so
 * under it (the command rows' words), and a change has it read again.
 */
function FullRows({
  full,
  error,
  onChange: change,
}: {
  full: WhenFull;
  error: string | null;
  onChange: (full: WhenFull) => void;
}) {
  const onChange = (next: WhenFull) => change({ ...next, paused: null });
  const { t } = useTranslation();
  const id = useId();
  const action = full.do === "keep" || full.do === "command" ? full.do : "wait";
  return (
    <>
      <WideRow>
        <div className="flex flex-wrap items-center justify-between gap-x-6 gap-y-2">
          <div className="min-w-0">
            <p className="text-[13.5px] font-medium text-bone-100">
              {t("cloudAfkAuto.full.title")}
            </p>
            <p
              id={`${id}-help`}
              className="mt-0.5 max-w-[64ch] text-[12.5px] text-pretty text-ash-400"
            >
              {t(`cloudAfkAuto.full.${action}Help`)}
            </p>
          </div>
          <Segmented
            value={action}
            onValueChange={(next) => onChange({ ...full, do: next })}
            label={t("cloudAfkAuto.full.title")}
            describedBy={`${id}-help`}
            options={[
              { value: "wait", label: t("cloudAfkAuto.full.wait") },
              { value: "keep", label: t("cloudAfkAuto.full.keep") },
              { value: "command", label: t("cloudAfkAuto.full.command") },
            ]}
          />
        </div>
      </WideRow>
      <Fold open={action === "command"}>
        <WideRow>
          <label htmlFor={`${id}-command`} className="text-[13px] font-medium text-bone-100">
            {t("cloudAfkAuto.full.commandLabel")}
          </label>
          <Input
            id={`${id}-command`}
            value={full.command ?? ""}
            placeholder={t("cloudAfkAuto.full.commandPlaceholder")}
            autoComplete="off"
            spellCheck={false}
            maxLength={256}
            invalid={Boolean(error)}
            onChange={(event) => onChange({ ...full, command: event.target.value })}
            className="mt-1.5"
          />
          {error ? (
            <div className="mt-1.5">
              <ErrorText>{error}</ErrorText>
            </div>
          ) : full.paused ? (
            <p className="mt-2 flex items-start gap-1.5 text-[12.5px] text-bone-100">
              <ShieldWarning size={14} aria-hidden className="mt-px shrink-0 text-caution-300" />
              {t("cloudAfkAuto.full.paused")}
            </p>
          ) : null}
        </WideRow>
      </Fold>
    </>
  );
}

/** One block of the list: its texture on a plate, the quiet plate while chosen. */
function BlockPlate({
  id,
  name,
  chosen,
  onToggle,
}: {
  id: string;
  name: string;
  chosen: boolean;
  onToggle: () => void;
}) {
  return (
    <ChoicePlate square label={name} title={name} pressed={chosen} onClick={onToggle}>
      <ItemSprite id={id} size={16} />
    </ChoicePlate>
  );
}

/** "Kıracağı Bloklar": all of the list, or the player's choice of it in two groups. */
function BlocksRows({
  blocks,
  error,
  view,
  onChange,
}: {
  blocks: string[] | null;
  error: string | null;
  view: CloudEditData;
  onChange: (blocks: string[] | null) => void;
}) {
  const { t, i18n } = useTranslation();
  const lang = i18n.language === "en" ? "en" : "tr";
  const id = useId();
  const version = versionOf(view);
  const { data } = usePlusItemData(version);
  const name = (block: string) => itemLabel(block, { data, custom: [], unnamed: "" }, lang);
  const some = blocks !== null;
  const chosen = blocks ?? [];
  // One plate per kind, as on the site: an ore and its deepslate twin go together.
  const group = (title: string, kinds: readonly (readonly string[])[]) => (
    <div className="flex flex-col gap-1.5">
      <span className="text-[12px] font-medium text-ash-400">{title}</span>
      {/* Fixed columns spread to the row's end: a group ends where the controls do. */}
      <div className="grid grid-cols-[repeat(auto-fill,40px)] justify-between gap-1">
        {kinds.map((kind) => {
          const [first = ""] = kind;
          return (
            <BlockPlate
              key={first}
              id={first}
              name={name(first)}
              chosen={kindOn(chosen, kind)}
              onToggle={() => onChange(toggleKind(chosen, kind))}
            />
          );
        })}
      </div>
    </div>
  );
  return (
    <>
      <WideRow>
        <div className="flex flex-wrap items-center justify-between gap-x-6 gap-y-2">
          <div className="min-w-0">
            <p className="text-[13.5px] font-medium text-bone-100">
              {t("cloudAfkAuto.blocks.title")}
            </p>
            <p
              id={`${id}-help`}
              className="mt-0.5 max-w-[64ch] text-[12.5px] text-pretty text-ash-400"
            >
              {some
                ? t("cloudAfkAuto.blocks.chosen", { count: chosenKinds(chosen) })
                : t("cloudAfkAuto.blocks.allHelp")}
            </p>
          </div>
          <Segmented
            value={some ? "some" : "all"}
            onValueChange={(next) =>
              // The choice starts from every block: taking away is quicker than adding.
              onChange(next === "all" ? null : [...MINING_BLOCKS])
            }
            label={t("cloudAfkAuto.blocks.title")}
            describedBy={`${id}-help`}
            options={[
              { value: "all", label: t("cloudAfkAuto.blocks.all") },
              { value: "some", label: t("cloudAfkAuto.blocks.some") },
            ]}
          />
        </div>
      </WideRow>
      <Fold open={some}>
        <WideRow className="flex flex-col gap-3">
          <PlusItemArt minecraft={version} server={serverLabel(view.account.server)}>
            {group(t("cloudAfkAuto.blocks.stones"), STONE_KINDS)}
            {group(t("cloudAfkAuto.blocks.ores"), ORE_KINDS)}
          </PlusItemArt>
          {error ? <ErrorText>{error}</ErrorText> : null}
        </WideRow>
      </Fold>
    </>
  );
}

/** "Arada Hareket Etsin": the idle moves while mining and their interval. */
function IdleRows({
  idle,
  error,
  onChange,
}: {
  idle: IdleMoves;
  error: string | null;
  onChange: (idle: IdleMoves) => void;
}) {
  const { t } = useTranslation();
  const any = idle.look || idle.sneak || idle.jump || idle.step;
  return (
    <>
      <WideRow>
        <p className="text-[13.5px] font-medium text-bone-100">{t("cloudAfkAuto.idle.title")}</p>
        <p className="mt-0.5 max-w-[64ch] text-[12.5px] text-pretty text-ash-400">
          {t("cloudAfkAuto.idle.help")}
        </p>
        <div className="mt-2.5 flex flex-wrap gap-1.5">
          {(["look", "sneak", "jump", "step"] as const).map((move) => (
            <ChoicePlate
              key={move}
              label={t(`cloudAfkAuto.idle.${move}`)}
              pressed={idle[move]}
              onClick={() => onChange({ ...idle, [move]: !idle[move] })}
            />
          ))}
        </div>
      </WideRow>
      <Fold open={any}>
        <RangeRow title={t("cloudAfkAuto.idle.every")} errors={[error]}>
          <WholeField
            label={t("cloudAfkAuto.idle.min")}
            value={idle.every.min}
            unit={t("cloudAfkAuto.idle.seconds")}
            invalid={Boolean(error)}
            onChange={(min) => onChange({ ...idle, every: { ...idle.every, min } })}
          />
          <WholeField
            label={t("cloudAfkAuto.idle.max")}
            value={idle.every.max}
            unit={t("cloudAfkAuto.idle.seconds")}
            invalid={Boolean(error)}
            onChange={(max) => onChange({ ...idle, every: { ...idle.every, max } })}
          />
        </RangeRow>
      </Fold>
    </>
  );
}

/** One mode's question: the switch, a refusal under it, its choices while on, "Gelişmiş". */
export function AutoQuestion({
  mode,
  draft,
  setDraft,
  view,
  issues,
}: QuestionProps & { mode: AutoMode }) {
  const { t, i18n } = useTranslation();
  const lang = i18n.language === "en" ? "en" : "tr";
  const feature = view.account.features?.[mode];
  if (feature?.mode !== "on") return null;
  const fishing = mode === "fishing" ? fishingOf(draft.config.fishing) : null;
  const mining = mode === "mining" ? miningOf(draft.config.mining) : null;
  const setting: FishingSetting | MiningSetting | null = fishing ?? mining;
  const on = setting?.enabled ?? feature.on ?? false;
  const limited = feature.limited ?? null;
  // A slot is missing only for turning it on: the stored "on" never waits.
  const waiting = !feature.on && feature.slot ? slotKey(feature.slot) : null;
  const stored = mode === "fishing" ? fishingOf(view.config.fishing) : miningOf(view.config.mining);
  const lead = autoSwitch({
    limited: Boolean(limited),
    storedOn: stored?.enabled ?? feature.on ?? false,
    on,
    waiting: Boolean(waiting),
  });
  // One job at a time (the head agent's decision; the Worker refuses the second, reason "other"):
  // turning this mode on turns the other off in the same draft. Said as on the site, only where the
  // other mode is offered: while the other is on in the draft (what turning this one on does), or
  // once turning this one on has turned the stored other off (until saved).
  const other: AutoMode = mode === "fishing" ? "mining" : "fishing";
  const otherOn = (config: Draft["config"]) =>
    Boolean((other === "fishing" ? fishingOf(config.fishing) : miningOf(config.mining))?.enabled);
  const note =
    !lead.canTurnOn || view.account.features?.[other]?.mode !== "on"
      ? null
      : otherOn(draft.config)
        ? t(`cloudAfkAuto.oneJob.will.${mode}`)
        : on && otherOn(view.config)
          ? t(`cloudAfkAuto.oneJob.did.${mode}`)
          : null;
  const refused = issueAt(issues, "general", null, mode);
  // A slot refusal names the player's own limit (`limit_<mode>`'s `max`), as on the site.
  const refusal: WordKey | null = refused
    ? refused.problem === "off" || refused.problem === "limited" || refused.problem === "other"
      ? { key: refused.problem }
      : limitKey(refused.problem, refused.max)
    : null;
  const at = (part: string) => issueAt(issues, "general", null, `${mode}.${part}`)?.problem ?? null;
  const words = (part: string, problem: string | null): string | null => {
    if (!problem) return null;
    if (part === "rod" || part === "tool") return t("cloudAfkAuto.keepRange");
    if (part === "full") {
      if (problem === "empty" || problem === "secret") return t(`cloudAfkAuto.full.${problem}`);
      return t(`cloudAfk.settings.issues.${problem}`, {
        defaultValue: t("cloudAfkAuto.full.empty"),
      });
    }
    if (part === "blocks") return t("cloudAfkAuto.blocks.empty");
    // The interval's one sentence says both of its rules (the site's).
    return t("cloudAfkAuto.idle.range");
  };
  const write = (next: FishingSetting | MiningSetting) =>
    setDraft((d) => ({ ...d, config: withAuto(d.config, mode, next) }));
  const current = (): FishingSetting | MiningSetting =>
    setting ??
    (mode === "fishing"
      ? { ...defaultFishing(), enabled: on }
      : { ...defaultMining(), enabled: on });
  const careError = words(
    mode === "fishing" ? "rod" : "tool",
    at(mode === "fishing" ? "rod" : "tool"),
  );
  // The public reason (Studio's words; the site's fallback to Turkish); stored on, it says first
  // that the mode does not run there.
  const reason = limited ? limited[lang] || limited.tr || null : null;
  const help = limited ? (
    <>
      {lead.line === "on"
        ? [t("cloudAfkAuto.limitedOn"), reason].filter(Boolean).join(" ")
        : (reason ?? t(`cloudAfkAuto.${mode}.limited`))}{" "}
      <button
        type="button"
        className={cn(TEXT_LINK, "inline-flex items-center gap-1 font-medium")}
        onClick={() => openWebLink(limitedPage(lang))}
      >
        {t("cloudAfkAuto.limitedLink")}
        <ArrowSquareOut size={12} aria-hidden />
      </button>
    </>
  ) : waiting && !on ? (
    t(`cloudAfkAuto.${mode}.${waiting.key}`)
  ) : mode === "fishing" ? (
    // Where it works, said where it is turned on (the client's e2e: the water's edge, facing it).
    `${t("cloudAfkAuto.fishing.line")} ${t("cloudAfkAuto.fishing.waterHint")}`
  ) : (
    t("cloudAfkAuto.mining.line")
  );
  const parts = mode === "fishing" ? ["rod", "full"] : ["blocks", "tool", "full", "idle"];
  return (
    <div className="flex flex-col">
      <Lead
        mode={mode}
        on={on}
        disabled={lead.disabled}
        help={help}
        note={note}
        limited={Boolean(limited)}
        onChange={(enabled) => write({ ...current(), enabled })}
      />
      {/* A choice of the folded part still wrong (it goes with the setting): said here. */}
      {!on || limited
        ? parts
            .map((part) => words(part, at(part)))
            .filter((text): text is string => Boolean(text))
            .map((text) => (
              <div key={text} className="pb-2">
                <ErrorText>{text}</ErrorText>
              </div>
            ))
        : null}
      {refusal ? (
        <div className="pb-3">
          <ErrorText>
            {refusal.key === "limited" && limited?.[lang]
              ? limited[lang]
              : refusal.key === "other"
                ? t(`cloudAfkAuto.${mode}.otherOn`)
                : t(`cloudAfkAuto.${mode}.${refusal.key}`, refusal.values)}
          </ErrorText>
        </div>
      ) : null}
      <Fold open={on && !limited}>
        {fishing ? (
          <>
            <FullRows
              full={fishing.full}
              error={words("full", at("full"))}
              onChange={(full) => write({ ...fishing, full })}
            />
            <ToggleRow
              title={t("cloudAfkAuto.fishing.look")}
              help={t("cloudAfkAuto.fishing.lookHelp")}
              checked={fishing.look}
              onCheckedChange={(look) => write({ ...fishing, look })}
            />
            <Advanced summary={t("cloudAfkAuto.fishing.protection")} open={Boolean(careError)}>
              <CareRows
                mode="fishing"
                care={fishing.rod}
                error={careError}
                onChange={(rod) => write({ ...fishing, rod })}
              />
            </Advanced>
          </>
        ) : mining ? (
          <>
            <BlocksRows
              blocks={mining.blocks}
              error={words("blocks", at("blocks"))}
              view={view}
              onChange={(blocks) => write({ ...mining, blocks })}
            />
            <FullRows
              full={mining.full}
              error={words("full", at("full"))}
              onChange={(full) => write({ ...mining, full })}
            />
            <IdleRows
              idle={mining.idle}
              error={words("idle", at("idle"))}
              onChange={(idle) => write({ ...mining, idle })}
            />
            <Advanced summary={t("cloudAfkAuto.mining.protection")} open={Boolean(careError)}>
              <CareRows
                mode="mining"
                care={mining.tool}
                error={careError}
                onChange={(tool) => write({ ...mining, tool })}
              />
            </Advanced>
          </>
        ) : null}
      </Fold>
    </div>
  );
}

/** The mining answer's one block by its name in the game (its item data read only then). */
function OneBlock({
  view,
  block,
  text,
}: {
  view: CloudEditData;
  block: string;
  text: (name: string) => string;
}) {
  const { i18n } = useTranslation();
  const lang = i18n.language === "en" ? "en" : "tr";
  const { data } = usePlusItemData(versionOf(view));
  return <>{text(itemLabel(block, { data, custom: [], unnamed: "" }, lang))}</>;
}

/** A mode's answer in the question list, from the draft as it stands (the site's words). */
export function AutoAnswer({
  mode,
  draft,
  view,
}: {
  mode: AutoMode;
  draft: Draft;
  view: CloudEditData;
}) {
  const { t } = useTranslation();
  const feature: CloudAutoFeature | null | undefined = view.account.features?.[mode];
  const a = (key: string, values?: Record<string, string | number>) =>
    t(`cloudAfkAuto.answers.${key}`, values);
  if (feature?.limited) return <>{a("limited")}</>;
  const setting =
    mode === "fishing" ? fishingOf(draft.config.fishing) : miningOf(draft.config.mining);
  if (!setting?.enabled) return <>{a(mode === "fishing" ? "fishingOff" : "miningOff")}</>;
  const command = setting.full.command?.trim() ?? "";
  const tail =
    (setting.full.do === "keep"
      ? a("keep")
      : setting.full.do === "command" && command
        ? a("command", { command })
        : "") +
    (mode === "fishing"
      ? (setting as FishingSetting).look
        ? a("look")
        : ""
      : Object.entries((setting as MiningSetting).idle).some(
            ([key, on]) => key !== "every" && on === true,
          )
        ? a("idle")
        : "");
  if (mode === "fishing") return <>{a("fishingOn") + tail}</>;
  const blocks = (setting as MiningSetting).blocks;
  if (!blocks || blocks.length >= MINING_BLOCKS.length) return <>{a("miningAll") + tail}</>;
  // The site's count: an ore and its deepslate twin are one kind, named by the first of the list.
  const chosen = orderedBlocks(blocks);
  const kinds = chosenKinds(chosen);
  const [first] = chosen;
  if (kinds === 1 && first) {
    return (
      <OneBlock view={view} block={first} text={(block) => a("miningOne", { block }) + tail} />
    );
  }
  return <>{a("miningSome", { n: kinds }) + tail}</>;
}
