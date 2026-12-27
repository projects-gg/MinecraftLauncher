// Whether a part of the account page has room for two columns: its own width counts, not the
// window's (the navigation and the page's edges take their share).
import { useCallback, useState } from "react";

export function useWide(min: number): [(element: HTMLElement | null) => void, boolean] {
  const [wide, setWide] = useState(false);
  const ref = useCallback(
    (element: HTMLElement | null) => {
      if (!element) return;
      const measure = () => setWide(element.getBoundingClientRect().width >= min);
      // Before the first paint: the columns never swap in front of the player.
      measure();
      if (typeof ResizeObserver === "undefined") return;
      const observer = new ResizeObserver(measure);
      observer.observe(element);
      return () => observer.disconnect();
    },
    [min],
  );
  return [ref, wide];
}
