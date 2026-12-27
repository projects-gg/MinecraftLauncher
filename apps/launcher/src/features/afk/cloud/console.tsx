// A cloud account's "Canlı" tab on its page (AFK-PAGE). Its console, as the desktop console: the
// machine's masked lines while the tab is on screen (the socket closes when it is left or the window
// leaves the screen), earlier lines on request, and a command line. A password command is sealed by
// the backend before it leaves the launcher; nothing typed is echoed, the server's answer shows.
//
// With the cloud features (CAFK-FEAT) and only while the service offers them: the console's kinds
// (colours, the chips, "Adın geçenler", search, "İndir") and the status strip; the Envanter tab
// beside Konsol, on a solid panel (inside glass Chromium resamples the inventory's pixels). With
// console looks (CONSOLE-COLOR, Studio's switch, with the kinds or without) lines show in the
// game's colours: a part's hover as the game's tooltip, a part's command or link waiting in the
// command line's place for the player's word, a suggestion filling the command line, a copy
// copying. Dialog cards (DIALOG-CARD) follow their own switch the same way. With room for both
// the console keeps its place and the inventory and movement stand beside it instead of in tabs. Auto-fishing and auto-mining (FISHMINE) add "Balık" and "Kazma" the same way, while the
// account has them on; both tabs share one stream, on while either is on screen.
import { ArrowDown, ArrowUp, Key, PaperPlaneRight } from "@phosphor-icons/react";
import {
  Button,
  cn,
  enter,
  IconButton,
  leave,
  TabPanel,
  Tabs,
  Tooltip,
  toast,
  useMotionPrefs,
} from "@pl/ui";
import {
  CONSOLE_TEXTS,
  ConsoleActionCard,
  type ConsoleClick,
  ConsoleDirection,
  ConsoleText,
  copiedPreview,
  type DialogAct,
  DialogCard,
  type DialogMenu,
  type DialogMenuLabels,
  DialogMenus,
  DialogWaiting,
  type Dialog as ServerDialog,
  safeDialog,
  safeMenus,
} from "@pl/ui/console";
import { fill, safeInvItem } from "@pl/ui/inventory";
import { useQueryClient } from "@tanstack/react-query";
import { AnimatePresence, motion } from "motion/react";
import {
  type KeyboardEvent,
  type ReactNode,
  useCallback,
  useEffect,
  useLayoutEffect,
  useRef,
  useState,
} from "react";
import { useTranslation } from "react-i18next";
import type { CloudBars, CloudInvItem } from "@/bindings";
import { uiLocale } from "@/lib/format";
import { openWebLink } from "@/lib/links";
import { TEXT_LINK } from "@/lib/text-link";
import { useWindowAway } from "@/lib/window-away";
import { useWide } from "../account/use-wide";
import { isFriendly } from "../errors";
import { SecretField } from "../secret";
import { type CloudAccount, type CloudLiveEvent, cloudApi } from "./api";
import { AutoPanel } from "./auto/auto-panel";
import { type AutoMode, autoShown } from "./auto/model";
import { type CloudAuto, useCloudAuto } from "./auto/use-cloud-auto";
import {
  consoleShows,
  type KindFilter,
  type KindLine,
  kindTone,
  splitAtName,
  visibleLines,
} from "./console-kinds";
import { ConsoleStrip } from "./console-strip";
import { ConsoleTools } from "./console-tools";
import { InventoryPanel, useInventoryArt } from "./inventory/inventory-panel";
import { toInvItem } from "./inventory/model";
import { MovementPanel } from "./movement/movement-panel";
import { movementShown } from "./movement/use-cloud-movement";
import { useAccountReach, useMachineAway } from "./reach";
import { looksSensitive } from "./sensitive";
import { issueKey, textProblem } from "./settings-model";
import { consoleShut, isInGame, stoppedOnPassword } from "./status";
import { type PanelTab, storeAccount, useCloudUi } from "./use-cloud";

type Line = KindLine;
type LinkStatus = "connecting" | "live" | "reconnecting" | "replaced" | "ended" | "refused";

/** The newest lines kept on screen. */
const KEEP = 1000;
/** How close to the end still counts as reading the newest lines (px). */
const STICK_PX = 32;
/** Lines typed per account this session, newest last: ↑ and ↓ walk through them. */
const histories = new Map<string, string[]>();

/**
 * A hover's item as the inventory shows it: typed by pl_cloud_afk, then checked field by field by
 * @pl/ui's safeInvItem (bounded plain text, the console's forbidden characters out).
 */
const hoverItem = (raw: unknown) => safeInvItem(toInvItem(raw as CloudInvItem));

/** A line's time as the console shows it. */
function clockOf(at: number): string {
  return new Date(at * 1000).toLocaleTimeString(uiLocale(), {
    hour: "2-digit",
    minute: "2-digit",
    second: "2-digit",
  });
}

