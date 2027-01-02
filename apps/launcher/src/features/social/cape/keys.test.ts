import { expect, test } from "vitest";
import i18n from "@/lib/i18n";

// A key with no text shows itself on the button; neither tsc nor the locales' parity test sees that.
const sources = import.meta.glob<string>("./*.tsx", {
  eager: true,
  query: "?raw",
  import: "default",
});

test("every text of the cape windows exists", () => {
  const keys = Object.values(sources).flatMap((source) =>
    [...source.matchAll(/\bt\(\s*"([\w.]+)"/g)].map((match) => match[1] as string),
  );
  expect(keys.length).toBeGreaterThan(20);
  expect(keys.filter((key) => !i18n.exists(key))).toEqual([]);
});
