// A line of words that says something new rises in where the old one stood (AFK-PAGE): the state of an
// account on its card and page. Only a change plays it, never the first words or a ticking clock.
import { useState } from "react";

export function useLineSwap(what: string): { key: number; className: string | undefined } {
  const [swap, setSwap] = useState({ what, count: 0 });
  if (swap.what !== what) setSwap({ what, count: swap.count + 1 });
  return { key: swap.count, className: swap.count > 0 ? "line-in" : undefined };
}
