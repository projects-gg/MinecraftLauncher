// "Hesabı Kaldırın" of an account of this computer, asked from its card or its page. The dialog lives
// in the AFK layout, so the account's page may leave while it closes.
import { Button, Dialog } from "@pl/ui";
import { useQueryClient } from "@tanstack/react-query";
import { useRouter } from "@tanstack/react-router";
import { useTranslation } from "react-i18next";
import { create } from "zustand";
import { type AfkAccount, api } from "@/lib/api";
import { foldedIds } from "../cloud/twins";
import { useCloudPage } from "../cloud/use-cloud";
import { afkFailed } from "../errors";
import { draftKey, useAfkDrafts } from "../settings/drafts";
import { useBackToList } from "./nav";
import { isAccountPath } from "./search";

interface RemoveUi {
  removing: AfkAccount | null;
  ask: (account: AfkAccount | null) => void;
}

export const useRemoveUi = create<RemoveUi>()((set) => ({
  removing: null,
  ask: (removing) => set({ removing }),
}));

/** Asks before an account of this computer goes. */
export const askRemove = (account: AfkAccount) => useRemoveUi.getState().ask(account);

export function RemoveDialog() {
  const { t } = useTranslation();
  const queryClient = useQueryClient();
  const router = useRouter();
  const back = useBackToList();
  const { data: cloud } = useCloudPage();
  const { removing, ask } = useRemoveUi();
  // The copy here of an account also in 7/24 Bulut: the cloud account stays.
  const twin = removing !== null && foldedIds(cloud).has(removing.id);

  const remove = (account: AfkAccount) => {
    // Its unsaved settings go with it, and its page has nothing left to show.
    useAfkDrafts.getState().hold(draftKey("desktop", account.id), null);
    if (isAccountPath(router.state.location.pathname, "here", account.id)) {
      back();
    }
    api
      .afkRemove(account.id)
      .catch((error: unknown) => afkFailed(error, t("afk.removeFailed")))
      // Removing sends no session event, so the list is asked again here.
      .finally(() => void queryClient.invalidateQueries({ queryKey: ["afk"] }));
  };

  return (
    <Dialog
      open={Boolean(removing)}
      onOpenChange={(open) => !open && ask(null)}
      title={
        twin
          ? t("afkClear.twin.removeTitle", { name: removing?.nickname ?? "" })
          : t("afk.removeConfirm.title", { name: removing?.nickname ?? "" })
      }
      description={twin ? t("afkClear.twin.removeBody") : t("afk.removeConfirm.body")}
      closeLabel={t("common.close")}
      width={440}
      footer={
        <>
          <Button variant="ghost" onClick={() => ask(null)}>
            {t("afk.removeConfirm.cancel")}
          </Button>
          <Button
            variant="danger"
            onClick={() => {
              if (removing) remove(removing);
              ask(null);
            }}
          >
            {twin ? t("afkClear.twin.removeHere") : t("afk.removeConfirm.confirm")}
          </Button>
        </>
      }
    />
  );
}
