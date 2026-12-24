/**
 * The outline of settled snow (SEASON-2220), drawn by number rather than traced: it lies over an
 * edge at y 0, rising above it in slow mounds and hanging over it in uneven tongues. The same seed
 * always draws the same snow, so nothing changes between renders, and it is drawn to the control's
 * own width, so both ends are always round.
 */

/** A small seeded random (mulberry32): 0 to 1. */
export function seeded(seed: number): () => number {
  let a = seed >>> 0;
  return () => {
    a = (a + 0x6d2b79f5) >>> 0;
    let t = a;
    t = Math.imul(t ^ (t >>> 15), t | 1);
    t ^= t + Math.imul(t ^ (t >>> 7), t | 61);
    return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
  };
}

type Range = [min: number, max: number];

export interface DriftShape {
  /** How high the mounds stand above the edge (px). */
  rise: Range;
  /** Distance between two mounds. */
  mound: Range;
  /** One mound that stands clear of the others, on a small control. */
  peak?: number;
  /** How far the snow hangs over the edge: its thinnest and its longest tongue. */
  hang: Range;
  /** Half the width of a tongue. */
  tongue: Range;
  /** On a small control the hem stays near `hang` and a drip runs from it now and then. */
  drip?: { apart: Range; depth: Range; half: number };
  /** The mound that rounds the right end: how far before the edge it stands, how high, how low. */
  end: { reach: number; rise: number; hang: number };
}

interface Point {
  x: number;
  y: number;
}

const round = (n: number) => Math.round(n * 100) / 100;
const at = ({ x, y }: Point) => `${round(x)} ${round(y)}`;

/** Cubic curves through `points`, level at each one: rounded crests and rounded hollows. */
function levelCurve(points: Point[]): string {
  let d = "";
  for (let i = 1; i < points.length; i++) {
    const a = points[i - 1] as Point;
    const b = points[i] as Point;
    const pull = (b.x - a.x) * 0.46;
    d += `C${round(a.x + pull)} ${round(a.y)} ${round(b.x - pull)} ${round(b.y)} ${at(b)}`;
  }
  return d;
}

type Between = (range: Range, bias?: number) => number;

/** The hem of a large control, from its right end back: most tongues short, a few long. */
function tongues(
  shape: DriftShape,
  random: () => number,
  between: Between,
  end: Point,
  to: number,
) {
  const hem: Point[] = [end];
  let deep = true;
  let x = end.x;
  while (x > to + shape.tongue[1]) {
    deep = !deep;
    x -= between(shape.tongue);
    hem.push({ x, y: deep ? between(shape.hang, 2.4) : shape.hang[0] * (0.7 + random() * 0.6) });
  }
  return hem;
}

/** The hem of a small control: a calm edge with a drip here and there, from its right end back. */
function drips(shape: DriftShape, between: Between, end: Point, to: number): Point[] {
  const { apart, depth, half } = shape.drip as NonNullable<DriftShape["drip"]>;
  const hem: Point[] = [{ x: to + 2, y: between(shape.hang) }];
  let x = to + between([10, 24]);
  while (x < end.x - half * 3.4) {
    hem.push({ x: x - half * 1.5, y: between(shape.hang) });
    hem.push({ x, y: between(depth) });
    hem.push({ x: x + half * 1.3, y: between(shape.hang) });
    const next = x + between(apart);
    // The edge between two drips is not a ruler either.
    if (next < end.x - half * 3.4) hem.push({ x: (x + next) / 2, y: between(shape.hang) });
    x = next;
  }
  hem.push({ x: end.x - half * 1.6, y: between(shape.hang) }, end);
  return hem.reverse();
}

/**
 * A drift over a control's top edge from `from` (where its cut corner ends) to `to` (its right
 * edge). `lip` rounds the left end down the cut corner by that many px.
 */
