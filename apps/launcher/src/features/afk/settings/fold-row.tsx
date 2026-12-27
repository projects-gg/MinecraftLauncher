// A row of a list in the settings (a reply rule, a scheduled command): folded it says what it does in
// one line, a press opens its fields in place. It fades in where it is and the rows below glide, as
// the questions around it do (never a height animation).
import { CaretDown, WarningCircle } from "@phosphor-icons/react";
import { cn, easeOutExpo, Switch, useMotionPrefs } from "@pl/ui";
import { AnimatePresence, motion } from "motion/react";
import { type ReactNode, useId, useState } from "react";
import { useTranslation } from "react-i18next";
import { useGlide } from "./controls";

/**
 * Which rows of a list stand open: the one the player opened, and each that was just marked. A mark
 * opens its row once; the row then stays, so fixing it never folds it under the player's typing.
 */
export function useOpenRows(marked: readonly string[], first: () => string | null = () => null) {
  const [open, setOpen] = useState<readonly string[]>(() => {
    const own = first();
    return own === null || marked.includes(own) ? marked : [...marked, own];
  });
  const [seen, setSeen] = useState(marked);
  if (marked.join("\n") !== seen.join("\n")) {
    const fresh = marked.filter((key) => !seen.includes(key) && !open.includes(key));
    setSeen(marked);
    if (fresh.length) setOpen([...open, ...fresh]);
  }
  /** One at a time, beside the marked ones. */
  const show = (key: string) =>
    setOpen((rows) => [...rows.filter((row) => row !== key && marked.includes(row)), key]);
  return {
    isOpen: (key: string) => open.includes(key),
    show,
    toggle: (key: string) =>
      open.includes(key) ? setOpen(open.filter((row) => row !== key)) : show(key),
  };
}

export function FoldRow({
  title,
  detail,
  open,
  onToggle,
  alert = false,
  off = false,
  tools,
  children,
}: {
  title: ReactNode;
  /** What it does, in the player's own words. */
  detail: ReactNode;
  open: boolean;
  onToggle: () => void;
  /** Holds a field to fix. */
  alert?: boolean;
  /** Switched off: a step quieter, still readable. */
  off?: boolean;
  /** On the row's right end, folded or open (its switch, its delete button). */
  tools?: ReactNode;
  children: ReactNode;
}) {
  const { t } = useTranslation();
  const { layout } = useMotionPrefs();
  const glide = useGlide();
  const body = useId();
  return (
    <motion.li
      {...glide}
      className="rounded-[var(--radius-panel)] bg-white/[0.03] ring-1 ring-white/7 ring-inset"
    >
      <div className="flex items-center gap-2 pr-2.5">
        <button
          type="button"
          aria-expanded={open}
          aria-controls={body}
          onClick={onToggle}
          className="group flex min-w-0 flex-1 cursor-pointer items-center gap-3 rounded-[var(--radius-panel)] py-2.5 pr-1 pl-3.5 text-left outline-none focus-visible:ring-2 focus-visible:ring-gold-300 focus-visible:ring-inset"
        >
          <span
            className={cn(
              "min-w-0 flex-1 transition-opacity duration-150",
              off && !open && "opacity-60",
            )}
          >
            <span className="flex items-center gap-2 text-[13.5px] font-medium text-bone-50">
              <span className="truncate">{title}</span>
              {alert ? (
                <span className="flex shrink-0">
                  <WarningCircle size={15} weight="fill" aria-hidden className="text-flare-400" />
                  <span className="sr-only">{t("setup.marked")}</span>
                </span>
              ) : null}
            </span>
            <span className="block truncate text-[12.5px] text-ash-300">{detail}</span>
          </span>
          <CaretDown
            size={14}
            aria-hidden
            className={cn(
              "shrink-0 text-ash-400 transition-[rotate,color] duration-200 ease-out group-hover:text-bone-100",
              open && "rotate-180",
            )}
          />
        </button>
        {tools}
      </div>
      <AnimatePresence initial={false}>
        {open ? (
          <motion.div
            key="fields"
            id={body}
            initial={{ opacity: 0, transform: layout ? "translateY(4px)" : "none" }}
            animate={{
              opacity: 1,
              transform: "translateY(0px)",
              transition: { duration: 0.22, ease: easeOutExpo },
            }}
            exit={{ opacity: 0, transition: { duration: 0.12 } }}
            className="mx-3.5 border-t border-white/6 pt-3"
          >
            {children}
          </motion.div>
        ) : null}
      </AnimatePresence>
    </motion.li>
  );
}

/** A list's or a row's switch in words, right beside it: "Kullanılsın". */
export function UseSwitch({
  label,
  checked,
  onCheckedChange,
}: {
  /** What it switches, for a screen reader. */
  label: string;
  checked: boolean;
  onCheckedChange: (checked: boolean) => void;
}) {
  const { t } = useTranslation();
  const id = useId();
  return (
    <span className="switch-row flex shrink-0 items-center gap-2">
      <label htmlFor={id} className="cursor-pointer text-[13px] font-medium text-bone-100">
        {t("afkPanel.use")}
      </label>
      <Switch id={id} checked={checked} onCheckedChange={onCheckedChange} label={label} hideLabel />
    </span>
  );
}
