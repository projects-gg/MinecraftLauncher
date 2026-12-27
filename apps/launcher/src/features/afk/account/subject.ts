// Which account an address means, and the accounts one press away from it. Pure, so the page and the
// tests read the same: an address is only "gone" once a read that could know says so (a service that
// did not answer, or a player signed out of Friends, says nothing about it).
import type { SignalState } from "@pl/ui";
import type { AfkAccount } from "@/lib/api";
import type { CloudAccount, CloudPageData } from "../cloud/api";
import { isInGame } from "../cloud/status";
import { foldedIds, hereCopy, twinPlace, twinsHere } from "../cloud/twins";
import { stateSignal } from "../state-line";
import type { AccountPlace } from "./search";

export type Subject =
  | { kind: "here"; account: AfkAccount; twin: CloudAccount | null }
  | { kind: "cloud"; account: CloudAccount; twin: AfkAccount | null }
  /** Not read yet. */
  | { kind: "loading" }
  /** Nobody is signed in to Friends, whose account it is. */
  | { kind: "signedOut" }
  /** The service did not say (it did not answer). */
  | { kind: "unread" }
  /** Read, and not there: removed here, or its time ran out for good. */
  | { kind: "gone" };

export function subjectOf(
  place: AccountPlace,
  id: string,
  desktop: readonly AfkAccount[] | undefined,
  cloud: CloudPageData | undefined,
  /** A read is on its way: what it lacks may still come with it. */
  reading = false,
): Subject {
  if (place === "here") {
    const account = desktop?.find((a) => a.id === id);
    if (!account) return { kind: desktop && !reading ? "gone" : "loading" };
    const twin = cloud?.twins.find((t) => t.desktopId === id);
    const listed = foldedIds(cloud).has(id);
    return {
      kind: "here",
      account,
      twin: (listed && cloud?.overview.accounts.find((a) => a.id === twin?.cloudId)) || null,
    };
  }
  if (!cloud) return { kind: "loading" };
  const { overview } = cloud;
  const signedIn = overview.available && overview.session === "signedIn";
  const account = signedIn ? overview.accounts.find((a) => a.id === id) : undefined;
  if (account) return { kind: "cloud", account, twin: hereCopy(cloud, id, desktop ?? []) };
  if (reading) return { kind: "loading" };
  if (overview.available && overview.session === "signedOut") return { kind: "signedOut" };
  return { kind: signedIn && overview.now ? "gone" : "unread" };
}

/** An account as the page's switch shows it. */
export interface Sibling {
  place: AccountPlace;
  id: string;
  name: string;
  signal: SignalState;
}

/**
 * The accounts in the list's own order, each once: one in both places stands where its card speaks
 * for it. `current` marks the page's own account, whichever of its two places it shows.
 */
export function siblingsOf(
  desktop: readonly AfkAccount[],
  cloud: CloudPageData | undefined,
  place: AccountPlace,
  id: string,
): Array<Sibling & { current: boolean }> {
  const folded = foldedIds(cloud);
  const visiting = twinsHere(cloud, desktop);
  const away = new Set(visiting.map((twin) => twin.cloud.id));
  const here = (account: AfkAccount): Sibling => ({
    place: "here",
    id: account.id,
    name: account.nickname,
    signal: stateSignal(account.state),
  });
  const listed =
    cloud?.overview.available && cloud.overview.session === "signedIn"
      ? cloud.overview.accounts
      : [];
  return [
    ...desktop
      .filter((account) => !folded.has(account.id))
      .map((account) => ({ ...here(account), current: place === "here" && account.id === id })),
    ...visiting.map((twin) => ({
      ...here(twin.here),
      current: place === "here" ? twin.here.id === id : twin.cloud.id === id,
    })),
    ...listed
      .filter((account) => !away.has(account.id))
      .map((account) => ({
        place: "cloud" as const,
        id: account.id,
        name: account.name,
        signal: cloudSignal(account),
        current:
          place === "cloud" ? account.id === id : hereCopy(cloud, account.id, desktop)?.id === id,
      })),
  ];
}

function cloudSignal(account: CloudAccount): SignalState {
  if (isInGame(account)) return "online";
  return account.hold && account.hold.kind !== "paused" ? "offline" : "idle";
}

/** Where the other copy of an account in both places is. */
export const otherPlace = (cloud: CloudAccount, here: AfkAccount): AccountPlace =>
  twinPlace(cloud, here);