export function driftPath(
  shape: DriftShape,
  seed: number,
  from: number,
  to: number,
  lip: number,
): string {
  const random = seeded(seed);
  const between: Between = ([min, max], bias = 1) => min + (max - min) * random() ** bias;
  const { end } = shape;

  const crest: Point[] = [{ x: from + lip * 1.6, y: -between(shape.rise) }];
  const crown: Point = { x: to - end.reach, y: -end.rise };
  for (;;) {
    const x = (crest[crest.length - 1] as Point).x + between(shape.mound);
    if (x > crown.x - shape.mound[0] * 0.7) break;
    crest.push({ x, y: -between(shape.rise) });
  }
  if (shape.peak) {
    const middle = from + (crown.x - from) * (0.3 + random() * 0.3);
    const near = crest.reduce((a, b) => (Math.abs(b.x - middle) < Math.abs(a.x - middle) ? b : a));
    near.y = -shape.peak;
  }
  crest.push(crown);

  // Past the corner by a little, down the side and back under the crown.
  const tail: Point = { x: to - end.reach * 0.4, y: end.hang };
  const side = to + 1.3;
  const cap =
    `C${round(crown.x + end.reach * 0.62)} ${round(crown.y)} ${round(side)} ${round(crown.y * 0.55)} ${round(side)} ${round(end.hang * 0.2)}` +
    `C${round(side)} ${round(end.hang * 0.75)} ${round(to - end.reach * 0.1)} ${round(tail.y)} ${at(tail)}`;

  const hem = shape.drip
    ? drips(shape, between, tail, from + lip)
    : tongues(shape, random, between, tail, from + lip);

  const start = crest[0] as Point;
  const last = hem[hem.length - 1] as Point;
  const toe: Point = { x: from - lip * 0.55, y: lip * 0.62 };
  return (
    `M${at(toe)}` +
    `C${round(toe.x)} ${round(toe.y - lip * 0.5)} ${round(from + lip * 0.35)} ${round(start.y)} ${at(start)}` +
    levelCurve(crest) +
    cap +
    levelCurve(hem) +
    `C${round((last.x + from) / 2)} ${round(last.y)} ${round(from + lip * 0.2)} ${round(toe.y + lip * 0.55)} ${at(toe)}Z`
  );
}

export interface PileShape {
  /** The highest mound of a pile. */
  rise: Range;
  /** How far a pile hangs over the edge. */
  hang: Range;
  /** The width of a pile of one, two and three mounds. */
  widths: [Range, Range, Range];
  /** The bare stretch between two piles. */
  gap: Range;
}

/**
 * Piles along a ledge `length` px long, the first one `from` px in, bare stretches between them: one
 * line of snow across the window reads as a border. Only whole piles: each runs out to nothing at
 * both ends, and one that would not fit is left out.
 */
export function pilesPath(shape: PileShape, seed: number, from: number, length: number): string {
  const random = seeded(seed);
  const between: Between = ([min, max]) => min + (max - min) * random();
  let d = "";
  let x = from;
  while (x < length) {
    const mounds = 1 + Math.floor(random() * 3);
    const width = between(shape.widths[mounds - 1] as Range);
    const pile = pilePath(shape, between, x, width, mounds);
    if (x + width <= length) d += pile;
    x += width + between(shape.gap);
  }
  return d;
}

function pilePath(shape: PileShape, between: Between, x: number, width: number, mounds: number) {
  const toe: Point = { x, y: 0.5 };
  const heel: Point = { x: x + width, y: 0.5 };
  // A small pile is also a low one.
  const top = between(shape.rise) * (0.62 + 0.38 * (mounds / 3));
  const crest: Point[] = [];
  for (let i = 0; i < mounds; i++) {
    const middle = x + (width * (i + 0.5)) / mounds + width * (between([0, 0.08]) - 0.04);
    const y = -top * (i === mounds >> 1 ? 1 : between([0.55, 0.85]));
    const before = crest[crest.length - 1];
    // A saddle, not a gap: the next mound leans on this one.
    if (before) {
      const low = Math.max(before.y, y) * between([0.5, 0.75]);
      crest.push({ x: (before.x + middle) / 2, y: low });
    }
    crest.push({ x: middle, y });
  }
  const first = crest[0] as Point;
  const last = crest[crest.length - 1] as Point;
  const near = first.x - toe.x;
  const far = heel.x - last.x;

  const hem: Point[] = [heel];
  let deep = false;
  let back = heel.x - between([7, 12]);
  while (back > toe.x + 7) {
    deep = !deep;
    hem.push({ x: back, y: deep ? between(shape.hang) : shape.hang[0] * 0.55 });
    back -= between([6, 13]);
  }
  hem.push(toe);
  return (
    `M${at(toe)}` +
    `C${round(toe.x + near * 0.3)} ${round(first.y * 0.3)} ${round(first.x - near * 0.45)} ${round(first.y)} ${at(first)}` +
    levelCurve(crest) +
    `C${round(last.x + far * 0.45)} ${round(last.y)} ${round(heel.x - far * 0.3)} ${round(last.y * 0.3)} ${at(heel)}` +
    `${levelCurve(hem)}Z`
  );
}
