// Reconnect (stop + connect) with the same failure handling everywhere: the cards, the account's
// page, its settings.
import { useMutation } from "@tanstack/react-query";
import { useTranslation } from "react-i18next";
import { api } from "@/lib/api";
import { afkFailed } from "./errors";

export function useAfkReconnect() {
  const { t } = useTranslation();
  return useMutation({
    mutationFn: (id: string) => api.afkReconnect(id),
    onError: (error) => afkFailed(error, t("afkSettings.reconnectFailed")),
  });
}
