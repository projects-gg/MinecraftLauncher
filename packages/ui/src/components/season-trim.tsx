import { useMemo } from "react";
import { cn } from "../lib/cn";
import { cornerMound, type DriftShape, driftPath, type PileShape, pilesPath } from "../lib/snow";
import { useSeasonSkin } from "../season";

/** Where a trim lies: over OYNA, over a primary button, along the command bar's top edge. */
type TrimPlace = "play" | "button" | "ledge";

const DRIFTS: Record<Exclude<TrimPlace, "ledge">, DriftShape> = {
  play: { rise: [1.8, 6.4], hang: [2.4, 8.6], mound: [13, 32], tongue: [5, 14] },
  button: { rise: [1.1, 3.4], hang: [1.6, 4.8], mound: [11, 26], tongue: [4, 11] },
};

/** The command bar's piles: low, wide and apart. */
const PILES: PileShape = { rise: [3.4, 8.6], mound: [14, 44], gap: [110, 330] };

/** Wider than any control or window; what is past the edge is clipped. */
const LENGTH: Record<TrimPlace, number> = { play: 420, button: 720, ledge: 3900 };

/** The drift stops this far short of the right edge, under the mound that rounds the corner. */
const TUCK = 11;

interface Layer {
  x: number;
  y: number;
  fill: string;
  opacity?: number;
  /** Nothing of this copy below here (px): the piles' shaded foot. */
  foot?: number;
}

/**
 * One drift is five flat copies of the same outline, from the shadow it throws on the face up to its
 * sunlit top: the lower copies show as a cool lip under every tongue, which gives the snow its
 * thickness without a filter or a gradient, crisp at any scale. A pile on the command bar is the
 * same copies cut off lower and lower, so its foot is shaded and its ends run out in the shade.
 */
const LAYERS: Record<TrimPlace, Layer[]> = {
  play: [
    { x: 0.8, y: 3.4, fill: "#0b2444", opacity: 0.12 },
    { x: 0.4, y: 1.7, fill: "#0b2444", opacity: 0.26 },
    { x: 0, y: 0, fill: "#9dbddb" },
    { x: 0, y: -1, fill: "#d3e5f5" },
    { x: 0, y: -2.1, fill: "#ffffff" },
  ],
  button: [
    { x: 0.5, y: 2, fill: "#0b2444", opacity: 0.12 },
    { x: 0.2, y: 1, fill: "#0b2444", opacity: 0.24 },
    { x: 0, y: 0, fill: "#9dbddb" },
    { x: 0, y: -0.7, fill: "#d9e9f7" },
    { x: 0, y: -1.4, fill: "#ffffff" },
  ],
  ledge: [
    { x: 0, y: 0, fill: "#7f9cbd", foot: 1 },
    { x: 0, y: 0, fill: "#b3cae1", foot: -0.6 },
    { x: 0, y: 0, fill: "#dfebf7", foot: -1.8 },
  ],
};

/** Room above and below the edge inside the clip. */
const REACH = 24;

const drawn = new Map<string, { body: string; corner: string | null }>();

/** The outline for a place and seed, drawn once. */
function drift(place: TrimPlace, seed: number, cut: number) {
  const key = `${place} ${seed} ${cut}`;
  let found = drawn.get(key);
  if (!found) {
    if (place === "ledge") {
      found = { body: pilesPath(PILES, seed, -30, LENGTH.ledge), corner: null };
    } else {
      const shape = DRIFTS[place];
      found = {
        body: driftPath(shape, seed, cut, LENGTH[place], cut * 0.55),
        corner: cornerMound(shape),
      };
    }
    drawn.set(key, found);
  }
  return found;
}

function Snow({ place, seed, cut }: { place: TrimPlace; seed: number; cut: number }) {
  const { body, corner } = useMemo(() => drift(place, seed, cut), [place, seed, cut]);
  return LAYERS[place].map((layer) => (
    <g
      key={`${layer.y} ${layer.foot}`}
      transform={`translate(${layer.x} ${layer.y})`}
      fill={layer.fill}
      opacity={layer.opacity}
    >
      {/* The drift, clipped at the control's right edge, whatever its width. */}
      <svg
        aria-hidden="true"
        x={corner ? -TUCK : 0}
        y={-REACH}
        width="100%"
        height={REACH + (layer.foot ?? REACH)}
        overflow="hidden"
      >
        <path d={body} transform={`translate(${corner ? TUCK : 0} ${REACH})`} />
      </svg>
      {corner ? (
        <svg aria-hidden="true" x="100%" y="0" width="1" height="1" overflow="visible">
          <path d={corner} />
        </svg>
      ) : null}
    </g>
  ));
}

/**
 * What a season lays on a main button or along the command bar (SEASON-2220): settled snow in
 * winter. Drawn, still and out of the pointer's way; nothing at all without a skin. It sits on the
 * control's top edge, outside its clipped face, so it moves and dims with the control.
 */
export function SeasonTrim({
  place,
  seed = 1,
  cut = 0,
  className,
}: {
  place: TrimPlace;
  /** Another drift for another control, so two buttons side by side never match. */
  seed?: number;
  /** The control's cut corner (px): the snow starts where the edge does. */
  cut?: number;
  className?: string;
}) {
  const skin = useSeasonSkin();
  if (skin !== "winter") return null;
  return (
    <svg
      aria-hidden="true"
      data-season-trim=""
      className={cn(
        "pointer-events-none absolute top-0 left-0 h-px w-full overflow-visible",
        className,
      )}
    >
      <Snow place={place} seed={seed} cut={cut} />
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
