// The AFK list's scroll position while an account's page is open: back on the list it stands where it
// was. Kept outside React (a scroll renders nothing); leaving AFK drops it.
import { useLayoutEffect, useRef } from "react";

let kept = 0;

export function resetListScroll() {
  kept = 0;
}

/** The list's scroller: follows its position, and takes the kept one up once its content is there. */
export function useListScroll(ready: boolean) {
  const ref = useRef<HTMLDivElement>(null);
  useLayoutEffect(() => {
    const scroller = ref.current;
    if (!scroller || !ready) return;
    if (kept > 0) scroller.scrollTop = kept;
    const onScroll = () => {
      kept = scroller.scrollTop;
    };
    scroller.addEventListener("scroll", onScroll, { passive: true });
    return () => scroller.removeEventListener("scroll", onScroll);
  }, [ready]);
  return ref;
}
