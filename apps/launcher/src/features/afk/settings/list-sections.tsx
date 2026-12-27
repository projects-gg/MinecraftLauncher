// The lists in the settings of an account of this computer (AFK-PAGE): the login commands ("Nasıl
// giriş yapsın?" those with a password, "Girince ne yapsın?" the rest; one list in the client), the
// reply rules, and the commands on a clock. A list's switch shows beside its rows; the first row turns
// it on, and an empty list is off.
import { ArrowDown, ArrowUp, PencilSimple, Plus, Trash } from "@phosphor-icons/react";
import { Button, cn, Field, IconButton, Input, Segmented } from "@pl/ui";
import { type ReactNode, useMemo, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import { insertToken } from "../cloud/placeholders";
import { useRuleAssist } from "../cloud/rule-assist";
import { GameChat } from "../cloud/setup/game-chat";
import { Advanced } from "../cloud/setup/question-list";
import { SecretField, SecretKept } from "../secret";
import {
  desktopTokens,
  ErrorText,
  Fold,
  Hint,
  InsertChip,
  NumberField,
  RangeRow,
  SettingRow,
  showNumber,
  ToggleRow,
  TokenField,
  TriggerField,
} from "./controls";
import { FoldRow, UseSwitch, useOpenRows } from "./fold-row";
import {
  isSecretLine,
  LIMITS,
  type LoginRow,
  MAX_PATTERN_CHARS,
  newLoginRow,
  newRule,
  newTask,
  type RuleRow,
  type TaskRow,
} from "./model";
import {
  type LoginPlace,
  moveLoginRow,
  type PlaceOf,
  plainWords,
  ruleReply,
  taskTimes,
  withLoginRow,
} from "./questions";
import { ruleExample } from "./rule-example";
import { type SectionProps, usePage } from "./sections";

/** A list's end: one more, and while it has rows, its switch on the right edge as every switch here. */
function ListFoot({
  add,
  onAdd,
  label,
  rows,
  checked,
  onCheckedChange,
}: {
  add: string;
  onAdd: () => void;
  /** What the switch rules, for a screen reader. */
  label: string;
  rows: number;
  checked: boolean;
  onCheckedChange: (checked: boolean) => void;
}) {
  return (
    <div className={cn("flex items-center justify-between gap-3", rows > 0 && "mt-3")}>
      <Button size="sm" variant="secondary" icon={<Plus size={14} />} onClick={onAdd}>
        {add}
      </Button>
      {rows > 0 ? (
        <UseSwitch label={label} checked={checked} onCheckedChange={onCheckedChange} />
      ) : null}
    </div>
  );
}

/** A list's rows, a step quieter while its switch is off. */
function Rows({ off, children }: { off: boolean; children: ReactNode }) {
  return (
    <ul className={cn("flex flex-col gap-2 transition-opacity duration-150", off && "opacity-60")}>
      {children}
    </ul>
  );
}

// --- Login commands --------------------------------------------------------------------------

function TextLine({
  row,
  sensitive,
  onChange,
  label,
  placeholder,
  autoFocus,
  error,
}: {
  row: Extract<LoginRow, { kind: "text" }>;
  sensitive: string[];
  onChange: (text: string) => void;
  label: string;
  placeholder: string;
  autoFocus: boolean;
  error: string | null;
}) {
  const { t } = useTranslation();
  const secret = isSecretLine(row.text, sensitive);
  return (
    <div className="min-w-0 flex-1">
      {/* A password command turns secret as it is typed (the eye shows it on this computer). */}
      <SecretField
        aria-label={label}
        value={row.text}
        secret={secret}
        invalid={Boolean(error)}
        placeholder={placeholder}
        autoFocus={autoFocus}
        onChange={onChange}
      />
      {error ? (
        <div className="mt-1.5">
          <ErrorText>{error}</ErrorText>
        </div>
      ) : secret ? (
        <Hint className="mt-1.5">{t("afkSettings.login.secretNote")}</Hint>
      ) : null}
    </div>
  );
}

function ReplaceLine({
  row,
  onChange,
  onUndo,
  error,
  autoFocus,
}: {
  row: Extract<LoginRow, { kind: "replace" }>;
  onChange: (args: string) => void;
  onUndo: () => void;
  error: string | null;
  autoFocus: boolean;
}) {
  const { t } = useTranslation();
  return (
    <div className="min-w-0 flex-1">
      <div className="flex items-center gap-2">
        {/* The command stays in front of the field: only the password is typed again. */}
        <SecretField
          aria-label={t("afkClear.secret.newFor", { command: row.command })}
          value={row.args}
          command={row.command}
          placeholder={t("afkSettings.login.newSecret")}
          invalid={Boolean(error)}
          autoFocus={autoFocus}
          onChange={onChange}
        />
        <Button size="sm" variant="ghost" onClick={onUndo}>
          {t("afkSettings.login.undoReplace")}
        </Button>
      </div>
      {error ? (
        <div className="mt-1.5">
          <ErrorText>{error}</ErrorText>
        </div>
      ) : null}
    </div>
  );
}

function StoredLine({
  row,
  onReplace,
  error,
}: {
  row: Extract<LoginRow, { kind: "stored" }>;
  onReplace: () => void;
  error: string | null;
}) {
  const { t } = useTranslation();
  return (
    <div className="min-w-0 flex-1">
      {/* The padlock, the hidden password and "Değiştir" say it is kept: no gold "Kayıtlı" pill
          beside them (SHEET-UX). */}
      <SecretKept
        label={t("afkClear.secret.kept", { command: row.command })}
        prefix={row.command}
        invalid={Boolean(error)}
      >
        <Button size="sm" variant="ghost" icon={<PencilSimple size={14} />} onClick={onReplace}>
          {t(
            // A refused password: the row's button is the fix, in the page's own word for it.
            error === t("afkPanel.wrongPasswordSealed")
              ? "afkClear.fixPassword"
              : "afkSettings.login.replace",
          )}
        </Button>
      </SecretKept>
      {error ? (
        <div className="mt-1.5">
          <ErrorText>{error}</ErrorText>
        </div>
      ) : null}
    </div>
  );
}

/**
 * The login commands of one question. The client keeps them in one list with one switch, one wait and
 * one "first join only": those stand under "Gelişmiş" of both, and the order is the whole list's.
 */
export function LoginPart({
  draft,
  setDraft,
  errorFor,
  view,
  place,
  placeOf,
  onAdded,
}: SectionProps & {
  place: LoginPlace;
  placeOf: PlaceOf;
  /** A new line's question, kept until it is saved. */
  onAdded: (key: string, place: LoginPlace) => void;
}) {
  const { t } = useTranslation();
  const page = usePage(setDraft);
  const login = draft.page.loginCommands;
  const mine = draft.login.filter((row) => placeOf(row) === place);
  const setRows = (update: (rows: LoginRow[]) => LoginRow[]) =>
    setDraft((d) => ({ ...d, login: update(d.login) }));
  const setRow = (key: string, row: LoginRow) =>
    setRows((list) => list.map((r) => (r.key === key ? row : r)));
  // A new line and "Değiştirin" put the caret in the field (a draft reopened with one waits).
  const [focusKey, setFocusKey] = useState<string | null>(null);
  const add = () => {
    const row = newLoginRow();
    setFocusKey(row.key);
    onAdded(row.key, place);
    setDraft((d) => ({
      ...d,
      login: withLoginRow(d.login, row, place, placeOf),
      page: d.login.length
        ? d.page
        : { ...d.page, loginCommands: { ...d.page.loginCommands, enabled: true } },
    }));
  };
  const delayError = errorFor("login.delay");

  return (
    <div className="flex flex-col pt-1">
      {mine.length ? (
        <>
          {place === "login" && !view.keychainAvailable ? (
            <Hint tone="warn" className="mb-3">
              {t("afkSettings.login.keychainMissing")}
            </Hint>
          ) : null}
          <Rows off={!login.enabled}>
            {mine.map((row, i) => (
              <li key={row.key} className="flex items-start gap-2">
                {row.kind === "text" ? (
                  <TextLine
                    row={row}
                    sensitive={view.sensitiveCommands}
                    label={t("afkSettings.login.lineLabel", { n: i + 1 })}
                    placeholder={
                      place === "login"
                        ? t("setup.account.loginPlaceholder")
                        : t("afkSettings.login.placeholder")
                    }
                    autoFocus={focusKey === row.key}
                    error={errorFor(`login.${row.key}`)}
                    onChange={(text) => setRow(row.key, { ...row, text })}
                  />
                ) : row.kind === "stored" ? (
                  <StoredLine
                    row={row}
                    error={errorFor(`login.${row.key}`)}
                    onReplace={() => {
                      setFocusKey(row.key);
                      setRow(row.key, { ...row, kind: "replace", args: "" });
                    }}
                  />
                ) : (
                  <ReplaceLine
                    row={row}
                    autoFocus={focusKey === row.key}
                    error={errorFor(`login.${row.key}`)}
                    onChange={(args) => setRow(row.key, { ...row, args })}
                    onUndo={() =>
                      setRow(row.key, {
                        key: row.key,
                        kind: "stored",
                        index: row.index,
                        command: row.command,
                      })
                    }
                  />
                )}
                <div className="flex shrink-0 items-center">
                  {mine.length > 1 ? (
                    <>
                      <IconButton
                        label={t("afkSettings.moveUp")}
                        icon={<ArrowUp size={15} />}
                        size="sm"
                        disabled={i === 0}
                        onClick={() => setRows((list) => moveLoginRow(list, row.key, -1, placeOf))}
                      />
                      <IconButton
                        label={t("afkSettings.moveDown")}
                        icon={<ArrowDown size={15} />}
                        size="sm"
                        disabled={i === mine.length - 1}
                        onClick={() => setRows((list) => moveLoginRow(list, row.key, 1, placeOf))}
                      />
                    </>
                  ) : null}
                  <IconButton
                    label={t("afkSettings.login.remove")}
                    icon={<Trash size={15} />}
                    size="sm"
                    className="hover:text-flare-400"
                    onClick={() => setRows((list) => list.filter((r) => r.key !== row.key))}
                  />
                </div>
              </li>
            ))}
          </Rows>
        </>
      ) : null}
      {errorFor("login.list") ? (
        <div className="mt-2">
          <ErrorText>{errorFor("login.list")}</ErrorText>
        </div>
      ) : null}
      <ListFoot
        add={place === "login" ? t("setup.account.loginAdd") : t("afkSettings.login.add")}
        onAdd={add}
        label={t("afkSettings.sections.login")}
        rows={mine.length}
        checked={login.enabled}
        onCheckedChange={(v) => page.patch("loginCommands", { enabled: v })}
      />
      {mine.length ? (
        <Advanced
          summary={t(login.onlyFirstLogin ? "afkPage.login.firstOnly" : "afkPage.login.everyJoin", {
            delay: showNumber(login.delaySeconds),
          })}
          open={Boolean(delayError)}
        >
          <SettingRow lead title={t("afkSettings.login.delay")} error={delayError}>
            <NumberField
              label={t("afkSettings.login.delay")}
              value={login.delaySeconds}
              onChange={(v) => page.patch("loginCommands", { delaySeconds: v })}
              limit={LIMITS.loginDelay}
              unit={t("afkSettings.seconds")}
              invalid={Boolean(delayError)}
            />
          </SettingRow>
          <ToggleRow
            title={t("afkSettings.login.onlyFirst")}
            help={t("afkSettings.login.onlyFirstHelp")}
            checked={login.onlyFirstLogin}
            onCheckedChange={(v) => page.patch("loginCommands", { onlyFirstLogin: v })}
          />
        </Advanced>
      ) : null}
    </div>
  );
}

// --- Scheduler -------------------------------------------------------------------------------

function TaskCard({
  task,
  index,
  open,
  onToggle,
  onChange,
  onRemove,
  errorFor,
  sensitive,
}: {
  task: TaskRow;
  index: number;
  open: boolean;
  onToggle: () => void;
  sensitive: string[];
  onChange: (task: TaskRow) => void;
  onRemove: () => void;
  errorFor: SectionProps["errorFor"];
}) {
  const { t, i18n } = useTranslation();
  const set = (patch: Partial<TaskRow>) => onChange({ ...task, ...patch });
  const sec = t("afkSettings.seconds");
  const nameId = `task-${task.key}-name`;
  const actionId = `task-${task.key}-action`;
  const minError = errorFor(`task.${task.key}.min`);
  const maxError = errorFor(`task.${task.key}.max`);
  const actionError = errorFor(`task.${task.key}.action`);
  // The client's own syntax stays out of sight: the field holds what goes into the chat and the
  // launcher writes "send" before it. An action of another kind ("log …", "script …") stays as
  // written, the advanced way (SHEET-UX; the fourth look's P1).
  const chat = task.action === "" || SEND.test(task.action);
  const shown = chat ? task.action.replace(SEND, "") : task.action;
  const join = task.onLogin ? "every" : task.onFirstLogin ? "first" : "never";
  const never = join === "never" && !task.intervalEnabled;
  const problem = Boolean(minError ?? maxError ?? actionError);
  return (
    <FoldRow
      title={task.name.trim() || plainWords(shown, sensitive) || t("afkPage.task.fresh")}
      detail={taskTimes(task, t, i18n.language)}
      open={open}
      onToggle={onToggle}
      alert={problem}
      tools={
        <IconButton
          label={t("afkSettings.scheduler.remove")}
          icon={<Trash size={15} />}
          size="sm"
          className="hover:text-flare-400"
          onClick={onRemove}
        />
      }
    >
      <div className="flex items-start gap-3 pb-3">
        <Field label={t("afkSettings.scheduler.name")} htmlFor={nameId} className="w-[180px]">
          <Input
            id={nameId}
            value={task.name}
            placeholder={t("afkSettings.scheduler.namePlaceholder", { n: index + 1 })}
            className="h-9"
            onChange={(e) => set({ name: e.target.value })}
          />
        </Field>
        <Field
          label={chat ? t("afkPanel.task.line") : t("afkPanel.task.raw")}
          htmlFor={actionId}
          error={actionError}
          className="min-w-0 flex-1"
        >
          <Input
            id={actionId}
            value={shown}
            placeholder={t("afkPanel.task.linePlaceholder")}
            spellCheck={false}
            autoComplete="off"
            invalid={Boolean(actionError)}
            className="h-9 font-mono text-[13px]"
            onChange={(e) =>
              set({
                action: !chat
                  ? e.target.value
                  : e.target.value.trim()
                    ? `send ${e.target.value}`
                    : "",
              })
            }
          />
        </Field>
      </div>
      {/* When it runs: on every join, on the first one, or only at an interval (one choice, on the
          card's right edge: three like switches overlapped). A join may repeat at an interval too,
          on its own switch; "Yalnız aralıkla" is the repeat itself, so it turns it on and the switch
          goes (two controls for one thing read as a contradiction: QA-FIX-L's look). A task saved
          with neither keeps the switch, beside the line that says it never runs. */}
      <SettingRow title={t("afkPanel.task.onJoin")}>
        <Segmented<"every" | "first" | "never">
          value={join}
          onValueChange={(v) =>
            set(
              v === "never"
                ? { onLogin: false, onFirstLogin: false, intervalEnabled: true }
                : { onLogin: v === "every", onFirstLogin: v === "first" },
            )
          }
          label={t("afkPanel.task.onJoin")}
          options={[
            { value: "every", label: t("afkPanel.task.every") },
            { value: "first", label: t("afkPanel.task.first") },
            { value: "never", label: t("afkPanel.task.never") },
          ]}
        />
      </SettingRow>
      {join !== "never" || !task.intervalEnabled ? (
        <ToggleRow
          title={t("afkSettings.scheduler.interval")}
          checked={task.intervalEnabled}
          onCheckedChange={(v) => set({ intervalEnabled: v })}
        />
      ) : null}
      <Fold open={task.intervalEnabled}>
        <RangeRow title={t("afkPanel.interval")} errors={[minError, maxError]}>
          <NumberField
            label={t("afkSettings.min")}
            value={task.minSeconds}
            onChange={(v) => set({ minSeconds: v })}
            limit={LIMITS.taskSeconds}
            unit={sec}
            invalid={Boolean(minError)}
          />
          <NumberField
            label={t("afkSettings.max")}
            value={task.maxSeconds}
            onChange={(v) => set({ maxSeconds: v })}
            limit={LIMITS.taskSeconds}
            unit={sec}
            invalid={Boolean(maxError)}
          />
        </RangeRow>
      </Fold>
      {never ? (
        <Hint tone="warn" className="pb-3">
          {t("afkPanel.task.neverRuns")}
        </Hint>
      ) : null}
    </FoldRow>
  );
}

/** The client's chat action: what follows it goes into the chat. */
const SEND = /^send\s+/i;

/** The commands on a clock, in "Diğer Ayarlar". */
export function SchedulerList({ draft, setDraft, errorFor, view }: SectionProps) {
  const { t } = useTranslation();
  const page = usePage(setDraft);
  const { tasks } = draft;
  const enabled = draft.page.scheduler.enabled;
  const rows = useOpenRows(
    tasks
      .filter((task) => ["min", "max", "action"].some((f) => errorFor(`task.${task.key}.${f}`)))
      .map((task) => task.key),
  );
  const setTasks = (update: (tasks: TaskRow[]) => TaskRow[]) =>
    setDraft((d) => ({ ...d, tasks: update(d.tasks) }));
  const add = () => {
    const task = newTask();
    rows.show(task.key);
    setDraft((d) => ({
      ...d,
      tasks: [...d.tasks, task],
      page: d.tasks.length
        ? d.page
        : { ...d.page, scheduler: { ...d.page.scheduler, enabled: true } },
    }));
  };
  return (
    <div className="pb-3">
      {tasks.length ? (
        <Rows off={!enabled}>
          {tasks.map((task, i) => (
            <TaskCard
              key={task.key}
              task={task}
              index={i}
              open={rows.isOpen(task.key)}
              onToggle={() => rows.toggle(task.key)}
              errorFor={errorFor}
              sensitive={view.sensitiveCommands}
              onChange={(next) =>
                setTasks((list) => list.map((x) => (x.key === task.key ? next : x)))
              }
              onRemove={() => setTasks((list) => list.filter((x) => x.key !== task.key))}
            />
          ))}
        </Rows>
      ) : null}
      {errorFor("scheduler.list") ? (
        <div className="mt-2">
          <ErrorText>{errorFor("scheduler.list")}</ErrorText>
        </div>
      ) : null}
      <ListFoot
        add={t("afkSettings.login.add")}
        onAdd={add}
        label={t("afkPage.groups.tasks")}
        rows={tasks.length}
        checked={enabled}
        onCheckedChange={(v) => page.patch("scheduler", { enabled: v })}
      />
    </div>
  );
}

// --- Auto respond ----------------------------------------------------------------------------

/** A rule's three replies: to public chat, to private messages, to the server's own lines. */
type ReplyField = "reply" | "privateReply" | "otherReply";

/** Never asked: the helper's box shows only while `patterns` is there. */
const NOT_OFFERED = () => Promise.reject(new Error("ProBot AI is not offered here"));

function RuleCard({
  rule,
  name,
  open,
  onToggle,
  onChange,
  onRemove,
  errorFor,
  patterns,
  sensitive,
}: {
  rule: RuleRow;
  /** The account's name, in the chat the rule answers in. */
  name: string;
  open: boolean;
  onToggle: () => void;
  sensitive: string[];
  onChange: (rule: RuleRow) => void;
  onRemove: () => void;
  errorFor: SectionProps["errorFor"];
  patterns: SectionProps["patterns"];
}) {
  const { t } = useTranslation();
  const set = (patch: Partial<RuleRow>) => onChange({ ...rule, ...patch });
  const id = (field: string) => `rule-${rule.key}-${field}`;
  // ProBot AI builds the trigger from the player's words, as in a 7/24 Bulut rule (PATTERN-L): the
  // same box under the rule's first row. A desktop rule has no lasting id, so the sentence of a
  // pattern it made is kept for the account and the pattern.
  const { assist, box } = useRuleAssist({
    accountId: patterns?.accountId ?? "",
    ruleId: "rule",
    fieldId: id("pattern"),
    pattern: rule.pattern,
    regex: rule.isRegex,
    available: Boolean(patterns),
    suggest: patterns?.suggest ?? NOT_OFFERED,
    onChange: (pattern, isRegex) => set({ pattern, isRegex }),
  });
  const patternError = errorFor(`rule.${rule.key}.pattern`);
  const replyError = errorFor(`rule.${rule.key}.reply`);
  const cooldownError = errorFor(`rule.${rule.key}.cooldown`);
  // The client answers each kind of message with its own line, and stays quiet where it is empty
  // (MCC's action / actionprivate / actionother). "Yazanın adı" goes where the caret last was.
  const refs = {
    reply: useRef<HTMLInputElement>(null),
    privateReply: useRef<HTMLInputElement>(null),
    otherReply: useRef<HTMLInputElement>(null),
  };
  const [last, setLast] = useState<ReplyField>("reply");
  // The fields show "$u" by name; a chip goes in where the caret is, in those words.
  const tokens = useMemo(() => desktopTokens(t("afkPanel.rule.sender")), [t]);
  const insertSender = () => {
    const input = refs[last].current;
    const text = tokens.toShown(rule[last]);
    const start = input?.selectionStart ?? text.length;
    const end = input?.selectionEnd ?? start;
    const next = insertToken(text, start, end, tokens.toShown("$u"));
    set({ [last]: tokens.toStored(next.text) } as Partial<RuleRow>);
    requestAnimationFrame(() => {
      input?.focus();
      input?.setSelectionRange(next.caret, next.caret);
    });
  };
  const replyField = (field: ReplyField, label: string) => (
    <div className="flex min-w-0 flex-col gap-1.5">
      <label htmlFor={id(field)} className="text-[13px] font-medium text-bone-100">
        {label}
      </label>
      <TokenField
        id={id(field)}
        value={rule[field]}
        onChange={(value) => set({ [field]: value } as Partial<RuleRow>)}
        tokens={tokens}
        maxLength={Number.MAX_SAFE_INTEGER}
        placeholder={t(
          field === "reply" ? "afkSettings.respond.replyPlaceholder" : "afkPage.rule.noReply",
        )}
        invalid={Boolean(replyError)}
        inputRef={refs[field]}
        onFocus={() => setLast(field)}
      />
      {/* "+ Yazanın adı" under the field it adds to: the one typed in last (the first at start). */}
      {field === last ? (
        <div className="flex flex-wrap items-center gap-1.5 pt-0.5">
          <span aria-hidden className="mr-0.5 text-[12px] text-ash-400">
            {t("afkPanel.rule.insert")}
          </span>
          <InsertChip label={t("afkPanel.rule.insertSender")} onClick={insertSender}>
            {t("afkPanel.rule.sender")}
          </InsertChip>
        </div>
      ) : null}
    </div>
  );
  const reply = ruleReply(rule);
  const example = ruleExample(rule, {
    me: name,
    other: t("setup.plus.previewPlayer"),
    server: t("afkPage.rule.server"),
  });
  const problem = Boolean(patternError ?? replyError ?? cooldownError);
  return (
    <FoldRow
      title={
        rule.isRegex
          ? (assist?.sentence ?? rule.pattern.trim())
          : rule.pattern.trim()
            ? `"${rule.pattern.trim()}"`
            : t("afkPage.rule.fresh")
      }
      detail={reply ? tokens.toShown(plainWords(reply, sensitive)) : t("afkPage.rule.noReply")}
      open={open}
      onToggle={onToggle}
      alert={problem}
      tools={
        <IconButton
          label={t("afkSettings.respond.remove")}
          icon={<Trash size={15} />}
          size="sm"
          className="hover:text-flare-400"
          onClick={onRemove}
        />
      }
    >
      <div className="grid grid-cols-[minmax(0,2fr)_minmax(0,3fr)] items-start gap-x-4">
        {/* A plain phrase; a pattern is the advanced way under it (SHEET-UX). */}
        <div className="flex min-w-0 flex-col gap-3">
          <TriggerField
            id={id("pattern")}
            value={rule.pattern}
            regex={rule.isRegex}
            onChange={(pattern, isRegex) => set({ pattern, isRegex })}
            placeholder={t("afkSettings.respond.patternPlaceholder")}
            error={patternError}
            maxLength={MAX_PATTERN_CHARS}
            assist={assist}
          />
          {/* What it does, as the game's chat shows it. */}
          {example.length ? <GameChat messages={example} /> : null}
        </div>
        <div className="flex min-w-0 flex-col gap-3">
          {replyField("reply", t("afkSettings.respond.reply"))}
          {replyField("privateReply", t("afkSettings.respond.privateReply"))}
          {replyField("otherReply", t("afkSettings.respond.otherReply"))}
          {replyError ? <ErrorText>{replyError}</ErrorText> : null}
        </div>
      </div>
      {box}
      <div className="mt-3 flex items-center gap-2 pb-3">
        <span className="text-[13px] text-ash-300">{t("afkPanel.rule.cooldown")}</span>
        <NumberField
          label={t("afkPanel.rule.cooldown")}
          value={rule.cooldownSeconds}
          onChange={(v) => set({ cooldownSeconds: v })}
          limit={LIMITS.cooldown}
          unit={t("afkSettings.seconds")}
          invalid={Boolean(cooldownError)}
        />
      </div>
      {cooldownError ? (
        <div className="-mt-1.5 pb-3">
          <ErrorText>{cooldownError}</ErrorText>
        </div>
      ) : null}
      {/* On the card's right edge, as every switch of the panel. */}
      <ToggleRow
        title={t("afkPanel.rule.ownerOnly")}
        help={t("afkPanel.rule.ownerDesktop")}
        checked={rule.ownersOnly}
        onCheckedChange={(v) => set({ ownersOnly: v })}
      />
    </FoldRow>
  );
}

/** "Biri yazınca ne desin?": the rules, each folded to what it answers. */
export function RepliesPart({ draft, setDraft, errorFor, patterns, name, view }: SectionProps) {
  const { t } = useTranslation();
  const page = usePage(setDraft);
  const r = draft.page.autoRespond;
  const { rules } = draft;
  // An unfinished rule opens by itself (one just added, or one a draft came back with).
  const rows = useOpenRows(
    rules
      .filter((rule) =>
        ["pattern", "reply", "cooldown"].some((f) => errorFor(`rule.${rule.key}.${f}`)),
      )
      .map((rule) => rule.key),
    () => rules.find((rule) => !rule.pattern.trim())?.key ?? null,
  );
  const setRules = (update: (rules: RuleRow[]) => RuleRow[]) =>
    setDraft((d) => ({ ...d, rules: update(d.rules) }));
  const add = () => {
    const rule = newRule();
    rows.show(rule.key);
    setDraft((d) => ({
      ...d,
      rules: [...d.rules, rule],
      page: d.rules.length
        ? d.page
        : { ...d.page, autoRespond: { ...d.page.autoRespond, enabled: true } },
    }));
  };
  // For patterns only: shown once a rule has one (or while it is on).
  const colors = r.matchColors || rules.some((rule) => rule.isRegex);
  return (
    <div className="flex flex-col pt-1">
      {rules.length ? (
        <Rows off={!r.enabled}>
          {rules.map((rule) => (
            <RuleCard
              key={rule.key}
              rule={rule}
              name={name}
              open={rows.isOpen(rule.key)}
              onToggle={() => rows.toggle(rule.key)}
              errorFor={errorFor}
              patterns={patterns}
              sensitive={view.sensitiveCommands}
              onChange={(next) =>
                setRules((list) => list.map((x) => (x.key === rule.key ? next : x)))
              }
              onRemove={() => setRules((list) => list.filter((x) => x.key !== rule.key))}
            />
          ))}
        </Rows>
      ) : null}
      {errorFor("respond.list") ? (
        <div className="mt-2">
          <ErrorText>{errorFor("respond.list")}</ErrorText>
        </div>
      ) : null}
      <ListFoot
        add={t("afkSettings.respond.add")}
        onAdd={add}
        label={t("afkPanel.sections.replies")}
        rows={rules.length}
        checked={r.enabled}
        onCheckedChange={(v) => page.patch("autoRespond", { enabled: v })}
      />
      {rules.length ? (
        <Advanced summary={t("afkPage.rule.sound")}>
          <ToggleRow
            title={t("afkSettings.respond.sound")}
            checked={r.soundEnabled}
            onCheckedChange={(v) => page.patch("autoRespond", { soundEnabled: v })}
          />
          {colors ? (
            <ToggleRow
              title={t("afkSettings.respond.colors")}
              checked={r.matchColors}
              onCheckedChange={(v) => page.patch("autoRespond", { matchColors: v })}
            />
          ) : null}
        </Advanced>
      ) : null}
    </div>
  );
}
