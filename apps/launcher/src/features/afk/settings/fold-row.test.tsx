// @vitest-environment happy-dom
// Which rows of a list stand open: a mark opens its row once, and fixing it never folds it again.
import { act, renderHook } from "@testing-library/react";
import { describe, expect, it } from "vitest";
import { useOpenRows } from "./fold-row";

function rows(marked: string[], first?: () => string | null) {
  const hook = renderHook((keys: string[]) => useOpenRows(keys, first), { initialProps: marked });
  const open = () => ["a", "b", "c"].filter((key) => hook.result.current.isOpen(key)).join("");
  return { ...hook, open };
}

describe("the open rows of a list", () => {
  it("open with a mark and stay open once it is fixed", () => {
    const { rerender, open } = rows([]);
    expect(open()).toBe("");
    rerender(["b"]);
    expect(open()).toBe("b");
    rerender([]);
    expect(open()).toBe("b");
  });

  it("start with what is marked and what is unfinished", () => {
    expect(rows(["a"], () => "c").open()).toBe("ac");
    expect(rows(["a"], () => "a").open()).toBe("a");
  });

  it("show one at a time beside the marked ones, which fold only by the player", () => {
    const { result, rerender, open } = rows(["a"]);
    act(() => result.current.toggle("b"));
    act(() => result.current.toggle("c"));
    expect(open()).toBe("ac");
    act(() => result.current.toggle("a"));
    expect(open()).toBe("c");
    // The same mark does not open it again; a new one does.
    rerender(["a"]);
    expect(open()).toBe("c");
    rerender(["a", "b"]);
    expect(open()).toBe("bc");
  });
});
