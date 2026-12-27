// AFK-PAGE: an AFK account's own page (docs/tasks/afk-page.md): its frame, and what its settings hold
// now in one line each. Short, titles in Title Case, no codes.
import type { trAfkPage } from "./tr-afk-page";

export const enAfkPage: typeof trAfkPage = {
  tabs: { settings: "Settings", live: "Live" },
  others: "Other accounts",
  moreAccounts: "Other Accounts",
  place: { label: "Where the account runs", here: "This Computer", cloud: "Cloud" },
  signedOut: "Sign in to Friends for this account",
  groups: {
    connection: "Connection",
    game: "Gameplay",
    tasks: "Repeated Commands",
    log: "Alerts and Log",
  },
  answers: {
    off: "Off",
    on: "On: {{list}}",
    allOff: "All off",
    rules: "Rules: {{count}}",
    autoStart: "auto-connect",
    relog: "reconnect",
    antiAfk: "anti-AFK",
    eat: "auto-eat",
    inventory: "inventory",
    movement: "movement",
    tasks: "repeated commands ({{count}})",
    alerts: "chat alerts",
    chatLog: "chat log",
  },
  login: {
    everyJoin: "{{delay}} s apart, on every join",
    firstOnly: "{{delay}} s apart, on the first join only",
  },
  task: {
    fresh: "New Command",
    everyJoin: "on every join",
    firstJoin: "on the first join",
    between: "{{min}} to {{max}} apart",
    same: "every {{time}}",
    never: "Never runs",
  },
  rule: {
    fresh: "New Rule",
    noReply: "No reply",
    server: "Server",
    sound: "Notification sound",
  },
};
