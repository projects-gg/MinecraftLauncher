import { cn, Switch, scrollBehavior } from "@pl/ui";
import { motion } from "motion/react";
import {
  type ComponentProps,
  cloneElement,
  createContext,
  isValidElement,
  type ReactNode,
  type Ref,
  useContext,
  useEffect,
  useId,
  useRef,
  useState,
} from "react";

/** How long the row a landing asked for stays lit: its plate fades in, holds, fades out. */
export const ARRIVAL_MS = 1800;

/** How long a landing waits for a row that comes with its page's data (voice chat's, a flag's). */
const LANDING_WAIT_MS = 1500;

/** The row the page just landed on (`Row`'s `setting`), and when: it lights up once. */
export const SettingArrival = createContext<{ id: string; at: number } | null>(null);

/**
 * The heading of a group of rows: one look on every page. Brighter and larger than its rows' help, so
 * it parts the page, and under the page's own 17 px title.
 */
export const GROUP_TITLE = "font-display text-title font-semibold text-bone-100";

/** The rows that depend on the one above them stand a step in (`Nest`). */
export const STEP_IN = "ml-5 border-t border-white/6";

/**
 * A long page's rows by topic (SET-GROUPS; the owner, 24 Dec 2026: "ayarlar biraz dağınık"): a small
 * heading over its rows, no box and no line of its own. A real heading, and the group carries its
 * name, so a screen reader says "Sunucu Pencereleri" before "Şifreler Gizlensin". The rows start
 * right under it and the next group keeps its distance; the last row of a group ends without a line.
 * A group whose rows are all away (a feature switched off in Studio) takes its heading with it.
 * There is no smaller heading inside a group: a part that needs a name is a group of its own.
 * `note`: one line under a heading that does not explain itself; `action`: a control at the
 * heading's right end; `setting` names the whole group for a landing. A page of a few rows on one
 * topic needs no group.
 */
export function Group({
  title,
  note,
  action,
  setting,
  ref,
  children,
}: {
  title: string;
  note?: string;
  action?: ReactNode;
  setting?: string;
  ref?: Ref<HTMLDivElement>;
  children: ReactNode;
}) {
  const id = useId();
  return (
    // biome-ignore lint/a11y/useSemanticElements: a fieldset's legend cannot share its line with an action
    <div
      ref={ref}
      role="group"
      aria-labelledby={id}
      aria-describedby={note ? `${id}-note` : undefined}
      data-setting={setting}
      // Right under the page's title the first group starts closer.
      className={cn(
        "mt-9 scroll-mt-4 first:mt-3.5 has-[>div:last-child:empty]:hidden [h2+&]:mt-3.5",
        setting && "relative isolate",
      )}
    >
      <ArrivalPlate setting={setting} />
      <div className="flex min-h-7 items-center justify-between gap-3">
        <h3 id={id} tabIndex={setting ? -1 : undefined} className={cn(GROUP_TITLE, "outline-none")}>
          {title}
        </h3>
        {action}
      </div>
      {note ? (
        <p id={`${id}-note`} className="max-w-[56ch] text-[12.5px] text-ash-300">
          {note}
        </p>
      ) : null}
      <div>{children}</div>
    </div>
  );
}

/**
 * A row and the rows that depend on it, a step in under it (`STEP_IN`, on the element that holds
 * them: it may come and go with the row above). The step has its own line and one line ends both.
 */
export function Nest({ lead, children }: { lead: ReactNode; children: ReactNode }) {
  return (
    // Each `Row` ends its own wrapper, so it draws no line of its own.
    <div className="border-b border-white/6 last:border-b-0">
      <div>{lead}</div>
      {children}
    </div>
  );
}

/**
 * A quiet plate behind the row a landing asked for, for a moment (the row is `relative isolate`).
 * Opacity only, so reduced motion keeps it.
 */
export function ArrivalPlate({ setting }: { setting: string | undefined }) {
  const arrival = useContext(SettingArrival);
  if (!setting || arrival?.id !== setting) return null;
  return (
    <motion.span
      key={arrival.at}
      aria-hidden
      className="pointer-events-none absolute -inset-x-3 inset-y-1 -z-10 rounded-md bg-white/[0.06]"
      initial={{ opacity: 0 }}
      animate={{ opacity: [0, 1, 1, 0] }}
      transition={{ duration: ARRIVAL_MS / 1000, times: [0, 0.12, 0.7, 1], ease: "easeOut" }}
    />
  );
}

/**
 * One setting: its title and help on the left, its control on the right (a longer label grows
 * left, never wraps the control). `helpId` names the help line, so a control other than a switch
 * can be described by it. `setting` names the row for a landing (`useSettingLanding`); `under` is what
 * the setting needs below its line (a question asked in place).
 */
