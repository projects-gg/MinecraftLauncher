// The "Ayarlar" tab of an account of this computer, as questions (AFK-PAGE): the ones a 7/24 Bulut
// account and afk.projects.gg ask, each one line with what it holds now, opening in place into its
// fields. A question with unsaved edits carries the gold dot, one with a field to fix the flare mark,
// and the change bar docks under the list while something is unsaved. The player may leave at any
// time; the edits wait as a draft.
import { ArrowsClockwise, Copy } from "@phosphor-icons/react";
import { Button, toast } from "@pl/ui";
import { useMutation, useQueries, useQuery, useQueryClient } from "@tanstack/react-query";
import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import { copyErrorDetails } from "@/features/content/jobs";
import { useDebounced } from "@/features/content/use-content";
import { type AfkAccount, type AfkSettingsView, api } from "@/lib/api";
import { cloudApi } from "../cloud/api";
import { PlusChangeDock } from "../cloud/plus/change-dock";
import { ACCOUNT_ITEMS } from "../cloud/setup/answers";
import {
  QuestionList,
  QuestionRow,
  QuestionsSkeleton,
  SettingsColumn,
} from "../cloud/setup/question-list";
import { revealProblem, revealQuestion } from "../cloud/setup/reveal";
import { useGuardedConnect } from "../cloud/use-cloud";
import { isFriendly, runAfk } from "../errors";
import { stoppedOnLogin, stoppedOnPassword } from "../primary-action";
import { useAfkReconnect } from "../reconnect";
import { useIssueText } from "./controls";
import {
  draftKey,
  type HeldDraft,
  rebaseDraft,
  toastUnsaved,
  useAfkDrafts,
  useOnScreen,
} from "./drafts";
import { LoginPart, RepliesPart } from "./list-sections";
import {
  type Draft,
  fromDraft,
  fromServerIssues,
  type Issue,
  isDirty,
  type LoginRow,
  needsReconnect,
  passwordIssue,
  patternIssue,
  toDraft,
  validate,
} from "./model";
import {
  hereAnswers,
  type LoginPlace,
  loginPlace,
  QUESTIONS,
  type Question,
  questionOf,
  unsavedQuestions,
} from "./questions";
import { useReadBack } from "./read-back";
import { MorePart, type RulePatterns, type SectionProps, ServerPart } from "./sections";

/** A client runs with the saved settings of its start: new ones apply after a reconnect. */
const isActive = (account: AfkAccount) =>
  ["starting", "connecting", "connected"].includes(account.state.kind);

/** A failure shown in place: one sentence, the error itself kept for "Ayrıntıları kopyala". */
interface Failure {
  message: string;
  error: unknown;
}

const failure = (error: unknown, fallback: string): Failure => ({
  // Anything but a worded command error (IPC failure, programming error) is not for the player.
  message: isFriendly(error) ? error.message : fallback,
  error,
});

/** The client still runs with older saved settings (saved without reconnecting). */
function StaleBanner({ account }: { account: AfkAccount }) {
  const { t } = useTranslation();
  const reconnect = useAfkReconnect();
  if (!account.settingsChanged || !isActive(account)) return null;
  return (
    <div className="mb-4 flex items-center gap-3 rounded-[var(--radius-panel)] bg-white/[0.035] py-2.5 pr-2.5 pl-3.5 ring-1 ring-white/7">
      <ArrowsClockwise size={17} className="shrink-0 text-gold-300" aria-hidden />
      <p className="min-w-0 flex-1 text-[13px] text-bone-100">{t("afkSettings.stale")}</p>
      <Button
        size="sm"
        variant="secondary"
        icon={<ArrowsClockwise size={14} />}
        disabled={reconnect.isPending}
        onClick={() => reconnect.mutate(account.id)}
      >
        {t("afkSettings.reconnect")}
      </Button>
    </div>
  );
}

function CopyDetails({ error }: { error: unknown }) {
  const { t } = useTranslation();
  return (
    <Button
      size="sm"
      variant="ghost"
      icon={<Copy size={14} />}
      onClick={() => void copyErrorDetails(error)}
    >
      {t("common.copyDetails")}
    </Button>
  );
}

