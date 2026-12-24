/**
 * The seasons' drawn ornaments besides snow (SEASON-2220): strings of lamps, bunting, webs and
 * tile work, each as a few long paths, one per colour, so a trim is a handful of elements however
 * wide the window is. Every one is drawn to the exact length of its control and ends whole: a span
 * is stretched or squeezed a little until a round number of them fits.
 */

/** One colour of a drawing: a filled or stroked path. */
export interface Stroke {
  d: string;
  fill?: string;
  stroke?: string;
  width?: number;
  opacity?: number;
}

const n = (value: number) => Math.round(value * 100) / 100;

const disc = (x: number, y: number, r: number) =>
  `M${n(x - r)} ${n(y)}a${n(r)} ${n(r)} 0 1 0 ${n(r * 2)} 0a${n(r)} ${n(r)} 0 1 0 ${n(-r * 2)} 0z`;

/** A crescent, open to the right, its tips a little closed as on a finial. */
const crescent = (x: number, y: number, r: number) => {
  const [tip, up, down] = [n(x + r * 0.62), n(y - r * 0.78), n(y + r * 0.78)];
  return `M${tip} ${up}A${n(r)} ${n(r)} 0 1 0 ${tip} ${down}A${n(r * 0.8)} ${n(r * 0.8)} 0 1 1 ${tip} ${up}z`;
};

/**
 * An Ottoman tulip, upright, `h` px high with its foot at `y`: two dagger petals that part at the
 * tips and the slim one between them.
 */
const tulip = (x: number, y: number, h: number) => {
  const p = (dx: number, dy: number) => `${n(x + dx * h)} ${n(y - dy * h)}`;
  const side = (m: number) =>
    `M${p(0, 0)}C${p(m * 0.2, 0.02)} ${p(m * 0.31, 0.2)} ${p(m * 0.24, 0.46)}C${p(m * 0.2, 0.64)} ${p(m * 0.24, 0.82)} ${p(m * 0.36, 1)}C${p(m * 0.14, 0.9)} ${p(m * 0.02, 0.66)} ${p(0, 0.4)}z`;
  return {
    sides: side(1) + side(-1),
    middle: `M${p(0, 0.1)}C${p(0.13, 0.3)} ${p(0.11, 0.66)} ${p(0, 0.96)}C${p(-0.11, 0.66)} ${p(-0.13, 0.3)} ${p(0, 0.1)}z`,
  };
};

/** How low a cord hangs at `t` (0 to 1) between two hooks. */
const sag = (t: number, dip: number) => 4 * dip * t * (1 - t);

interface CordShape {
  /** Between two hooks, about (px): the nearest that fits a whole number of times. */
  span: number;
  /** How low the cord hangs between them. */
  dip: number;
  /** The first hook, and how far before the end the last one is. */
  from: number;
  inset: number;
  /** The spans come in twos: every other hook holds something, the first and the last too. */
  paired?: boolean;
}

/** The hooks along `length` px, the first and the last included, and the cord between them. */
function cord(length: number, { span, dip, from, inset, paired }: CordShape) {
  const room = Math.max(0, length - inset - from);
  const group = paired ? 2 : 1;
  const spans = group * Math.max(1, Math.round(room / span / group));
  const each = room / spans;
  const hooks = Array.from({ length: spans + 1 }, (_, i) => from + i * each);
  const d = hooks
    .slice(0, -1)
    .map((x) => `M${n(x)} 0q${n(each / 2)} ${n(dip * 2)} ${n(each)} 0`)
    .join("");
  return { hooks, each, d };
}

/**
 * Mahya: the lamps strung between minarets on feast nights. Glass lamps on a sagging cord, their
 * light drawn as two pale rings. Every other hook holds the feast's own sign: a crescent for
 * Ramazan, a tulip for Kurban.
 */