export function Row({
  title,
  help,
  helpId: helpIdProp,
  setting,
  under,
  children,
}: {
  title: string;
  help?: ReactNode;
  helpId?: string;
  setting?: string;
  under?: ReactNode;
  children: ReactNode;
}) {
  const id = useId();
  const helpId = helpIdProp ?? `${id}-help`;
  // A row whose control is a switch also toggles on a click on its words: its title and help
  // become the switch's label (a target as wide as the row, POLISH2). The switch is named by
  // the title and described by the help (POLISH3: a screen reader read the title only).
  const toggle =
    isValidElement<ComponentProps<typeof Switch>>(children) && children.type === Switch;
  // A switch that does nothing here is dimmed, and its title with it; the help says why.
  const held = toggle && children.props.disabled;
  const control = toggle
    ? cloneElement(children, { id, describedBy: help ? helpId : undefined })
    : children;
  const words = (
    <>
      <span
        className={cn("block text-[13.5px] font-medium", held ? "text-ash-300" : "text-bone-50")}
      >
        {title}
      </span>
      {help ? (
        <span id={helpId} className="mt-0.5 block max-w-[56ch] text-[12.5px] text-ash-300">
          {help}
        </span>
      ) : null}
    </>
  );
  return (
    <div
      data-setting={setting}
      className={cn(
        "border-b border-white/6 py-3.5 last:border-b-0",
        // The switch lifts while the pointer is on its words too (`hovered:`).
        toggle && "switch-row",
        // A row a landing may light up holds its plate behind its words.
        setting && "relative isolate",
      )}
    >
      <ArrivalPlate setting={setting} />
      <div className="flex items-center justify-between gap-6">
        {toggle ? (
          <label htmlFor={id} className={cn("min-w-0", held ? "cursor-default" : "cursor-pointer")}>
            {words}
          </label>
        ) : (
          <div className="min-w-0">{words}</div>
        )}
        <div className="shrink-0">{control}</div>
      </div>
      {under}
    </div>
  );
}

/** A setting that takes the row's whole width: a slider or a field with its words over it. */
export function WideRow({ setting, children }: { setting?: string; children: ReactNode }) {
  return (
    <div
      data-setting={setting}
      className={cn("border-b border-white/6 py-4 last:border-b-0", setting && "relative isolate")}
    >
      <ArrivalPlate setting={setting} />
      {children}
    </div>
  );
}

/**
 * Brings a landing's row to the middle of the page, where the eye is and with its neighbours around
 * it; a group taller than half the window starts at its heading. Instant under reduced motion.
 */
function bringIntoView(row: HTMLElement) {
  const tall = row.offsetHeight > window.innerHeight / 2;
  row.scrollIntoView({ block: tall ? "start" : "center", behavior: scrollBehavior() });
}

/**
 * Keeps `row` in view while its page grows over it (the cleanup's list, the sessions: they load after
 * the landing), until the player scrolls, presses or types. Returns what ends it.
 */
function keepInView(row: HTMLElement): () => void {
  const page = row.closest(".panel-in");
  if (!page) return () => {};
  const size = new ResizeObserver(() => bringIntoView(row));
  size.observe(page);
  const acts = ["wheel", "pointerdown", "keydown"] as const;
  const end = () => {
    size.disconnect();
    for (const act of acts) window.removeEventListener(act, end, true);
  };
  for (const act of acts) window.addEventListener(act, end, { capture: true, passive: true });
  return end;
}

/**
 * Lands the page on the row `focus` names (`/settings?section=…&focus=…`: the command palette's
 * settings rows, BETA-FB; its Enter flipped Performance mode where the player meant to find it).
 * The row scrolls into view, its control (a group's heading) takes the focus and its plate
 * lights up once; then `done` drops the request from the address. Two frames first: the palette
 * hands the focus back to the page as it closes. A row that waits for its page's data is waited for
 * (`LANDING_WAIT_MS`), and what loads above it does not push it away (`keepInView`). Returns the
 * arrival for `SettingArrival`.
 */
export function useSettingLanding(focus: string | undefined, done: () => void) {
  const [arrival, setArrival] = useState<{ id: string; at: number } | null>(null);
  const release = useRef<(() => void) | null>(null);
  useEffect(() => () => release.current?.(), []);
  const finish = useRef(done);
  finish.current = done;
  useEffect(() => {
    if (!focus) return;
    const until = performance.now() + LANDING_WAIT_MS;
    const land = () => {
      const row = document.querySelector<HTMLElement>(`[data-setting="${focus}"]`);
      if (!row && performance.now() < until) {
        frame = requestAnimationFrame(land);
        return;
      }
      if (row) {
        bringIntoView(row);
        // A whole group: its heading, so Space flips nothing the player did not ask for.
        const heading = row.getAttribute("role") === "group" && row.querySelector("h3");
        const control =
          (heading || row.querySelector<HTMLElement>('[role="switch"]')) ??
          row.querySelector<HTMLElement>('button, input, select, textarea, [role="slider"]');
        control?.focus({ preventScroll: true });
        release.current?.();
        release.current = keepInView(row);
        setArrival({ id: focus, at: performance.now() });
      }
      finish.current();
    };
    let frame = requestAnimationFrame(() => {
      frame = requestAnimationFrame(land);
    });
    return () => cancelAnimationFrame(frame);
  }, [focus]);
  useEffect(() => {
    if (!arrival) return;
    const timer = window.setTimeout(() => setArrival(null), ARRIVAL_MS);
    return () => window.clearTimeout(timer);
  }, [arrival]);
  return arrival;
}

/**
 * Help lines that take turns in one grid cell (a row's help that follows its choice): the cell
 * keeps the height of the tallest, so nothing below moves; the old line fades out (100 ms), the
 * new one in (150 ms after 60 ms), as `SwapLabel` does for buttons. Screen readers get the shown
 * line from a live text beside it.
 */
export function SwapLine({ lines, active }: { lines: string[]; active: number }) {
  return (
    <>
      <span aria-hidden className="grid">
        {lines.map((line, i) => (
          <span
            key={line}
            className={cn(
              "[grid-area:1/1] transition-opacity",
              i === active ? "opacity-100 delay-[60ms] duration-150" : "opacity-0 duration-100",
            )}
          >
            {line}
          </span>
        ))}
      </span>
      {/* Heard when the choice, or the game opening, changes the line. */}
      <span className="sr-only" aria-live="polite">
        {lines[active]}
      </span>
    </>
  );
}