function LoadFailed({
  failed,
  retrying,
  onRetry,
}: {
  failed: Failure;
  retrying: boolean;
  onRetry: () => void;
}) {
  const { t } = useTranslation();
  return (
    <div className="flex flex-1 flex-col items-center justify-center gap-2 p-10 text-center">
      <p className="font-display text-lg font-semibold text-bone-50">
        {t("afkSettings.loadFailed")}
      </p>
      <p className="max-w-[46ch] text-[13px] text-ash-400">{failed.message}</p>
      <div className="mt-3 flex gap-2">
        <Button variant="secondary" onClick={onRetry} disabled={retrying}>
          {t("common.retry")}
        </Button>
        <CopyDetails error={failed.error} />
      </div>
    </div>
  );
}

/**
 * Auto-respond patterns the AFK client could not use, checked by the backend once typing pauses
 * (the same check runs again on save). A result is only shown while the rule still has the
 * pattern it was given for, so no stale error flickers while typing.
 */
function usePatternIssues(draft: Draft): Issue[] {
  const settled = useDebounced(draft.rules, 350);
  const checked = draft.page.autoRespond.enabled
    ? settled.filter((rule) => rule.pattern.trim())
    : [];
  const results = useQueries({
    queries: checked.map((rule) => ({
      queryKey: ["afk-pattern", rule.pattern.trim(), rule.isRegex],
      queryFn: () => api.afkCheckPattern(rule.pattern, rule.isRegex),
      staleTime: Number.POSITIVE_INFINITY,
    })),
  });
  const issues: Issue[] = [];
  checked.forEach((rule, index) => {
    const problem = results[index]?.data;
    const now = draft.rules.find((r) => r.key === rule.key);
    if (
      problem &&
      now &&
      now.pattern.trim() === rule.pattern.trim() &&
      now.isRegex === rule.isRegex
    )
      issues.push(patternIssue(rule.key, problem));
  });
  return issues;
}

const heldHere = (slot: string) =>
  useAfkDrafts.getState().held[slot] as HeldDraft<Draft> | undefined;

/** "reconnect": a running account takes the settings now; "connect": one stopped on its password. */
type SaveMode = "save" | "reconnect" | "connect";