/** A clicked command or link waiting for the player's word, with whose line it came from. */
interface Pending {
  click: ConsoleClick;
  who: string | null;
  clock: string;
}

function Banner({
  status,
  hostOnline,
  noHost,
  onReopen,
}: {
  status: LinkStatus;
  hostOnline: boolean;
  noHost: boolean;
  onReopen: () => void;
}) {
  const { t } = useTranslation();
  const text = noHost
    ? t("cloudAfk.console.noHost")
    : status === "replaced"
      ? t("cloudAfk.console.replaced")
      : status === "ended"
        ? t("cloudAfk.console.ended")
        : status === "refused"
          ? t("cloudAfk.console.refused")
          : status === "reconnecting"
            ? t("cloudAfk.console.linkLost")
            : !hostOnline
              ? t("cloudAfk.console.hostOffline")
              : null;
  return (
    <AnimatePresence initial={false}>
      {text ? (
        // A quiet line in the text colour, the action beside it in gold: no coloured box
        // (projects-taste; AFK-CLEAR's card notes).
        <motion.p
          key={text}
          role="status"
          className="flex items-center gap-2 border-b border-white/8 bg-white/[0.035] px-5 py-2 text-[12.5px] text-bone-100"
          initial={{ opacity: 0 }}
          animate={{ opacity: 1, transition: enter(0.2) }}
          exit={{ opacity: 0, transition: leave(0.14) }}
        >
          <span className="min-w-0 flex-1">{text}</span>
          {status === "replaced" ? (
            <button
              type="button"
              onClick={onReopen}
              className={cn(TEXT_LINK, "shrink-0 font-medium")}
            >
              {t("cloudAfk.console.reopen")}
            </button>
          ) : null}
        </motion.p>
      ) : null}
    </AnimatePresence>
  );
}

/**
 * One console line: its time, its words in its kind's colour, a private line's name standing out;
 * with console looks its words in the game's colours (a part without one in the kind's colour).
 */
function LineText({
  line,
  clock,
  onInventory,
  looks,
  lang,
  onPart,
}: {
  line: Line;
  clock: string;
  onInventory?: () => void;
  looks: boolean;
  lang: "tr" | "en";
  /** A part's click; absent while nothing can be sent. */
  onPart?: (line: Line, click: ConsoleClick) => void;
}) {
  const { t } = useTranslation();
  // Your own reply names the player it went to: never their name standing out as its author.
  const dir = line.c === "pm" ? line.dir : null;
  const parts = dir === "out" ? null : splitAtName(line);
  const onClick = useCallback((click: ConsoleClick) => onPart?.(line, click), [line, onPart]);
  const plain = parts ? (
    <>
      {parts[0]}
      <span className="text-gold-300">{parts[1]}</span>
      {parts[2]}
    </>
  ) : (
    line.text
  );
  return (
    <p className={cn("break-words", kindTone(line))}>
      <span className="mr-2 text-ash-400 tabular-nums select-none">{clock}</span>
      <ConsoleDirection dir={dir} lang={lang} />
      {looks && line.st ? (
        <ConsoleText
          text={line.text}
          st={line.st}
          ev={line.ev}
          lang={lang}
          onClick={onPart ? onClick : undefined}
          itemOf={hoverItem}
        >
          {plain}
        </ConsoleText>
      ) : (
        plain
      )}
      {line.goto === "inventory" && onInventory ? (
        <button
          type="button"
          onClick={onInventory}
          // The launcher's inline action: underlined bone words, never gold (design.md §2).
          className="ml-2 cursor-pointer rounded-sm font-sans text-[12px] font-medium text-bone-100 underline decoration-white/35 underline-offset-[3px] outline-none transition-[text-decoration-color,scale] duration-150 select-none hover:decoration-bone-100 focus-visible:ring-2 focus-visible:ring-gold-300 active:scale-[0.97]"
        >
          {t("cloudAfkFeat.console.showInInventory")}
        </button>
      ) : null}
    </p>
  );
}

