/**
 * The outline of settled snow (SEASON-2220), drawn by number rather than traced: a drift lies over
 * an edge at y 0, rising above it in slow mounds and hanging over it in uneven tongues. The same
 * seed always draws the same drift, so nothing changes between renders, and a long one is simply
 * clipped to the control's width: no tile, so no repeat to notice.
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

export interface DriftShape {
  /** How high the mounds stand above the edge (px): lowest, highest. */
  rise: [number, number];
  /** How far the snow hangs over the edge (px): thinnest, longest tongue. */
  hang: [number, number];
  /** Distance between two mounds (px). */
  mound: [number, number];
  /** Half the width of a tongue (px). */
  tongue: [number, number];
}

export interface PileShape {
  rise: [number, number];
  mound: [number, number];
  /** The bare stretch between two piles (px). */
  gap: [number, number];
}

interface Point {
  x: number;
  y: number;
}

const round = (n: number) => Math.round(n * 100) / 100;

/** Cubic curves through `points`, level at each one: rounded crests and rounded hollows. */
function levelCurve(points: Point[]): string {
  let d = "";
  for (let i = 1; i < points.length; i++) {
    const a = points[i - 1] as Point;
    const b = points[i] as Point;
    const pull = (b.x - a.x) * 0.46;
    d += `C${round(a.x + pull)} ${round(a.y)} ${round(b.x - pull)} ${round(b.y)} ${round(b.x)} ${round(b.y)}`;
  }
  return d;
}

/**
 * A drift from `from` to `to` (px). `lip` rounds its left end down the control's cut corner by
 * that many px (0: the snow runs off the edge, for a ledge as wide as the window).
 */
export function driftPath(
  shape: DriftShape,
  seed: number,
  from: number,
  to: number,
  lip: number,
): string {
  const random = seeded(seed);
  const between = ([min, max]: [number, number], bias = 1) => min + (max - min) * random() ** bias;

  const crest: Point[] = [{ x: from + (lip > 0 ? lip * 1.6 : 0), y: -between(shape.rise) }];
  while ((crest[crest.length - 1] as Point).x < to) {
    const last = crest[crest.length - 1] as Point;
    crest.push({ x: last.x + between(shape.mound), y: -between(shape.rise) });
  }
  const end = (crest[crest.length - 1] as Point).x;

  // Tongues and the hollows between them, from the right end back. Most tongues are short and a
  // few are long (the bias), as snow lets go of an edge.
  const hem: Point[] = [{ x: end, y: shape.hang[0] }];
  let hollow = false;
  while ((hem[hem.length - 1] as Point).x > from + lip + shape.tongue[1]) {
    const last = hem[hem.length - 1] as Point;
    hollow = !hollow;
    const y = hollow ? between(shape.hang, 2.4) : shape.hang[0] * (0.7 + random() * 0.6);
    hem.push({ x: last.x - between(shape.tongue), y });
  }

  const start = crest[0] as Point;
  const last = hem[hem.length - 1] as Point;
  const toe: Point = lip > 0 ? { x: from - lip * 0.55, y: lip * 0.62 } : { x: from, y: 0 };
  return (
    `M${round(toe.x)} ${round(toe.y)}` +
    `C${round(toe.x)} ${round(toe.y - lip * 0.5)} ${round(from + lip * 0.35)} ${round(start.y)} ${round(start.x)} ${round(start.y)}` +
    levelCurve(crest) +
    `L${round(end)} ${round(shape.hang[0])}` +
    levelCurve(hem) +
    `C${round((last.x + from) / 2)} ${round(last.y)} ${round(from + lip * 0.2)} ${round(toe.y + lip * 0.55)} ${round(toe.x)} ${round(toe.y)}Z`
  );
}

/**
 * Wind-blown piles along a ledge from `from` to `to` (px), bare stretches between them: a line of
 * snow of one height across the window reads as a border. They lie flat on the edge and run out to
 * nothing at both ends.
 */
export function pilesPath(
  { rise, mound, gap }: PileShape,
  seed: number,
  from: number,
  to: number,
): string {
  const random = seeded(seed);
  const between = ([min, max]: [number, number]) => min + (max - min) * random();
  let d = "";
  let x = from;
  while (x < to) {
    // One to three mounds make a pile; a small pile is also a low one.
    const mounds = 1 + Math.floor(random() * 3);
    d += `M${round(x)} 0`;
    const crest: Point[] = [{ x, y: 0 }];
    for (let i = 0; i < mounds; i++) {
      x += between(mound);
      const y = -between(rise) * (0.55 + 0.45 * (mounds / 3));
      crest.push({ x, y });
      if (i < mounds - 1) {
        // A saddle, not a gap: the next mound leans on this one.
        x += between(mound) * 0.6;
        crest.push({ x, y: y * (0.45 + random() * 0.25) });
      }
    }
    x += between(mound) * 1.3;
    // The ends meet the edge at an angle, as a heap does; level ones ran out into a long thin line.
    const first = crest[0] as Point;
    const second = crest[1] as Point;
    const last = crest[crest.length - 1] as Point;
    const near = second.x - first.x;
    const far = x - last.x;
    d +=
      `C${round(first.x + near * 0.2)} ${round(second.y * 0.62)} ${round(second.x - near * 0.42)} ${round(second.y)} ${round(second.x)} ${round(second.y)}` +
      levelCurve(crest.slice(1)) +
      `C${round(last.x + far * 0.42)} ${round(last.y)} ${round(x - far * 0.2)} ${round(last.y * 0.5)} ${round(x)} 0` +
      `v1H${round(first.x)}Z`;
    x += between(gap);
  }
  return d;
}

/**
 * The mound that closes a drift at a square right corner (x 0 is the control's right edge): it
 * rises out of the drift, rounds the corner a little past the edge and hangs down the side. Laid
 * over the clipped drift in the same colour, so wherever the control ends the snow ends round.
 */
export function cornerMound({ rise, hang }: DriftShape): string {
  const top = -(rise[1] + 0.3);
  const low = hang[0] + (hang[1] - hang[0]) * 0.78;
  const w = hang[1] * 3.6;
  return (
    `M${round(-w)} 0` +
    `C${round(-w * 0.75)} ${round(top * 0.5)} ${round(-w * 0.6)} ${round(top)} ${round(-w * 0.36)} ${round(top)}` +
    `C${round(-w * 0.12)} ${round(top)} 1.6 ${round(top * 0.55)} 1.6 ${round(low * 0.3)}` +
    `C1.6 ${round(low * 0.8)} ${round(-w * 0.04)} ${round(low)} ${round(-w * 0.12)} ${round(low)}` +
    `C${round(-w * 0.24)} ${round(low)} ${round(-w * 0.26)} ${round(hang[0] * 1.1)} ${round(-w * 0.42)} ${round(hang[0] * 1.1)}` +
    `C${round(-w * 0.62)} ${round(hang[0] * 1.1)} ${round(-w * 0.8)} ${round(hang[0] * 0.6)} ${round(-w)} 0Z`
  );
}
