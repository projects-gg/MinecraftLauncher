// What waits for the player's word in an account's "Etkinlik": approvals and the players whose message
// waits for an answer. The AFK+ tab's number and the rail's are this one count, whichever tab is open.
import type { CloudAccount } from "../api";
import { useMachineAway } from "../reach";
import { waitingThreads } from "./activity";
import type { PlusApproval } from "./api";
import { useApprovalNow, waitsNow } from "./approval-clock";
import { usePlusFeatures, usePlusInbox, usePlusPanel } from "./use-plus";

const NONE: PlusApproval[] = [];

/**
 * `on`: AFK+ now (else nothing is read). `open`: the AFK+ tab is on screen, its own list counts;
 * elsewhere the account's live number does, and for an unreachable machine what was read last. The
 * conversations are read once when the page opens, never on a timer.
 */
export function usePlusWaiting(
  account: CloudAccount,
  { on, open }: { on: boolean; open: boolean },
): { approvals: number; messages: number; list: PlusApproval[] } {
  const features = usePlusFeatures();
  const away = useMachineAway(account);
  const { data: panel } = usePlusPanel(account.id, false);
  const inbox = usePlusInbox(account.id, on && features.inbox);
  const now = useApprovalNow(panel?.approvals ?? NONE);
  if (!on) return { approvals: 0, messages: 0, list: NONE };
  const list = panel?.approvals.filter((a) => waitsNow(a, now)) ?? NONE;
  const live = away ? undefined : account.ai?.pendingApprovals;
  return {
    approvals: open && panel ? list.length : (live ?? list.length),
    messages: features.inbox ? waitingThreads(inbox.data?.threads ?? []).length : 0,
    list,
  };
}
