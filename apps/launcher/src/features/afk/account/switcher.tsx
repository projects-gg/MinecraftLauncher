// The other accounts, one press away on an account's page: their heads in the list's order, the open
// one bright, each with a pixel for its state. More than fit are in a menu at the end.
import { DotsThree } from "@phosphor-icons/react";
import { cn, IconButton, Menu, type SignalState, Tooltip } from "@pl/ui";
import { useTranslation } from "react-i18next";
import { AfkHead } from "../afk-head";
import { useOpenAccount } from "./nav";
import type { AccountTab } from "./search";
import type { Sibling } from "./subject";

const SHOWN = 7;

const PIXEL: Record<SignalState, string> = {
  online: "bg-jade-400",
  pending: "bg-caution-400",
  offline: "bg-flare-400",
  idle: "bg-ash-500",
};

export function AccountSwitcher({
  siblings,
  tab,
}: {
  siblings: Array<Sibling & { current: boolean }>;
  /** Kept across the switch (AFK+ only where the other one has it). */
  tab: AccountTab;
}) {
  const { t } = useTranslation();
  const open = useOpenAccount();
  if (siblings.length < 2) return null;
  const go = ({ place, id }: Sibling) =>
    open({
      place,
      id,
      tab: tab === "settings" || (tab === "plus" && place === "here") ? undefined : tab,
    });
  // The open one always shows, also when it stands past the ones that fit.
  const at = siblings.findIndex((one) => one.current);
  const from = Math.max(0, Math.min(at - SHOWN + 1, siblings.length - SHOWN));
  const shown = siblings.slice(from, from + SHOWN);
  const rest = siblings.filter((one) => !shown.includes(one));
  return (
    <nav aria-label={t("afkPage.others")} className="flex items-center gap-1">
      {shown.map((one) => (
        <Tooltip key={`${one.place}:${one.id}`} content={one.name} side="bottom">
          <button
            type="button"
            aria-label={one.name}
            aria-current={one.current ? "page" : undefined}
            onClick={() => (one.current ? undefined : go(one))}
            className={cn(
              "relative cursor-pointer rounded-md p-[3px] outline-none focus-visible:ring-2 focus-visible:ring-gold-300",
              "transition-[opacity,background-color,transform,scale] duration-150 ease-out active:scale-[0.95]",
              one.current ? "cursor-default bg-white/10" : "opacity-60 hover:opacity-100",
            )}
          >
            <AfkHead nickname={one.name} size={24} />
            <span
              aria-hidden
              className={cn(
                "absolute right-[1px] bottom-[1px] size-[7px] border border-obsidian-900",
                PIXEL[one.signal],
              )}
            />
          </button>
        </Tooltip>
      ))}
      {rest.length ? (
        <Menu
          trigger={
            <IconButton
              label={t("afkPage.moreAccounts")}
              icon={<DotsThree size={18} weight="bold" />}
              size="sm"
            />
          }
          items={rest.map((one) => ({
            label: one.name,
            icon: <AfkHead nickname={one.name} size={16} />,
            onSelect: () => go(one),
          }))}
        />
      ) : null}
    </nav>
  );
}