function Editor({
  account,
  view,
  onSaved,
  aiPatterns,
  fix,
  onFixTaken,
}: {
  account: AfkAccount;
  view: AfkSettingsView;
  /** Saved: the stored settings are read again (the editor then starts from them). */
  onSaved: () => Promise<unknown>;
  /** "ProBot AI ile kalıp kur" in the rules: the overview's `desktopPatterns` (PATTERN-L). */
  aiPatterns: boolean;
  /** "Şifreyi Düzeltin": to the login commands, once. */
  fix: boolean;
  onFixTaken: () => void;
}) {
  const { t } = useTranslation();
  const queryClient = useQueryClient();
  const issueText = useIssueText();
  const slot = draftKey("desktop", account.id);
  // The sentence of a pattern ProBot AI made is kept per account, apart from the cloud's ids.
  const patterns = useMemo<RulePatterns | undefined>(
    () =>
      aiPatterns
        ? { accountId: `desktop:${account.id}`, suggest: cloudApi.suggestPatternHere }
        : undefined,
    [aiPatterns, account.id],
  );
  const hold = useAfkDrafts((s) => s.hold);
  const baseline = useMemo(() => toDraft(view.settings), [view.settings]);
  // Edits left when the panel last closed come back over what is stored now.
  const [draft, setDraftState] = useState<Draft>(() => {
    const held = heldHere(slot);
    return held ? rebaseDraft(held.draft, held.base, baseline) : baseline;
  });
  // Where each login command sits: as saved, or where it was added (until it is saved).
  const [added, setAdded] = useState<ReadonlyMap<string, LoginPlace>>(
    () => (heldHere(slot)?.added as ReadonlyMap<string, LoginPlace> | undefined) ?? new Map(),
  );
  const saved = useMemo(() => new Map(baseline.login.map((row) => [row.key, row])), [baseline]);
  const placeOf = useCallback(
    (row: LoginRow) => loginPlace(row, saved, added, view.sensitiveCommands),
    [saved, added, view.sensitiveCommands],
  );
  // Stopped on a password the server refused: the question holding the login line opens, marked
  // (AFK-CLEAR, as a 7/24 Bulut account's); else the one where edits wait; else all stay folded.
  const onPassword = stoppedOnPassword(account.state);
  const loginQuestion = (): Question => {
    const line = passwordIssue(draft, baseline, view.sensitiveCommands);
    return line ? questionOf(line, draft, placeOf) : "login";
  };
  const [open, setOpen] = useState<Question | null>(() => {
    // The login plugin's time ran out again and again: the login is what to fix then too.
    if (onPassword || stoppedOnLogin(account.state)) return loginQuestion();
    const waiting = unsavedQuestions(draft, baseline, placeOf);
    return QUESTIONS.find((question) => waiting.has(question)) ?? null;
  });
  // How many saves changed each question: its row plays its item and its answer once.
  const [saves, setSaves] = useState<Partial<Record<Question, number>>>({});
  const [submitted, setSubmitted] = useState(false);
  const [serverIssues, setServerIssues] = useState<Issue[]>([]);
  const [saveError, setSaveError] = useState<Failure | null>(null);
  const [dock, setDock] = useState<HTMLElement | null>(null);
  const [settling, setSettling] = useState(false);
  const active = isActive(account);
  // Counts the saves the backend took and the edits dropped: the address field then shows what was
  // kept, not a pasted link (SMALLS-L3). Counted when the save is taken, not when it is read back.
  const [revision, setRevision] = useState(0);
  // A save is read back before the editor starts from it: meanwhile nothing is held and the bar's
  // buttons wait, then the edits give way to the stored settings and the bar slides away. An edit made
  // meanwhile stays.
  const readBack = useReadBack(
    baseline,
    (stored) => {
      setDraftState(stored);
      setAdded(new Map());
      setSubmitted(false);
      setServerIssues([]);
      setSaveError(null);
    },
    (before, stored) => setDraftState((held) => rebaseDraft(held, before, stored)),
  );

  const dirty = isDirty(draft, baseline);
  useEffect(() => {
    if (!readBack.waiting()) hold(slot, dirty ? { draft, base: baseline, added } : null);
  }, [hold, slot, dirty, draft, baseline, added, readBack]);

  const setDraft = (update: (d: Draft) => Draft) => {
    readBack.cancel();
    setDraftState(update);
    setServerIssues([]);
    setSaveError(null);
  };

  const patternIssues = usePatternIssues(draft);
  const issues = useMemo(() => {
    const own = [...validate(draft).filter((i) => submitted || !i.structural), ...patternIssues];
    const fields = new Set(own.map((i) => i.field));
    return [...own, ...serverIssues.filter((i) => !fields.has(i.field))];
  }, [draft, submitted, serverIssues, patternIssues]);

  // Shown with the rest, never blocking (a save is how it gets fixed).
  const password = onPassword ? passwordIssue(draft, baseline, view.sensitiveCommands) : null;
  const shown = password ? [...issues, password] : issues;
  const guardedConnect = useGuardedConnect();
  const errorFor = (field: string) => issueText(shown.find((i) => i.field === field));
  const openFolder = () => runAfk(api.afkOpenFolder(account.id), t("afk.openFolderFailed"));
  const unsaved = unsavedQuestions(draft, baseline, placeOf);
  const marked = new Set(shown.map((issue) => questionOf(issue, draft, placeOf)));

  const goTo = (question: Question) => {
    setOpen(question);
    requestAnimationFrame(() => revealQuestion(question));
  };
  const goToProblem = (question: Question) => {
    setOpen(question);
    requestAnimationFrame(() => revealProblem(question));
  };

  // biome-ignore lint/correctness/useExhaustiveDependencies: runs when the player asks for it
  useEffect(() => {
    if (!fix) return;
    goTo(loginQuestion());
    onFixTaken();
  }, [fix]);

  const onScreen = useOnScreen();
  const save = useMutation({
    mutationFn: (_mode: SaveMode) => api.afkSaveSettings(account.id, fromDraft(draft)),
    onSuccess: (result, mode) => {
      if (result.status === "invalid") {
        if (!onScreen()) return toastUnsaved(t, account.nickname);
        const found = fromServerIssues(result.issues, draft);
        setServerIssues(found);
        if (found[0]) goToProblem(questionOf(found[0], draft, placeOf));
        return;
      }
      readBack.expect();
      setSettling(true);
      setRevision((n) => n + 1);
      setSaves((counts) => {
        const next = { ...counts };
        for (const question of unsaved) next[question] = (next[question] ?? 0) + 1;
        return next;
      });
      hold(slot, null);
      void queryClient.invalidateQueries({ queryKey: ["afk"] });
      const done = t("afkSettings.saved", { name: account.nickname });
      if (mode === "connect") {
        // The password typed again: this connect clears the stop (it asks first while the same
        // account runs in 7/24 Bulut).
        guardedConnect(account);
        toast.success(done, { description: t("afkClear.savedConnecting") });
      } else if (result.reconnectNeeded && mode === "reconnect") {
        runAfk(api.afkReconnect(account.id), t("afkSettings.reconnectFailed"));
        toast.success(done, { description: t("afkSettings.savedReconnecting") });
      } else if (result.reconnectNeeded) {
        toast.success(done, {
          description: t("afkSettings.savedReconnect"),
          duration: 10_000,
          action: {
            label: t("afkSettings.reconnect"),
            onClick: () => runAfk(api.afkReconnect(account.id), t("afkSettings.reconnectFailed")),
          },
        });
      } else {
        toast.success(done);
      }
      // The read-back itself reaches the editor a tick after this settles (useReadBack).
      void onSaved().finally(() => setSettling(false));
    },
    onError: (error) => {
      if (onScreen()) setSaveError(failure(error, t("afkSettings.saveFailed")));
      else toastUnsaved(t, account.nickname);
    },
  });

  const submit = (mode: SaveMode) => {
    setSubmitted(true);
    const found = [...validate(draft), ...patternIssues];
    if (found.length) {
      // The open question's own first; else the first one with something to fix.
      const questions = found.map((issue) => questionOf(issue, draft, placeOf));
      const question = questions.find((q) => q === open) ?? questions[0];
      if (question) goToProblem(question);
      return;
    }
    save.mutate(mode);
  };

  const discard = () => {
    hold(slot, null);
    setDraftState(baseline);
    setAdded(new Map());
    setRevision((n) => n + 1);
    setSubmitted(false);
    setServerIssues([]);
    setSaveError(null);
  };

  // Ctrl+S saves (without the reconnect: the safe choice for a shortcut).
  const shortcut = useRef(() => {});
  shortcut.current = () => {
    if (dirty && !save.isPending && !settling) submit("save");
  };
  useEffect(() => {
    const onKey = (event: KeyboardEvent) => {
      if (!(event.ctrlKey || event.metaKey) || event.altKey || event.shiftKey) return;
      if (event.key.toLowerCase() !== "s") return;
      event.preventDefault();
      shortcut.current();
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, []);

  // A mark on screen holds the save (the refused password's never: saving is its fix).
  const blocking = issues.length > 0;
  const pending = save.isPending ? save.variables : null;
  // On a running account the main action applies the settings right away; on one stopped on its
  // password it connects again (saving alone left the stop in place).
  const mainMode: SaveMode =
    active && needsReconnect(draft, baseline) ? "reconnect" : onPassword ? "connect" : "save";

  const bar = (
    <PlusChangeDock
      dock={dock}
      open={dirty || Boolean(saveError) || blocking}
      label={t("afkPanel.barLabel")}
    >
      <div className="min-w-0 flex-1 text-[13px]">
        {saveError ? (
          <div className="flex items-center gap-2">
            <p role="alert" className="min-w-0 text-flare-400">
              {saveError.message}
            </p>
            <CopyDetails error={saveError.error} />
          </div>
        ) : blocking ? (
          <p role="alert" className="text-pretty text-flare-400">
            {t("afkSettings.fixErrors")}
          </p>
        ) : (
          <p className="text-pretty text-ash-300">{t("afkSettings.dirty")}</p>
        )}
      </div>
      <Button variant="ghost" onClick={discard} disabled={save.isPending || settling || !dirty}>
        {t("afkSettings.cancel")}
      </Button>
      {/* While the bar says to fix the marked fields first, saving waits (SHEET-UX). */}
      {mainMode !== "save" ? (
        <Button
          variant="secondary"
          onClick={() => submit("save")}
          disabled={!dirty || blocking || save.isPending || settling}
        >
          {pending === "save" ? t("afkSettings.saving") : t("afkPanel.saveOnly")}
        </Button>
      ) : null}
      <Button
        variant="primary"
        onClick={() => submit(mainMode)}
        disabled={!dirty || blocking || save.isPending || settling}
      >
        {pending === mainMode
          ? t("afkSettings.saving")
          : mainMode === "reconnect"
            ? t("afkSettings.saveReconnect")
            : mainMode === "connect"
              ? t("afkClear.saveConnect")
              : t("afkSettings.save")}
      </Button>
    </PlusChangeDock>
  );

  const part: SectionProps = {
    draft,
    setDraft,
    errorFor,
    view,
    name: account.nickname,
    onOpenFolder: openFolder,
    revision,
    patterns,
  };
  const loginPart = (place: LoginPlace) => (
    <LoginPart
      {...part}
      place={place}
      placeOf={placeOf}
      onAdded={(key, at) => setAdded((map) => new Map(map).set(key, at))}
    />
  );
  const fields = (question: Question) => {
    switch (question) {
      case "server":
        return <ServerPart {...part} />;
      case "login":
      case "join":
        return loginPart(question);
      case "replies":
        return <RepliesPart {...part} />;
      case "more":
        return <MorePart {...part} />;
    }
  };
  const answers = hereAnswers(draft, view, placeOf, t);

  return (
    <SettingsColumn dockRef={setDock} bar={bar}>
      <StaleBanner account={account} />
      <QuestionList label={t("setup.questionsLabel")}>
        {QUESTIONS.map((question) => (
          <QuestionRow
            key={question}
            id={question}
            item={ACCOUNT_ITEMS[question]}
            question={
              question === "more" ? t("setup.other") : t(`setup.account.questions.${question}`)
            }
            answer={answers[question]}
            open={open === question}
            onToggle={() => setOpen((now) => (now === question ? null : question))}
            dirty={unsaved.has(question)}
            alert={marked.has(question)}
            saves={saves[question]}
          >
            {fields(question)}
          </QuestionRow>
        ))}
      </QuestionList>
    </SettingsColumn>
  );
}

/** The stored settings, held by the account's page: a look at another tab never reads them anew. */
export function useStoredSettings(id: string) {
  return useQuery({
    queryKey: ["afk-settings", id],
    queryFn: () => api.afkSettings(id),
    staleTime: 0,
    gcTime: 0,
    refetchOnWindowFocus: false,
  });
}

/** How old the read settings may be when their tab opens again. */
export const FRESH_MS = 30_000;

export function HereSettings({
  account,
  stored,
  aiPatterns,
  fix,
  onFixTaken,
}: {
  account: AfkAccount;
  stored: ReturnType<typeof useStoredSettings>;
  /** "ProBot AI ile kalıp kur" in the rules: the overview's `desktopPatterns` (PATTERN-L). */
  aiPatterns: boolean;
  fix: boolean;
  onFixTaken: () => void;
}) {
  const { t } = useTranslation();
  const { data: view, error: loadError, refetch, isFetching, dataUpdatedAt } = stored;
  // biome-ignore lint/correctness/useExhaustiveDependencies: once, as the tab opens
  useEffect(() => {
    if (dataUpdatedAt > 0 && Date.now() - dataUpdatedAt > FRESH_MS) void refetch();
  }, []);
  if (view) {
    return (
      <Editor
        account={account}
        view={view}
        onSaved={() => refetch()}
        aiPatterns={aiPatterns}
        fix={fix}
        onFixTaken={onFixTaken}
      />
    );
  }
  if (loadError) {
    return (
      <LoadFailed
        failed={failure(loadError, t("afkSettings.loadFailedHint"))}
        retrying={isFetching}
        onRetry={() => void refetch()}
      />
    );
  }
  return <QuestionsSkeleton rows={QUESTIONS.length} />;
}
