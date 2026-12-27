// What a reply rule does, as the game's chat would show it: another player's line and the account's
// answer (AFK-PAGE). Only for a plain phrase and words that go into the chat: a pattern has no one line
// it answers to, and a command (a password's among them) never shows there.
import type { ChatMessage } from "../cloud/setup/game-chat";
import type { RuleRow } from "./model";

export function ruleExample(
  rule: Pick<RuleRow, "pattern" | "isRegex" | "reply" | "privateReply" | "otherReply">,
  who: { me: string; other: string; server: string },
): ChatMessage[] {
  const heard = rule.pattern.trim();
  if (!heard || rule.isRegex) return [];
  const [to, words] = rule.reply.trim()
    ? (["public", rule.reply] as const)
    : rule.privateReply.trim()
      ? (["private", rule.privateReply] as const)
      : (["server", rule.otherReply] as const);
  const said = words.trim();
  if (!said || said.startsWith("/")) return [];
  const from = to === "server" ? who.server : who.other;
  const kind = to === "public" ? "public" : "private";
  const answer = said.replaceAll("$u", from);
  return [
    // One key per speaker: the lines follow the typing in place, only a line that is new rises in.
    { key: "them", who: from, text: heard, kind },
    { key: "me", who: who.me, text: answer, kind: to === "server" ? "public" : kind },
  ];
}
