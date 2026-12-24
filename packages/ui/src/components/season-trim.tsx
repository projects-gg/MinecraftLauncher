import { type RefObject, useLayoutEffect, useMemo, useRef, useState } from "react";
import { cn } from "../lib/cn";
import { type DriftShape, driftPath, type PileShape, pilesPath } from "../lib/snow";
import { useSeasonSkin } from "../season";

/** Where a trim lies: over OYNA, over a primary button, along the command bar's top edge. */
type TrimPlace = "play" | "button" | "ledge";

const DRIFTS: Record<Exclude<TrimPlace, "ledge">, DriftShape> = {
  play: {
    rise: [1.8, 6.4],
    mound: [13, 32],
    hang: [2.4, 8.6],
    tongue: [5, 14],
    end: { reach: 15, rise: 6.7, hang: 7.2 },
  },
  button: {
    rise: [1.3, 2.6],
    mound: [14, 26],
    peak: 4.8,
    hang: [1.3, 2.5],
    tongue: [8, 14],
    drip: { apart: [44, 78], depth: [4.8, 6.4], half: 3.3 },
    end: { reach: 8, rise: 3.2, hang: 3.3 },
  },
};

/** The command bar's piles: low, wide and apart, hanging a little over its line. */
const PILES: PileShape = {
  rise: [5, 9],
  hang: [1.4, 3.4],
  widths: [
    [44, 70],
    [84, 128],
    [128, 186],
  ],
  gap: [90, 250],
};
/** Bare wall between the rail and the first pile. */
const LEDGE_START = 16;

/** A trim's width until it is measured (before the first paint; tests have no layout). */
const NOMINAL: Record<TrimPlace, number> = { play: 204, button: 130, ledge: 984 };

interface Layer {
  x: number;
  y: number;
  fill: string;
  opacity?: number;
}

/**
 * Snow is flat copies of one outline, from the shadow it throws up to its sunlit top: the lower
 * copies show as a cool lip under every tongue, which gives it its thickness without a filter or a
 * gradient, crisp at any scale. The same material lies everywhere. On a quiet or disabled button it
 * lies in blue shade (`snow-shade`, seasons.css): see-through white turned to concrete.
 */
const LAYERS: Record<TrimPlace, Layer[]> = {
  play: [
    { x: 0.8, y: 3.4, fill: "#0b2444", opacity: 0.13 },
    { x: 0.4, y: 1.7, fill: "#0b2444", opacity: 0.28 },
    { x: 0, y: 0, fill: "var(--snow-base,#93b5d6)" },
    { x: 0, y: -1, fill: "var(--snow-lip,#cfe2f3)" },
    { x: 0, y: -2.1, fill: "var(--snow,#ffffff)" },
  ],
  button: [
    { x: 0.5, y: 2, fill: "#0b2444", opacity: 0.13 },
    { x: 0.2, y: 1, fill: "#0b2444", opacity: 0.26 },
    { x: 0, y: 0, fill: "var(--snow-base,#93b5d6)" },
    { x: 0, y: -0.7, fill: "var(--snow-lip,#d3e5f5)" },
    { x: 0, y: -1.4, fill: "var(--snow,#ffffff)" },
  ],
  ledge: [
    { x: 0.6, y: 2.4, fill: "#01060f", opacity: 0.5 },
    { x: 0, y: 0, fill: "var(--snow-base,#93b5d6)" },
    { x: 0, y: -0.7, fill: "var(--snow-lip,#d3e5f5)" },
    { x: 0, y: -1.4, fill: "var(--snow,#ffffff)" },
  ],
};

function snowPath(place: TrimPlace, seed: number, cut: number, width: number): string {
  if (place === "ledge") return pilesPath(PILES, seed, LEDGE_START, width);
  return driftPath(DRIFTS[place], seed, cut, width, cut * 0.55);
}

function Snow({
  place,
  seed,
  cut,
  width,
}: {
  place: TrimPlace;
  seed: number;
  cut: number;
  width: number;
}) {
  const d = useMemo(() => snowPath(place, seed, cut, width), [place, seed, cut, width]);
  return LAYERS[place].map((layer) => (
    <path
      key={layer.y}
      d={d}
      transform={`translate(${layer.x} ${layer.y})`}
      fill={layer.fill}
      opacity={layer.opacity}
      className="transition-[fill] duration-300"
    />
  ));
}

/**
 * The width of the control a trim lies on, in layout pixels (a press or a dialog's entrance scales
 * the button, not its drawing), read before the first paint and again when the control resizes. A
 * drawing made to that width has both its ends; one clipped to it ended in a wall.
 */
function useControlWidth(place: TrimPlace): [RefObject<SVGSVGElement | null>, number] {
  const ref = useRef<SVGSVGElement>(null);
  const [width, setWidth] = useState(NOMINAL[place]);
  useLayoutEffect(() => {
    const control = ref.current?.parentElement;
    if (!control) return;
    const read = () => {
      if (control.offsetWidth > 0) setWidth(control.offsetWidth);
    };
    read();
    if (typeof ResizeObserver === "undefined") return;
    const observer = new ResizeObserver(read);
    observer.observe(control);
    return () => observer.disconnect();
  }, []);
  return [ref, width];
}

interface SeasonTrimProps {
  place: TrimPlace;
  /** Another drift for another control, so two buttons side by side never match. */
  seed?: number;
  /** The control's cut corner (px): the snow starts where the edge does. */
  cut?: number;
  className?: string;
}

/**
 * What a season lays on a main button or along the command bar (SEASON-2220): settled snow in
 * winter. Drawn, still and out of the pointer's way; nothing at all, and nothing measured, without
 * a skin. It sits on the control's top edge, outside its clipped face, so it moves and dims with
 * the control.
 */
export function SeasonTrim(props: SeasonTrimProps) {
  const skin = useSeasonSkin();
  return skin === "winter" ? <Trim {...props} /> : null;
}

function Trim({ place, seed = 1, cut = 0, className }: SeasonTrimProps) {
  const [ref, width] = useControlWidth(place);
  return (
    <svg
      ref={ref}
      aria-hidden="true"
      data-season-trim=""
      className={cn(
        "pointer-events-none absolute top-0 left-0 h-px w-full overflow-visible",
        className,
      )}
    >
      <Snow place={place} seed={seed} cut={cut} width={width} />
    </svg>
  );
}

/** A seed from a button's words: the same button always wears the same drift. */
export function trimSeed(words: unknown): number {
  const text = typeof words === "string" ? words : "";
  let hash = 7;
  for (let i = 0; i < text.length; i++) hash = (hash * 31 + text.charCodeAt(i)) >>> 0;
  return (hash % 997) + 1;
}
