// Who has AFK+ now, who had it, and whether it can be bought (the site's visibility.ts, the same
// rule). The service's `tier` decides; an older service gives only the end, read against the clock.
// An account whose AFK+ ended is answered by the service with `ai: null` and refuses the reads that
// need the machine (`plus_not_active`): it is not one that cannot be reached, so it is told apart
// here and never asked for them.
import type { CloudAccount, CloudOverview } from "../api";
import { plusMe, plusOffer } from "./types";

type Member = Pick<CloudAccount, "tier" | "plusUntil">;

const DAY = 86_400;

/** The account has AFK+ now. */
export function isPlusAccount(
  account: Member | null | undefined,
  nowSeconds = Date.now() / 1000,
): boolean {
  if (!account) return false;
  if (account.tier) return account.tier === "plus";
  return account.plusUntil !== null && account.plusUntil > nowSeconds;
}

/** It had AFK+ and that ended; its orders, its settings and its trades stay readable. */
export function wasPlusAccount(
  account: Member | null | undefined,
  nowSeconds = Date.now() / 1000,
): boolean {
  return Boolean(account) && account?.plusUntil != null && !isPlusAccount(account, nowSeconds);
}

/** How long the card says that it ended; the account's page says it for as long as it is listed. */
const LINE_DAYS = 30;

export function endedLately(account: Member, nowSeconds = Date.now() / 1000): boolean {
  return (
    wasPlusAccount(account, nowSeconds) && (account.plusUntil ?? 0) > nowSeconds - LINE_DAYS * DAY
  );
}

/** Why AFK+ cannot be bought now, as a key of `afkPlus.refusal`. */
export interface PlusRefusal {
  key:
    | "off"
    | "paused"
    | "salesClosed"
    | "soldOut"
    | "inviteOnly"
    | "restricted"
    | "restrictedUntil";
  /** `restrictedUntil`: when it ends (unix seconds). */
  until: number | null;
}

/** Null: it can be bought (the site takes the payment). */
export function plusRefusal(overview: CloudOverview | null | undefined): PlusRefusal | null {
  const refuse = (key: PlusRefusal["key"], until: number | null = null) => ({ key, until });
  const offer = plusOffer(overview);
  if (!offer) return refuse("off");
  if (offer.mode === "paused") return refuse("paused");
  if (!offer.sales) return refuse("salesClosed");
  if (offer.stock.soldOut) return refuse("soldOut");
  const me = plusMe(overview)?.canBuy;
  if (!me || me.ok) return null;
  switch (me.reason) {
    case "plus_invite_only":
      return refuse("inviteOnly");
    case "plus_restricted":
      return me.until ? refuse("restrictedUntil", me.until) : refuse("restricted");
    case "plus_sold_out":
      return refuse("soldOut");
    case "sales_closed":
      return refuse("salesClosed");
    default:
      return refuse("off");
  }
}
