import {
  type CSSProperties,
  type RefObject,
  useLayoutEffect,
  useMemo,
  useRef,
  useState,
} from "react";
import { cn } from "../lib/cn";
import {
  barNests,
  barWebs,
  bunting,
  type CornerMotif,
  cornerWeb,
  lamps,
  moonAndStars,
  nests,
  type Stroke,
  smallWeb,
  type TileColumn,
  type TileMotif,
  tileColumns,
  tilePiece,
  tracks,
  vine,
} from "../lib/ornament";
import { type DriftShape, driftPath, type PileShape, pilesPath } from "../lib/snow";
import { type SeasonSkin, useSeasonSkin } from "../season";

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

interface Size {
  width: number;
  height: number;
}

/** A trim's size until it is measured (before the first paint; tests have no layout). */
const NOMINAL: Record<TrimPlace, Size> = {
  play: { width: 204, height: 48 },
  button: { width: 130, height: 32 },
  ledge: { width: 984, height: 0 },
};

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
 * lies in blue shade (`trim-quiet`, seasons.css): see-through white turned to concrete.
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
 * The size of the control a trim lies on, in layout pixels (a press or a dialog's entrance scales
 * the button, not its drawing), read before the first paint and again when the control resizes. A
 * drawing made to that size has both its ends; one clipped to it ended in a wall.
 */
function useControlSize(place: TrimPlace): [RefObject<SVGSVGElement | null>, Size] {
  const ref = useRef<SVGSVGElement>(null);
  const [size, setSize] = useState(NOMINAL[place]);
  useLayoutEffect(() => {
    const control = ref.current?.parentElement;
    if (!control) return;
    const read = () => {
      const { offsetWidth: width, offsetHeight: height } = control;
      if (width <= 0) return;
      setSize((old) => (old.width === width && old.height === height ? old : { width, height }));
    };
    read();
    if (typeof ResizeObserver === "undefined") return;
    const observer = new ResizeObserver(read);
    observer.observe(control);
    return () => observer.disconnect();
  }, []);
  return [ref, size];
}

/** Along the command bar: bare wall before the first hook and after the last. */
const BAR = { from: LEDGE_START, inset: 6 };
const MAHYA = { ...BAR, span: 168, dip: 6.5, size: 1.7 };
/** On the rose of a button cream paper is lost: coral and teal alone. */
const PAPER_ON_ROSE = { mix: ["coral", "teal"] } satisfies { mix: ("coral" | "teal")[] };

/** The hen's feet along the bar, and on a button's face in the ink of its label. */
const DUSTY = { step: 17, apart: 5, size: 7.4, fill: "#e9cf9c", opacity: 0.36 };
const INKED = { step: 14, apart: 9, size: 10, fill: "currentColor", opacity: 0.55 };

const FOOT = { ...INKED, step: 99, apart: 0, size: 8 };

/** What hangs from the top edge in `skin` (snow lies on it: `Snow`); nothing at most places. */
function hung(skin: SeasonSkin, place: TrimPlace, width: number, overText: boolean): Stroke[] {
  if (place === "ledge") {
    if (skin === "ramadan") return lamps(width, { ...MAHYA, sign: "crescent" });
    if (skin === "sacrifice") return lamps(width, { ...MAHYA, sign: "tulip" });
    if (skin === "holiday") return lamps(width, MAHYA);
    if (skin === "halloween") return barWebs(width);
    if (skin === "ramadan-month") return moonAndStars(width * 0.46);
    if (skin === "valentine") return vine(width, { ...BAR, span: 148 });
    // Eggs stand on the edge: over Home's painting, never over a page's words.
    if (skin === "easter") return overText ? [] : barNests(width);
    // It came from the middle of the bar, went to OYNA and walked over its end (`engraved`).
    if (skin === "april-fools") {
      return tracks({ x: width * 0.5, y: 7.6 }, { x: width - 12, y: 7.6 }, DUSTY);
    }
    return bunting(width, { ...BAR, span: 176, dip: 6, flags: 8, size: 8.5 });
  }
  // The same rose over OYNA, a bloom to either side of its word.
  if (skin === "valentine" && place === "play")
    return vine(width, { from: 13, inset: 3, span: 92 });
  // One more egg, on OYNA's far end.
  if (skin === "easter" && place === "play") {
    const egg = { at: 1, h: 13.5, lean: 0.14, look: 0 } as const;
    return nests([{ x: width - 34, spread: 14, eggs: [egg] }]);
  }
  if (skin !== "event") return [];
  return place === "play"
    ? bunting(width, {
        ...PAPER_ON_ROSE,
        from: 13,
        inset: 4,
        span: 68,
        dip: 3,
        flags: 5,
        size: 6.5,
      })
    : bunting(width, {
        ...PAPER_ON_ROSE,
        from: 7,
        inset: 3,
        span: 54,
        dip: 2,
        flags: 5,
        size: 4.8,
      });
}

/** The tiles at OYNA's ends, which have room beside its word; a button has only a corner. */
const TILES: Record<TileMotif, { motif: TileMotif; rows: number; columns: number }> = {
  star: { motif: "star", rows: 3, columns: 3 },
  tulip: { motif: "tulip", rows: 2, columns: 3 },
};

