// AFK-PAGE: an AFK account's own page (docs/tasks/afk-page.md). Short, titles in Title Case, no codes.
import type { trAfkPage } from "./tr-afk-page";

export const enAfkPage: typeof trAfkPage = {
  tabs: { settings: "Settings", live: "Live" },
  others: "Other accounts",
  moreAccounts: "Other Accounts",
  place: { label: "Where the account runs", here: "This Computer", cloud: "Cloud" },
};
