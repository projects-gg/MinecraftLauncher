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

/**
 * A new moon as it stands after sunset, lit from the lower right: `r` px around `x y`, hanging by
 * its upper tip.
 */
const crescent = (x: number, y: number, r: number) => {
  // The way it opens, up and to the left; its tips lie to either side of that.
  const [ox, oy] = [-0.8, -0.6];
  const tip = (m: number) =>
    `${n(x + r * (0.62 * ox - m * 0.78 * oy))} ${n(y + r * (0.62 * oy + m * 0.78 * ox))}`;
  const [first, last] = [tip(-1), tip(1)];
  return `M${first}A${n(r)} ${n(r)} 0 1 0 ${last}A${n(r * 0.8)} ${n(r * 0.8)} 0 1 1 ${first}z`;
};

/**
 * A glass lantern in the shape of a closed tulip, 18 px from the cord it hangs on: a brass cap and
 * foot, two coral petals and the flame's light through the one between them.
 */
const tulipLantern = (x: number) => {
  const p = (dx: number, y: number) => `${n(x + dx)} ${n(y)}`;
  return {
    brass: `M${p(-2.7, 4)}C${p(-2.7, 2.2)} ${p(-1.3, 1.4)} ${p(0, 0)}C${p(1.3, 1.4)} ${p(2.7, 2.2)} ${p(2.7, 4)}z${disc(x, 16.8, 1.2)}`,
    petals: `M${p(-2.3, 4)}C${p(-3, 6.4)} ${p(-5.1, 8.6)} ${p(-4.9, 11.6)}C${p(-4.7, 14.4)} ${p(-2.6, 15.9)} ${p(0, 16)}C${p(2.6, 15.9)} ${p(4.7, 14.4)} ${p(4.9, 11.6)}C${p(5.1, 8.6)} ${p(3, 6.4)} ${p(2.3, 4)}z`,
    flame: `M${p(0, 4.6)}C${p(1.7, 7)} ${p(2.7, 9.2)} ${p(2.6, 11.4)}C${p(2.5, 13.4)} ${p(1.4, 14.8)} ${p(0, 15.2)}C${p(-1.4, 14.8)} ${p(-2.5, 13.4)} ${p(-2.6, 11.4)}C${p(-2.7, 9.2)} ${p(-1.7, 7)} ${p(0, 4.6)}z`,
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
 * Ramazan, a tulip lantern for Kurban.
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
  const lanterns = held.map(tulipLantern);
  const halo = (y: number, r: number) => held.map((x) => disc(x, y, r)).join("");
  return [
    { d, stroke: "#c8a45a", width: 0.8, opacity: 0.85 },
    { d: rings(size * 2.7), fill: "#ffb648", opacity: 0.13 },
    { d: rings(size * 1.7), fill: "#ffc561", opacity: 0.26 },
    { d: rings(size), fill: "#ffe6ae" },
    ...(sign === "crescent"
      ? [
          { d: halo(8.6, 9.6), fill: "#ffd98a", opacity: 0.07 },
          { d: held.map((x) => `M${n(x)} 0v2`).join(""), stroke: "#c8a45a", width: 0.8 },
          { d: held.map((x) => crescent(x, 8.6, 6.9)).join(""), fill: "#f8dfa0" },
        ]
      : []),
    ...(sign === "tulip"
      ? [
          { d: halo(10.4, 10.6), fill: "#ffb648", opacity: 0.09 },
          { d: halo(10.4, 7.4), fill: "#ffb648", opacity: 0.15 },
          { d: lanterns.map((one) => one.petals).join(""), fill: "#dd5d3c" },
          { d: lanterns.map((one) => one.flame).join(""), fill: "#ffd792" },
          { d: lanterns.map((one) => one.brass).join(""), fill: "#d8b264" },
        ]
      : []),
  ];
}

/** An event's paper: coral, teal and, over a dark ground, cream. */
const PAPER = { cream: "#fff3c4", coral: "#ff8f6b", teal: "#46c0c4" };

/** Paper pennants on a cord, `flags` between two hooks, in the colours of `mix` by turns. */
export function bunting(
  length: number,
  {
    flags,
    size,
    mix = ["cream", "coral", "teal"],
    ...shape
  }: CordShape & { flags: number; size: number; mix?: (keyof typeof PAPER)[] },
): Stroke[] {
  const { hooks, each, d } = cord(length, shape);
  const paper = mix.map((colour) => ({ fill: PAPER[colour], d: "" }));
  let folds = "";
  let i = 0;
  for (const x of hooks.slice(0, -1)) {
    for (let k = 0; k < flags; k++, i++) {
      const [a, b] = [(k + 0.14) / flags, (k + 0.86) / flags];
      const [x0, x1] = [x + each * a, x + each * b];
      const [y0, y1] = [sag(a, shape.dip), sag(b, shape.dip)];
      const [xm, ym] = [(x0 + x1) / 2, (y0 + y1) / 2];
      const tip = `L${n(xm)} ${n(ym + size)}z`;
      const sheet = paper[i % paper.length];
      if (sheet) sheet.d += `M${n(x0)} ${n(y0)}L${n(x1)} ${n(y1)}${tip}`;
      // The far half a shade darker: folded paper, not a flat triangle.
      folds += `M${n(xm)} ${n(ym)}L${n(x1)} ${n(y1)}${tip}`;
    }
  }
  return [
    ...paper,
    { d: folds, fill: "#3a1430", opacity: 0.2 },
    { d, stroke: "#f6e7c8", width: 0.9, opacity: 0.9 },
  ];
}

/** A web's thread from its anchor: from straight down (0) to along the edge (1), and how long. */
interface Ray {
  turn: number;
  reach: number;
}

/** A control is wide and low, and so is the web in its corner. */
const WEB: Ray[] = [
  { turn: 0, reach: 0.72 },
  { turn: 0.24, reach: 0.86 },
  { turn: 0.5, reach: 1 },
  { turn: 0.76, reach: 1.2 },
  { turn: 1, reach: 1.5 },
];
const WEB_RINGS = [0.3, 0.52, 0.76, 0.96];

/** The threads of a web spun from the anchor `x` 0, `way` 1 to its right and -1 to its left. */
function spin(x: number, way: number, size: number, web: Ray[], shares: number[]) {
  const rays = web.map(({ turn, reach }) => {
    const angle = (turn * Math.PI) / 2;
    return { x: way * Math.sin(angle) * size * reach, y: Math.cos(angle) * size * reach };
  });
  let rings = "";
  for (const share of shares) {
    // A thread between two rays sags towards the anchor.
    const pull = share * 0.41;
    rays.slice(1).forEach((b, i) => {
      const a = rays[i] ?? b;
      const sagged = `${n(x + (a.x + b.x) * pull)} ${n((a.y + b.y) * pull)}`;
      rings += `M${n(x + a.x * share)} ${n(a.y * share)}Q${sagged} ${n(x + b.x * share)} ${n(b.y * share)}`;
    });
  }
  return { spokes: rays.map((r) => `M${n(x)} 0L${n(x + r.x)} ${n(r.y)}`).join(""), rings };
}

/** A web in a square corner: 0 0 is the corner, the web lies left of it and below. */
export function cornerWeb(size: number, stroke: string): Stroke[] {
  const { spokes, rings } = spin(0, -1, size, WEB, WEB_RINGS);
  return [
    { d: spokes, stroke, width: 0.9, opacity: 0.6 },
    { d: rings, stroke, width: 0.8, opacity: 0.48 },
  ];
}

/** The web of a small corner: three threads and two rings, which stay apart at 100 %. */
export function smallWeb(size: number, stroke: string): Stroke[] {
  const rays = WEB.filter((_, i) => i % 2 === 0);
  const { spokes, rings } = spin(0, -1, size, rays, [0.5, 0.95]);
  return [{ d: spokes + rings, stroke, width: 0.9, opacity: 0.6 }];
}

/** A web under a beam: spun to both sides of its anchor, one side the longer. */
const BEAM: { way: number; web: Ray[] }[] = [
  {
    way: -1,
    web: [
      { turn: 0.12, reach: 0.74 },
      { turn: 0.56, reach: 0.8 },
      { turn: 1, reach: 1 },
    ],
  },
  {
    way: 1,
    web: [
      { turn: -0.12, reach: 0.74 },
      { turn: 0.34, reach: 0.86 },
      { turn: 0.68, reach: 1.12 },
      { turn: 1, reach: 1.7 },
    ],
  },
];

/**
 * Old webs along the command bar: one in the corner it starts in, and two under its edge at uneven
 * places, however long it is.
 */
export function barWebs(length: number): Stroke[] {
  const webs = [
    spin(0, 1, 24, WEB, WEB_RINGS),
    ...BEAM.map(({ way, web }) => spin(length * 0.46, way, 20, web, WEB_RINGS)),
    ...BEAM.map(({ way, web }) => spin(length * 0.79, -way, 15, web, WEB_RINGS.slice(1))),
  ];
  return [
    { d: webs.map((web) => web.spokes).join(""), stroke: "#e9e0f2", width: 0.8, opacity: 0.66 },
    { d: webs.map((web) => web.rings).join(""), stroke: "#e9e0f2", width: 0.7, opacity: 0.5 },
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

/** An ogee, the pointed frame of İznik's lattices: `a` px to either side, `b` px up and down. */
function ogee(x: number, y: number, a: number, b: number): string {
  const side = (m: number) =>
    `C${n(x)} ${n(y - m * b * 0.52)} ${n(x + m * a)} ${n(y - m * b * 0.5)} ${n(x + m * a)} ${n(y)}` +
    `C${n(x + m * a)} ${n(y + m * b * 0.5)} ${n(x)} ${n(y + m * b * 0.52)} ${n(x)} ${n(y + m * b)}`;
  return `M${n(x)} ${n(y - b)}${side(1)}${side(-1)}z`;
}

/** An Ottoman tulip in outline, `h` px high around `x y`: two dagger petals and the one between. */
function tulip(x: number, y: number, h: number): string {
  const p = (dx: number, dy: number) => `${n(x + dx * h)} ${n(y + (0.5 - dy) * h)}`;
  const petal = (m: number) =>
    `M${p(0, 0)}C${p(m * 0.3, 0.04)} ${p(m * 0.34, 0.34)} ${p(m * 0.26, 0.56)}C${p(m * 0.23, 0.7)} ${p(m * 0.27, 0.86)} ${p(m * 0.34, 1)}C${p(m * 0.16, 0.88)} ${p(m * 0.08, 0.68)} ${p(0, 0.46)}`;
  return petal(1) + petal(-1);
}

/** What a feast's tiles show: Seljuk stars, or İznik's tulips in a lattice. */
export type TileMotif = "star" | "tulip";

/** One column of tiles and how strongly it is engraved. */
export interface TileColumn {
  d: string;
  opacity: number;
}

/**
 * Whole tiles side by side at one end of a face, `rows` over its height, so none is cut by an edge;
 * what lies between them completes the pattern. Each column is fainter than the one outside it. The
 * tile in the face's cut corner is left out.
 */
export function tileColumns(
  end: "left" | "right",
  face: { width: number; height: number; cut: number },
  { motif, rows, columns }: { motif: TileMotif; rows: number; columns: number },
): TileColumn[] {
  const up = face.height / (rows * 2);
  const [across, corner] = motif === "star" ? [up, up * 1.42] : [up * 0.68, up];
  return Array.from({ length: columns }, (_, c) => {
    const inward = across * (1 + c * 2);
    const x = end === "left" ? inward : face.width - inward;
    let d = "";
    for (let row = 0; row < rows; row++) {
      const y = up * (1 + row * 2);
      // The cut corners are the top left and the bottom right.
      const drop = end === "left" ? y : face.height - y;
      if (inward + drop - corner < face.cut) continue;
      d +=
        motif === "star"
          ? star(x, y, up) + star(x, y, up * 0.42)
          : ogee(x, y, across, up) + tulip(x, y, up);
    }
    return { d, opacity: 0.5 * (1 - c / columns) };
  });
}

/**
 * A small face's piece of the same pattern: it runs off the whole corner at the top right, as a
 * tiled wall runs on behind a frame, and ends above the label's line and beside its last letter. (A
 * lone star in a corner read as a settings gear.)
 */
export function tilePiece(
  motif: TileMotif,
  { width, height }: { width: number; height: number },
): TileColumn[] {
  const [across, up] = motif === "star" ? [height / 4, height / 4] : [height * 0.21, height * 0.27];
  const tile = (x: number, y: number) =>
    motif === "star"
      ? star(x, y, up) + star(x, y, up * 0.42)
      : ogee(x, y, across, up) + ogee(x, y, across * 0.5, up * 0.56);
  return [
    { d: tile(width, 0), opacity: 0.6 },
    { d: tile(width, up * 2), opacity: 0.42 },
    { d: tile(width - across * 2, 0), opacity: 0.3 },
  ];
}