export function lamps(
  length: number,
  { size, sign, ...shape }: CordShape & { size: number; sign?: "crescent" | "tulip" },
): Stroke[] {
  const { hooks, each, d } = cord(length, { ...shape, paired: sign !== undefined });
  const at = hooks
    .slice(0, -1)
    .flatMap((x) =>
      [0.2, 0.5, 0.8].map((t) => ({ x: x + each * t, y: sag(t, shape.dip) + size * 0.7 })),
    );
  const rings = (r: number) => at.map((lamp) => disc(lamp.x, lamp.y, r)).join("");
  const held = hooks.filter((_, i) => i % 2 === 0);
  const flowers = held.map((x) => tulip(x, 14.5, 13.5));
  return [
    { d, stroke: "#c8a45a", width: 0.8, opacity: 0.85 },
    { d: rings(size * 2.7), fill: "#ffb648", opacity: 0.13 },
    { d: rings(size * 1.7), fill: "#ffc561", opacity: 0.26 },
    { d: rings(size), fill: "#ffe6ae" },
    ...(sign === "crescent"
      ? [{ d: held.map((x) => crescent(x, 4, 3.8)).join(""), fill: "#f3d48b" }]
      : []),
    ...(sign === "tulip"
      ? [
          { d: flowers.map((one) => one.sides).join(""), fill: "#d5533c" },
          { d: flowers.map((one) => one.middle).join(""), fill: "#f7ab8c" },
        ]
      : []),
  ];
}

/** An event's paper: cream, coral, teal. */
const PAPER = ["#fff3c4", "#ff8f6b", "#46c0c4"];

/** Paper pennants on a cord, `flags` between two hooks. */
export function bunting(
  length: number,
  { flags, size, ...shape }: CordShape & { flags: number; size: number },
): Stroke[] {
  const { hooks, each, d } = cord(length, shape);
  const paper = PAPER.map(() => "");
  let folds = "";
  let i = 0;
  for (const x of hooks.slice(0, -1)) {
    for (let k = 0; k < flags; k++, i++) {
      const [a, b] = [(k + 0.14) / flags, (k + 0.86) / flags];
      const [x0, x1] = [x + each * a, x + each * b];
      const [y0, y1] = [sag(a, shape.dip), sag(b, shape.dip)];
      const [xm, ym] = [(x0 + x1) / 2, (y0 + y1) / 2];
      const tip = `L${n(xm)} ${n(ym + size)}z`;
      paper[i % paper.length] += `M${n(x0)} ${n(y0)}L${n(x1)} ${n(y1)}${tip}`;
      // The far half a shade darker: folded paper, not a flat triangle.
      folds += `M${n(xm)} ${n(ym)}L${n(x1)} ${n(y1)}${tip}`;
    }
  }
  return [
    ...paper.map((path, c) => ({ d: path, fill: PAPER[c] })),
    { d: folds, fill: "#3a1430", opacity: 0.2 },
    { d, stroke: "#f6e7c8", width: 0.9, opacity: 0.9 },
  ];
}

/** Threads sagging along an edge, three deep, tied together: old webs on a beam, whole ones only. */
export function webSwags(length: number, spans: number[], dip: number, from: number): Stroke[] {
  const spanAt = (i: number) => spans[i % spans.length] ?? 80;
  let threads = "";
  let ties = "";
  let x = from;
  for (let i = 0; x + spanAt(i) <= length; i++) {
    const span = spanAt(i);
    for (const share of [1, 0.62, 0.3]) {
      threads += `M${n(x)} 0q${n(span / 2)} ${n(dip * 2 * share)} ${n(span)} 0`;
    }
    for (const t of [0.22, 0.42, 0.6, 0.8]) {
      ties += `M${n(x + span * (0.5 + (t - 0.5) * 0.72))} 0L${n(x + span * t)} ${n(sag(t, dip))}`;
    }
    // Every web has bare wood beside it.
    x += span + spanAt(i + 1) * 1.7;
  }
  return [
    { d: threads, stroke: "#e9e0f2", width: 0.8, opacity: 0.74 },
    { d: ties, stroke: "#e9e0f2", width: 0.7, opacity: 0.52 },
  ];
}