export function CloudConsole({
  account,
  skewMs,
  view: tab,
  onView: setTab,
  focus = false,
  onStart,
  onRestart,
  onOpenSettings,
}: {
  account: CloudAccount;
  skewMs: number;
  /** What the address asks for; one the account does not have falls back to the console. */
  view: PanelTab;
  onView: (view: PanelTab) => void;
  /** Opened to type in (or to walk with): the command line or the movement panel takes the focus. */
  focus?: boolean;
  onStart: () => void;
  /** "Şimdi yeniden bağla" (the inventory comes at the next connection). */
  onRestart: () => void;
  onOpenSettings: () => void;
}) {
  const { t, i18n } = useTranslation();
  const lang = i18n.language === "en" ? "en" : "tr";
  const { reduce } = useMotionPrefs();
  const away = useWindowAway();
  const queryClient = useQueryClient();
  const id = account.id;
  const host = account.host ?? null;
  const [layoutRef, wide] = useWide(TWO_COLUMNS_PX);
  const rootRef = useRef<HTMLElement>(null);
  // Each by its own switch: with console kinds off a 4.2.5 client still brings the looks and the
  // dialogs beside the classic console (afk-host 0.3.4's side events).
  const { kinds, looks, dialogCards } = consoleShows(account.features);
  const [inventoryGone, setInventoryGone] = useState(false);
  const [movementGone, setMovementGone] = useState(false);
  const [fishingGone, setFishingGone] = useState(false);
  const [miningGone, setMiningGone] = useState(false);
  const inventory =
    (account.features?.inventory?.mode ?? "off") !== "off" && Boolean(host) && !inventoryGone;
  const movement = movementShown(account) && !movementGone;
  const fishing = autoShown(account, "fishing") && !fishingGone;
  const mining = autoShown(account, "mining") && !miningGone;
  // The tabs beside the console, in the card menu's order.
  const sideTabs: SideTab[] = [
    ...(inventory ? (["inventory"] as const) : []),
    ...(movement ? (["movement"] as const) : []),
    ...(fishing ? (["fishing"] as const) : []),
    ...(mining ? (["mining"] as const) : []),
  ];
  const tabbed = sideTabs.length > 0;
  const shownTab: PanelTab = tab !== "console" && sideTabs.includes(tab) ? tab : "console";
  const [lines, setLines] = useState<Line[]>([]);
  const [status, setStatus] = useState<LinkStatus>("connecting");
  const [hostOnline, setHostOnline] = useState(true);
  const [skipped, setSkipped] = useState(0);
  const [earlierBusy, setEarlierBusy] = useState(false);
  const [earlierDone, setEarlierDone] = useState(false);
  const [text, setText] = useState("");
  const [sendError, setSendError] = useState<string | null>(null);
  const [sending, setSending] = useState(false);
  const [recall, setRecall] = useState<number | null>(null);
  const [unseen, setUnseen] = useState(false);
  const [attempt, setAttempt] = useState(0);
  const [filter, setFilter] = useState<KindFilter>("all");
  const [query, setQuery] = useState("");
  const [bars, setBars] = useState<CloudBars | null>(null);
  const [pending, setPending] = useState<Pending | null>(null);
  // The server's open dialog as its card shows it (DIALOG-CARD; none: the game's waiting screen in
  // its place, client 4.2.5), and a press on its way.
  const [dialog, setDialog] = useState<{
    rev: number;
    dialog: ServerDialog | null;
    at: number;
  } | null>(null);
  // What the server's pause screen and quick actions key open (client 4.2.5).
  const [menus, setMenus] = useState<DialogMenuLabels>({});
  const [menuError, setMenuError] = useState<string | null>(null);
  const [pressing, setPressing] = useState(false);
  const inputRef = useRef<HTMLInputElement>(null);
  const draft = useRef("");
  const listRef = useRef<HTMLDivElement>(null);
  const atEnd = useRef(true);
  const accountRef = useRef(account);
  accountRef.current = account;
  const art = useInventoryArt(account);
  const inventoryUnavailable = useCallback(() => setInventoryGone(true), []);
  const movementUnavailable = useCallback(() => setMovementGone(true), []);
  const fishingUnavailable = useCallback(() => setFishingGone(true), []);
  const miningUnavailable = useCallback(() => setMiningGone(true), []);

  // This account's console is the one on screen (what the live sockets say of its machine counts
  // for it: useCloudReachFeed).
  useEffect(() => {
    useCloudUi.getState().setConsole(id);
    return () => {
      if (useCloudUi.getState().consoleId === id) useCloudUi.getState().setConsole(null);
    };
  }, [id]);

  const onEvent = useCallback(
    (event: CloudLiveEvent) => {
      const current = accountRef.current;
      switch (event.kind) {
        case "status":
          if (event.host === current.host) setStatus(event.status);
          break;
        case "hello":
          // A new connection watches again: the machine sends the strip anew if it holds any.
          if (event.host === current.host) {
            setBars(null);
            setDialog(null);
            setMenus({});
            setHostOnline(event.online);
          }
          break;
        case "machine":
          if (event.host === current.host) {
            setHostOnline(event.online);
            // What the server kept on screen is not known any more: a return brings it anew.
            if (!event.online) {
              setBars(null);
              setDialog(null);
              setMenus({});
            }
          }
          break;
        case "dialog": {
          if (event.acct !== current.id) break;
          let checked: ServerDialog | null = null;
          try {
            checked = event.dialog === null ? null : safeDialog(JSON.parse(event.dialog));
          } catch {
            checked = null;
          }
          // A new dialog or its close: an error of an earlier press or line no longer applies.
          setSendError(null);
          setMenuError(null);
          setDialog(
            checked || event.wait
              ? { rev: event.rev, dialog: checked, at: Date.now() / 1000 }
              : null,
          );
          break;
        }
        case "menus": {
          if (event.acct !== current.id) break;
          try {
            setMenus(safeMenus(JSON.parse(event.menus)));
          } catch {
            setMenus({});
          }
          break;
        }
        case "state":
          if (event.acct === current.id)
            storeAccount(queryClient, { ...current, live: event.live });
          break;
        case "lines":
          if (event.acct !== current.id) break;
          if (event.skipped) setSkipped((n) => n + event.skipped);
          setLines((old) =>
            event.snapshot ? event.lines.slice(-KEEP) : [...old, ...event.lines].slice(-KEEP),
          );
          break;
        case "bars":
          if (event.acct === current.id) setBars(event.bars);
          break;
        case "problem":
          if (event.code === "host_offline") setHostOnline(false);
          break;
      }
    },
    [queryClient],
  );

  useEffect(() => cloudApi.onLive(onEvent), [onEvent]);

  // The socket runs only while this tab is on screen.
  useEffect(() => {
    void attempt;
    if (!host || away) return;
    let alive = true;
    // A watch brings the strip again when the server shows one: nothing stale stays.
    setBars(null);
    cloudApi.watch(id).catch(() => {
      if (alive) setStatus("refused");
    });
    return () => {
      alive = false;
      void cloudApi.unwatch(id);
    };
  }, [id, host, away, attempt]);

  const shown = kinds ? visibleLines(lines, filter, account.name, query) : lines;
  const last = shown.at(-1);
  const lastKey = `${shown.length}|${last?.at ?? ""}|${last?.text ?? ""}|${shownTab}`;

  // New lines are followed while the player reads the end; otherwise a button offers the way down.
  // biome-ignore lint/correctness/useExhaustiveDependencies: runs for every new line
  useLayoutEffect(() => {
    const list = listRef.current;
    if (!list || !shown.length) return;
    if (atEnd.current) list.scrollTop = list.scrollHeight;
    else setUnseen(true);
  }, [lastKey]);

  // A new chip or search, or coming back to the console, starts at the newest line.
  // biome-ignore lint/correctness/useExhaustiveDependencies: runs when the view changes
  useLayoutEffect(() => {
    atEnd.current = true;
    setUnseen(false);
    const list = listRef.current;
    if (list) list.scrollTop = list.scrollHeight;
  }, [filter, query, shownTab]);

  const onScroll = () => {
    const list = listRef.current;
    if (!list) return;
    atEnd.current = list.scrollHeight - list.scrollTop - list.clientHeight < STICK_PX;
    if (atEnd.current) setUnseen(false);
  };

  // The window's size changes: the newest lines stay in view.
  const attachList = useCallback((el: HTMLDivElement | null) => {
    listRef.current = el;
    if (!el || typeof ResizeObserver === "undefined") return;
    const observer = new ResizeObserver(() => {
      if (atEnd.current) el.scrollTop = el.scrollHeight;
    });
    observer.observe(el);
    return () => {
      observer.disconnect();
      listRef.current = null;
    };
  }, []);

  const toEnd = () => {
    const list = listRef.current;
    if (!list) return;
    atEnd.current = true;
    list.scrollTo({ top: list.scrollHeight, behavior: reduce ? "auto" : "smooth" });
    setUnseen(false);
  };

  const loadEarlier = async () => {
    setEarlierBusy(true);
    try {
      const first = lines[0];
      const page = await cloudApi.logs(id, first ? first.at : null);
      const list = listRef.current;
      const before = list?.scrollHeight ?? 0;
      setLines((old) => [...page.lines, ...old].slice(-KEEP * 2));
      if (!page.lines.length || !page.next) setEarlierDone(true);
      // The lines the player was reading stay where they are.
      requestAnimationFrame(() => {
        if (list) list.scrollTop += list.scrollHeight - before;
      });
    } catch (error) {
      setSendError(isFriendly(error) ? error.message : t("cloudAfk.console.sendFailed"));
    } finally {
      setEarlierBusy(false);
    }
  };

  const running = isInGame(account);
  // Its machine out of reach (CLOUD-STALE): the title says what was known last, the strip goes, and
  // the line waits for the connection, since nothing typed could reach the game; so do a start and
  // a password fix, as on the card.
  const stale = useAccountReach(account).stale;
  const unreachable = useMachineAway(account);
  const canType = running && !stale;
  const shut = consoleShut(account);
  const sensitive = looksSensitive(text);

  /** A typed line, or a clicked command the player said yes to: the same checks, the same way. */
  const deliver = async (line: string, typed: boolean) => {
    if (!line || !canType || sending) return;
    // The settings' rule and words (pl_cloud_afk::check_text): said here, nothing is sent.
    const problem = textProblem(line);
    if (problem) {
      const key = issueKey({ place: "console", index: null, field: "text", problem });
      setSendError(t(`cloudAfk.settings.issues.${key}`));
      return;
    }
    setSending(true);
    setSendError(null);
    if (typed) {
      const list = histories.get(account.id) ?? [];
      if (list.at(-1) !== line) list.push(line);
      if (list.length > 50) list.splice(0, list.length - 50);
      histories.set(account.id, list);
      setRecall(null);
      setText("");
    }
    atEnd.current = true;
    try {
      await cloudApi.send(account.id, line);
    } catch (error) {
      setSendError(isFriendly(error) ? error.message : t("cloudAfk.console.sendFailed"));
      // Nothing typed is lost: the line comes back unless a new one was started.
      if (typed) setText((current) => current || line);
    } finally {
      setSending(false);
    }
  };
  const send = () => deliver(text.trim(), true);

  // A part's click: a command or a link waits for the player's word, a suggestion fills the
  // command line (nothing is sent), a copy copies. The AFK+ agent never sees these.
  const onPart = useCallback(
    (line: Line, click: ConsoleClick) => {
      switch (click.a) {
        case "run_command":
        case "open_url":
          setPending({
            click,
            who: line.c === "chat" || line.c === "pm" ? (line.who ?? null) : null,
            clock: clockOf(line.at),
          });
          return;
        case "suggest_command":
          setText(click.v);
          setSendError(null);
          setRecall(null);
          requestAnimationFrame(() => inputRef.current?.focus());
          return;
        case "copy_to_clipboard":
          navigator.clipboard.writeText(click.v).then(
            // What was copied, shown (a part never copies something the player has not seen).
            () => toast(fill(CONSOLE_TEXTS[lang].copiedValue, { value: copiedPreview(click.v) })),
            () => undefined,
          );
      }
    },
    [lang],
  );
  const closePending = () => {
    setPending(null);
    requestAnimationFrame(() => inputRef.current?.focus());
  };
  const confirmPending = () => {
    if (!pending) return;
    const { click } = pending;
    closePending();
    if (click.a === "run_command") void deliver(click.v, false);
    else if (click.a === "open_url") openWebLink(click.v);
  };

  // A press on the server's dialog card: a command only as the card asked the player (the card
  // builds it; the service, the machine and the client check it again). The dialog's next frame
  // shows what came of it.
  const pressDialog = async (act: DialogAct) => {
    if (!dialog || pressing) return;
    setPressing(true);
    setSendError(null);
    try {
      await cloudApi.dialog(account.id, { rev: dialog.rev, ...act });
    } catch (error) {
      setSendError(isFriendly(error) ? error.message : t("cloudAfk.console.sendFailed"));
    } finally {
      setPressing(false);
    }
  };
  // The card's own clicks: a confirmed link opens, a suggestion fills the command line (shown again
  // once the dialog closes), a copy copies.
  const onDialogClick = (click: ConsoleClick) => {
    if (click.a === "open_url") openWebLink(click.v);
    else if (click.a === "suggest_command") setText(click.v);
    else if (click.a === "copy_to_clipboard") {
      navigator.clipboard.writeText(click.v).then(
        () => toast(fill(CONSOLE_TEXTS[lang].copiedValue, { value: copiedPreview(click.v) })),
        () => undefined,
      );
    }
  };
  // A menu of the server's pause screen or quick actions key: opens as the game opens it (its
  // dialog comes as a card).
  const openMenu = async (menu: DialogMenu) => {
    if (pressing) return;
    setPressing(true);
    setMenuError(null);
    try {
      await cloudApi.dialog(account.id, { open: menu });
    } catch (error) {
      setMenuError(isFriendly(error) ? error.message : t("cloudAfk.console.sendFailed"));
    } finally {
      setPressing(false);
    }
  };
  const card =
    dialogCards && dialog?.dialog && !pending ? { ...dialog, dialog: dialog.dialog } : null;
  const waiting = dialogCards && dialog && !dialog.dialog && !pending ? dialog : null;

  const onKeyDown = (event: KeyboardEvent<HTMLInputElement>) => {
    const list = histories.get(account.id) ?? [];
    if (event.key === "ArrowUp" && list.length) {
      event.preventDefault();
      if (recall === null) draft.current = text;
      const next = recall === null ? list.length - 1 : Math.max(0, recall - 1);
      setRecall(next);
      setText(list[next] ?? "");
    } else if (event.key === "ArrowDown" && recall !== null) {
      event.preventDefault();
      const next = recall + 1;
      if (next >= list.length) {
        setRecall(null);
        setText(draft.current);
      } else {
        setRecall(next);
        setText(list[next] ?? "");
      }
    }
  };

  const consoleBody = (
    <>
      {kinds ? (
        <>
          <ConsoleTools
            account={account}
            filter={filter}
            onFilter={setFilter}
            query={query}
            onQuery={setQuery}
          />
          <ConsoleStrip bars={canType ? bars : null} skewMs={skewMs} />
        </>
      ) : null}
      <div className="relative min-h-0 flex-1">
        <div
          ref={attachList}
          onScroll={onScroll}
          className="absolute inset-0 overflow-y-auto px-5 py-3 font-mono text-[12.5px] leading-relaxed"
          data-selectable
          role="log"
          aria-live="polite"
          aria-relevant="additions"
        >
          {!earlierDone && lines.length > 0 ? (
            <div className="mb-2 flex justify-center font-sans">
              {/* The older lines are the machine's: out of reach, they wait (CLOUD-STALE). */}
              <Tooltip content={t("cloudStale.waits")} disabled={!unreachable}>
                <span className="inline-flex">
                  <Button
                    variant="ghost"
                    size="sm"
                    icon={<ArrowUp size={13} />}
                    disabled={earlierBusy || unreachable}
                    onClick={() => void loadEarlier()}
                  >
                    {t("cloudAfk.console.earlier")}
                  </Button>
                </span>
              </Tooltip>
            </div>
          ) : null}
          {shown.length ? (
            shown.map((line, index) => (
              <LineText
                // biome-ignore lint/suspicious/noArrayIndexKey: lines arrive in order and are never edited
                key={`${line.at}-${index}`}
                line={line}
                clock={clockOf(line.at)}
                onInventory={inventory ? () => setTab("inventory") : undefined}
                looks={looks}
                lang={lang}
                onPart={canType ? onPart : undefined}
              />
            ))
          ) : (
            <p className="flex h-full items-center justify-center font-sans text-[13px] text-ash-400">
              {lines.length
                ? query.trim()
                  ? t("cloudAfkFeat.console.noSearchMatch")
                  : t("cloudAfkFeat.console.noMatch")
                : stale
                  ? t("cloudStale.console.noLines")
                  : status === "connecting" && host
                    ? t("cloudAfk.console.connecting")
                    : t("cloudAfk.console.empty")}
            </p>
          )}
          {skipped ? (
            <p className="mt-1 font-sans text-[12px] text-ash-400">
              {t("cloudAfk.console.skipped", { count: skipped })}
            </p>
          ) : null}
        </div>
        <AnimatePresence>
          {unseen ? (
            <motion.div
              key="unseen"
              className="pointer-events-none absolute inset-x-0 bottom-3 flex justify-center"
              initial={{ opacity: 0, transform: reduce ? "none" : "translateY(6px)" }}
              animate={{
                opacity: 1,
                transform: reduce ? "none" : "translateY(0px)",
                transition: enter(0.2),
              }}
              exit={{ opacity: 0, transition: leave(0.14) }}
            >
              <button
                type="button"
                onClick={toEnd}
                className="pointer-events-auto flex h-8 cursor-pointer items-center gap-1.5 rounded-full bg-obsidian-800/95 px-3 text-[12.5px] font-medium text-bone-50 shadow-[0_8px_24px_rgb(34_6_6/0.5)] ring-1 ring-white/12 transition-[background-color,transform,scale] duration-150 outline-none hover:bg-obsidian-700 focus-visible:ring-2 focus-visible:ring-gold-300 active:scale-[0.97]"
              >
                <ArrowDown size={14} weight="bold" aria-hidden />
                {t("cloudAfk.console.newMessages")}
              </button>
            </motion.div>
          ) : null}
        </AnimatePresence>
      </div>
      {pending ? (
        <div className="border-t border-white/8 px-5 py-4">
          <ConsoleActionCard
            click={pending.click}
            lang={lang}
            who={pending.who}
            clock={pending.clock}
            busy={sending}
            onConfirm={confirmPending}
            onCancel={closePending}
          />
        </div>
      ) : null}
      {card ? (
        <div className="border-t border-white/8 px-5 py-4">
          <DialogCard
            key={card.rev}
            dialog={card.dialog}
            lang={lang}
            clock={clockOf(card.at)}
            busy={pressing}
            error={sendError}
            onAct={(act) => void pressDialog(act)}
            onClick={onDialogClick}
          />
        </div>
      ) : null}
      {waiting ? (
        <div className="border-t border-white/8 px-5 py-4">
          <DialogWaiting
            key={waiting.rev}
            lang={lang}
            busy={pressing}
            error={sendError}
            onBack={() => void pressDialog({ cancel: true })}
          />
        </div>
      ) : null}
      <form
        className={cn(
          "flex flex-col gap-2 border-t border-white/8 px-5 py-4",
          (pending || card || waiting) && "hidden",
        )}
        onSubmit={(event) => {
          event.preventDefault();
          void send();
        }}
      >
        {/* What the server's pause screen and quick actions key open (client 4.2.5). */}
        {dialogCards && canType ? (
          <DialogMenus
            menus={menus}
            lang={lang}
            busy={pressing}
            onOpen={(menu) => void openMenu(menu)}
          />
        ) : null}
        {dialogCards && menuError ? (
          <p role="alert" className="text-[12.5px] text-flare-400">
            {menuError}
          </p>
        ) : null}
        <div className="flex gap-2">
          {/* A password command turns secret as it is typed (secret.tsx: the AFK surfaces' one
              look for secret lines). */}
          <SecretField
            ref={inputRef}
            aria-label={t("cloudAfk.console.input")}
            placeholder={
              canType
                ? t("cloudAfk.console.input")
                : stale
                  ? t("cloudStale.console.offline")
                  : t(`cloudAfk.console.shut.${shut}`)
            }
            value={text}
            secret={sensitive && canType}
            mono={canType}
            disabled={!canType}
            maxLength={256}
            onChange={(next) => {
              setText(next);
              setSendError(null);
            }}
            onKeyDown={onKeyDown}
            // Shut, its words say why: a still field rather than a faded one, so they stay
            // readable (a placeholder's ash-500 under 60 % read at about 2:1).
            className="h-[34px] disabled:border-white/6 disabled:bg-white/[0.02] disabled:opacity-100 disabled:placeholder:text-ash-400"
          />
          {canType ? (
            <IconButton
              label={t("cloudAfk.console.send")}
              icon={<PaperPlaneRight size={18} weight="fill" />}
              type="submit"
              disabled={sending || !text.trim()}
            />
          ) : stoppedOnPassword(account) ? (
            // A start would stop again: the settings open on the login line (AFK-CLEAR). Its machine
            // out of reach, it waits with its reason one hover away (CLOUD-STALE).
            <Tooltip content={t("cloudStale.waits")} disabled={!unreachable}>
              <span className="inline-flex">
                <Button
                  variant={unreachable ? "secondary" : "bone"}
                  icon={<Key size={15} weight="bold" />}
                  disabled={unreachable}
                  onClick={onOpenSettings}
                >
                  {t("afkClear.fixPassword")}
                </Button>
              </span>
            </Tooltip>
          ) : !unreachable && shut === "start" ? (
            // Its machine out of reach, a start waits as on the card (CLOUD-STALE).
            <Button variant="secondary" onClick={onStart}>
              {t("cloudAfk.actions.start")}
            </Button>
          ) : null}
        </div>
        {/* One reserved line: the note or the error fades in place, nothing moves. */}
        <div className="grid min-h-[18px]">
          <AnimatePresence initial={false}>
            {sendError || (sensitive && canType) ? (
              <motion.p
                key={sendError ? "error" : "sealed"}
                role={sendError ? "alert" : "status"}
                className={cn(
                  "[grid-area:1/1] text-[12.5px] leading-[18px]",
                  // A note, not an action: never gold.
                  sendError ? "text-flare-400" : "text-ash-400",
                )}
                initial={{ opacity: 0 }}
                animate={{ opacity: 1, transition: enter(0.15) }}
                exit={{ opacity: 0, transition: leave(0.1) }}
              >
                {sendError ?? t("afkClear.secret.consoleNote")}
              </motion.p>
            ) : null}
          </AnimatePresence>
        </div>
      </form>
    </>
  );

  const tabLabels: Record<SideTab, string> = {
    inventory: t("cloudAfkFeat.tabs.inventory"),
    movement: t("cloudAfkMove.tab"),
    fishing: t("cloudAfkAuto.tabs.fishing"),
    mining: t("cloudAfkAuto.tabs.mining"),
  };
  const tabItem = (value: SideTab) => ({ value, label: tabLabels[value] });
  /** The inventory, in a tab of its own or beside the console. */
  const inventoryPart = (active: boolean) => (
    <InventoryPanel
      account={account}
      active={active}
      link={attempt}
      art={art.art}
      titleGlyph={art.titleGlyph}
      onReconnect={onRestart}
      onOpenSettings={onOpenSettings}
      onUnavailable={inventoryUnavailable}
    />
  );
  const movementPart = (active: boolean) => (
    <MovementPanel
      account={account}
      active={active}
      link={attempt}
      onReconnect={onRestart}
      onUnavailable={movementUnavailable}
    />
  );
  /** A mode's panel: both read the console's one auto stream. */
  const autoPart = (mode: AutoMode, auto: CloudAuto) => (
    <AutoPanel
      mode={mode}
      account={account}
      auto={auto}
      onReconnect={onRestart}
      onUnavailable={mode === "fishing" ? fishingUnavailable : miningUnavailable}
    />
  );
  const sidePart = (value: SideTab, active: boolean, auto: CloudAuto) =>
    value === "inventory"
      ? inventoryPart(active)
      : value === "movement"
        ? movementPart(active)
        : autoPart(value, auto);
  // Beside the console, the side tabs share one place (the first one while the console is chosen).
  const sideTab: SideTab = shownTab !== "console" ? shownTab : (sideTabs[0] ?? "inventory");

  // What is on screen beside or instead of the console: the auto stream runs only then.
  const beside = wide && tabbed;
  const visible = beside ? sideTab : shownTab;
  // As the page opens on it: the movement panel, so W, A, S, D walk at once, else the command line.
  // The one and the two columns are not the same fields: when the width turns out to be the other
  // (known once it is on screen), the focus that went with them comes back.
  const placed = useRef(false);
  // biome-ignore lint/correctness/useExhaustiveDependencies: as it opens, and as the columns change
  useEffect(() => {
    if (!focus || (placed.current && document.activeElement !== document.body)) return;
    placed.current = true;
    const panel =
      shownTab === "movement"
        ? rootRef.current?.querySelector<HTMLElement>("[data-movement-panel]")
        : null;
    (panel ?? inputRef.current)?.focus({ preventScroll: true });
  }, [beside]);

  const attachRoot = useCallback(
    (element: HTMLElement | null) => {
      rootRef.current = element;
      return layoutRef(element);
    },
    [layoutRef],
  );

  return (
    <section
      ref={attachRoot}
      aria-label={t("cloudAfkFeat.tabs.label")}
      className="flex min-h-0 flex-1 flex-col"
    >
      <AutoStream
        account={account}
        visible={visible === "fishing" || visible === "mining"}
        link={attempt}
      >
        {(auto) => (
          <>
            <Banner
              status={status}
              hostOnline={hostOnline}
              noHost={!host}
              onReopen={() => {
                setStatus("connecting");
                setAttempt((n) => n + 1);
              }}
            />
            {beside ? (
              <div className="flex min-h-0 flex-1">
                <section
                  aria-label={t("cloudAfkFeat.tabs.console")}
                  className="flex min-h-0 min-w-0 flex-1 flex-col pt-1"
                >
                  {consoleBody}
                </section>
                <div className="flex w-[clamp(400px,42%,560px)] shrink-0 flex-col border-l border-white/8">
                  {sideTabs.length > 1 ? (
                    <Tabs
                      value={sideTab}
                      onValueChange={setTab}
                      label={t("cloudAfkFeat.tabs.label")}
                      items={sideTabs.map(tabItem)}
                      className="[&>[role=tablist]]:px-3.5"
                    >
                      {sideTabs.map((value) => (
                        <TabPanel key={value} value={value} className="px-5 pt-5">
                          {sidePart(value, sideTab === value, auto)}
                        </TabPanel>
                      ))}
                    </Tabs>
                  ) : (
                    <div className="min-h-0 flex-1 overflow-y-auto px-5 pt-5 pb-4">
                      {sidePart(sideTab, true, auto)}
                    </div>
                  )}
                </div>
              </div>
            ) : tabbed ? (
              <Tabs
                value={shownTab}
                onValueChange={setTab}
                label={t("cloudAfkFeat.tabs.label")}
                items={[
                  { value: "console", label: t("cloudAfkFeat.tabs.console") },
                  ...sideTabs.map(tabItem),
                ]}
                className="[&>[role=tablist]]:px-3.5"
              >
                <TabPanel value="console" className="flex flex-col overflow-hidden pt-1">
                  {consoleBody}
                </TabPanel>
                {sideTabs.map((value) => (
                  <TabPanel key={value} value={value} className="px-5 pt-5">
                    {sidePart(value, shownTab === value, auto)}
                  </TabPanel>
                ))}
              </Tabs>
            ) : (
              consoleBody
            )}
          </>
        )}
      </AutoStream>
    </section>
  );
}

type SideTab = Exclude<PanelTab, "console">;

/** From this width the console and what stands beside it both have room. */
const TWO_COLUMNS_PX = 900;

/**
 * The account's one auto stream for both tabs, so a switch between "Balık" and "Kazma" keeps it and
 * what it showed.
 */
function AutoStream({
  account,
  visible,
  link,
  children,
}: {
  account: CloudAccount;
  visible: boolean;
  link: number;
  children: (auto: CloudAuto) => ReactNode;
}) {
  const auto = useCloudAuto(account, visible, link);
  return <>{children(auto)}</>;
}