const CORNER_WEBS = {
  play: cornerWeb(32, "currentColor"),
  button: smallWeb(13, "currentColor"),
};

/** The one piece in the top right corner of a face: OYNA's too where it has no tiles. */
const CORNERS: Partial<Record<SeasonSkin, CornerMotif>> = {
  valentine: "rose",
  easter: "daisy",
  "ramadan-month": "star",
};

/** A drawing measured from the face's top right corner (`web`) or from its top left (`marks`). */
type Face = { tiles: TileColumn[] } | { web: Stroke[] } | { marks: Stroke[] } | null;

/** What is engraved on a button's face in `skin`, in the ink of its label and clear of it. */
function engraved(skin: SeasonSkin, place: TrimPlace, size: Size, cut: number): Face {
  if (place === "ledge" || skin === "winter" || skin === "event") return null;
  if (skin === "halloween") return { web: CORNER_WEBS[place] };
  if (skin === "april-fools") {
    const { width, height } = size;
    const corner = { x: width - 5, y: 4 };
    // Three steps over OYNA's end, one off a small button's corner.
    if (place === "button") return { marks: tracks({ x: width - 12, y: 10 }, corner, FOOT) };
    return { marks: tracks({ x: width - 42, y: height - 9 }, corner, INKED) };
  }
  const corner = CORNERS[skin];
  if (corner) {
    if (place === "play" && skin !== "ramadan-month") return null;
    return { tiles: tilePiece(corner, size) };
  }
  const motif = skin === "sacrifice" ? "tulip" : "star";
  if (place === "button") return { tiles: tilePiece(motif, size) };
  const [face, tiles] = [{ ...size, cut }, TILES[motif]];
  return { tiles: [...tileColumns("left", face, tiles), ...tileColumns("right", face, tiles)] };
}

function Strokes({ of }: { of: Stroke[] }) {
  return of.map(({ d, fill = "none", stroke, width, opacity }) => (
    <path
      key={`${fill} ${stroke} ${width} ${opacity}`}
      d={d}
      fill={fill}
      stroke={stroke}
      strokeWidth={width}
      strokeLinecap="round"
      opacity={opacity}
    />
  ));
}

/** A drawing that dims with a quiet or disabled control (`trim-quiet`, seasons.css). */
const DIMS = { opacity: "var(--trim-dim, 1)" } as CSSProperties;

interface SeasonTrimProps {
  place: TrimPlace;
  /** Another drift for another control, so two buttons side by side never match. */
  seed?: number;
  /** The control's cut corner (px): the snow starts where the edge does. */
  cut?: number;
  /** Words scroll by right above the edge: nothing stands on it. */
  overText?: boolean;
  className?: string;
}

/**
 * What a season lays on a main button or along the command bar (SEASON-2220): settled snow in
 * winter, tiles and strung lamps with a crescent or a tulip on the feasts, one crescent among stars
 * in Ramazan, a climbing rose for Sevgililer Günü, painted eggs in the grass at Easter, a hen's
 * tracks on 1 April, webs at Halloween, bunting for an event. Drawn, still and out of the pointer's
 * way; nothing at all, and nothing measured, without a skin. What hangs from the top edge is outside
 * the clipped face, what is engraved is inside it, and both move and dim with the control.
 */
export function SeasonTrim(props: SeasonTrimProps) {
  const skin = useSeasonSkin();
  return skin ? <Trim key={skin} skin={skin} {...props} /> : null;
}

function Trim({
  skin,
  place,
  seed = 1,
  cut = 0,
  overText = false,
  className,
}: SeasonTrimProps & { skin: SeasonSkin }) {
  const [ref, size] = useControlSize(place);
  const { width } = size;
  const edge = useMemo(() => hung(skin, place, width, overText), [skin, place, width, overText]);
  const face = useMemo(() => engraved(skin, place, size, cut), [skin, place, size, cut]);
  if (face) {
    return (
      <svg
        ref={ref}
        aria-hidden="true"
        data-season-trim={place}
        className={cn(
          "chamfer pointer-events-none absolute inset-0 h-full w-full text-gold-ink",
          className,
        )}
        style={{ "--cut": `${cut}px` } as CSSProperties}
      >
        {"web" in face ? (
          <g style={DIMS} transform={`translate(${width} 0)`}>
            <Strokes of={face.web} />
          </g>
        ) : "marks" in face ? (
          <g style={DIMS}>
            <Strokes of={face.marks} />
          </g>
        ) : (
          <g style={DIMS} fill="none" stroke="currentColor" strokeWidth="0.9">
            {face.tiles.map((column) => (
              <path key={column.d} d={column.d} opacity={column.opacity} />
            ))}
          </g>
        )}
      </svg>
    );
  }
  return (
    <svg
      ref={ref}
      aria-hidden="true"
      data-season-trim={place}
      className={cn(
        "pointer-events-none absolute top-0 left-0 h-px w-full overflow-visible",
        className,
      )}
    >
      {skin === "winter" ? (
        <Snow place={place} seed={seed} cut={cut} width={width} />
      ) : (
        <g style={DIMS}>
          <Strokes of={edge} />
        </g>
      )}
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