/** The web's rays from straight down (0) to along the edge (1): a control is wide and low. */
const WEB_RAYS = [
  { turn: 0, reach: 0.72 },
  { turn: 0.24, reach: 0.86 },
  { turn: 0.5, reach: 1 },
  { turn: 0.76, reach: 1.2 },
  { turn: 1, reach: 1.5 },
];

/** A web in a square corner: 0 0 is the corner, the web lies left of it and below. */
export function cornerWeb(size: number, stroke: string): Stroke[] {
  const rays = WEB_RAYS.map(({ turn, reach }) => {
    const angle = Math.PI / 2 + (turn * Math.PI) / 2;
    return { x: Math.cos(angle) * size * reach, y: Math.sin(angle) * size * reach };
  });
  let rings = "";
  for (const share of [0.3, 0.52, 0.76, 0.96]) {
    // A thread between two rays sags towards the corner.
    const pull = share * 0.41;
    rays.slice(1).forEach((b, i) => {
      const a = rays[i] ?? b;
      const sagged = `${n((a.x + b.x) * pull)} ${n((a.y + b.y) * pull)}`;
      rings += `M${n(a.x * share)} ${n(a.y * share)}Q${sagged} ${n(b.x * share)} ${n(b.y * share)}`;
    });
  }
  const spokes = rays.map((r) => `M0 0L${n(r.x)} ${n(r.y)}`).join("");
  return [
    { d: spokes, stroke, width: 0.9, opacity: 0.6 },
    { d: rings, stroke, width: 0.8, opacity: 0.48 },
  ];
}

/** The outline of an eight-pointed star (two squares), the tile of Seljuk walls. */
function star(x: number, y: number, r: number): string {
  let d = "";
  for (let i = 0; i < 16; i++) {
    const angle = (i * Math.PI) / 8;
    const reach = i % 2 === 0 ? r : r * 0.765;
    d += `${i === 0 ? "M" : "L"}${n(x + Math.cos(angle) * reach)} ${n(y + Math.sin(angle) * reach)}`;
  }
  return `${d}z`;
}

/** One column of tile stars and how strongly it is engraved. */
export interface TileColumn {
  d: string;
  opacity: number;
}

/**
 * Stars point to point at one end of a face, `rows` whole ones over its height, so none is cut by
 * an edge; the gaps between them are crosses. Each column is fainter than the one outside it. The
 * star in the face's cut corner is left out.
 */
export function tileColumns(
  end: "left" | "right",
  face: { width: number; height: number; cut: number },
  { rows, columns }: { rows: number; columns: number },
): TileColumn[] {
  const r = face.height / (rows * 2);
  return Array.from({ length: columns }, (_, c) => {
    const inward = r + c * r * 2;
    const x = end === "left" ? inward : face.width - inward;
    let d = "";
    for (let row = 0; row < rows; row++) {
      const y = r + row * r * 2;
      // The cut corners are the top left and the bottom right.
      const drop = end === "left" ? y : face.height - y;
      if (inward + drop - r * 1.42 < face.cut) continue;
      d += star(x, y, r) + star(x, y, r * 0.42);
    }
    return { d, opacity: 0.5 * (1 - c / columns) };
  });
}

/**
 * A small face's tiles: one star in each corner that is not cut (top right, bottom left), above
 * and below the line its label stands on. A chain of them at the end crowded the last letter.
 */
export function cornerTiles({ width, height }: { width: number; height: number }): TileColumn[] {
  const r = height * 0.15;
  const inward = 3 + r;
  const d = star(width - inward, inward, r) + star(inward, height - inward, r);
  return [{ d, opacity: 0.55 }];
}
