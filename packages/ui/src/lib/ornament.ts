/**
 * The seasons' drawn ornaments besides snow (SEASON-2220): strings of lamps, bunting, webs, tile
 * work, a climbing rose, eggs in the grass and a hen's tracks, each as a few long paths, one per colour, so a trim is a handful of elements however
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

/**
 * The month of Ramazan (SEASON-2224): one crescent between four small stars, each on its own
 * thread. The strings of lamps wait for the bayram.
 */
export function moonAndStars(x: number): Stroke[] {
  const stars = [
    { x: x - 46, y: 4.4, r: 2 },
    { x: x - 25, y: 8.2, r: 2.9 },
    { x: x + 25, y: 8.2, r: 2.9 },
    { x: x + 46, y: 4.4, r: 2 },
  ];
  const threads = [...stars.map((one) => ({ x: one.x, y: one.y - one.r })), { x, y: 3.4 }];
  return [
    {
      d: threads.map((t) => `M${n(t.x)} 0V${n(t.y)}`).join(""),
      stroke: "#c8a45a",
      width: 0.7,
      opacity: 0.7,
    },
    { d: stars.map((one) => star(one.x, one.y, one.r)).join(""), fill: "#e9cf94" },
    { d: crescent(x, 10, 6.9), fill: "#f8e6b8" },
  ];
}

/** A ring of round petals, `r` px to their tips around `x y`: a rose's rings seen from above. */
function petals(x: number, y: number, r: number, count: number, turn = 0): string {
  const at = (i: number, reach: number) => {
    const angle = turn + (i * 2 * Math.PI) / count;
    return `${n(x + Math.cos(angle) * reach)} ${n(y + Math.sin(angle) * reach)}`;
  };
  let d = `M${at(0, r * 0.84)}`;
  for (let i = 0; i < count; i++) d += `Q${at(i + 0.5, r * 1.24)} ${at(i + 1, r * 0.84)}`;
  return `${d}z`;
}

/**
 * A leaf from its stalk at `x y`, `l` px long, pointing at `angle` (0 is right, down is positive);
 * `wide` bows its sides.
 */
function leaf(x: number, y: number, l: number, angle: number, wide = 0.42): string {
  const p = (along: number, side: number) =>
    `${n(x + Math.cos(angle) * along * l - Math.sin(angle) * side * l)} ${n(y + Math.sin(angle) * along * l + Math.cos(angle) * side * l)}`;
  return `M${p(0, 0)}Q${p(0.45, wide)} ${p(1, 0)}Q${p(0.45, -wide)} ${p(0, 0)}z`;
}

/** Sevgililer Günü: the castle's climbing rose along the command bar, a bloom every few leaves. */
export function vine(
  length: number,
  { from, inset, span }: { from: number; inset: number; span: number },
): Stroke[] {
  const room = Math.max(0, length - inset - from);
  const blooms = Math.max(1, Math.round(room / span));
  const each = room / blooms;
  // The stem swings twice between two blooms, and bears a leaf on both sides of every swing.
  const swing = each / 4;
  let stem = `M${n(from)} 2.6`;
  let [light, dark] = ["", ""];
  for (let i = 0; i < blooms * 4; i++) {
    const down = i % 2 === 0;
    stem += `q${n(swing / 2)} ${down ? 5.2 : -4.4} ${n(swing)} ${i % 4 === 0 ? 0.4 : i % 4 === 2 ? -0.4 : 0}`;
    const x = from + (i + 0.5) * swing;
    const y = down ? 5.2 : 0.6;
    const long = 6.4 + ((i * 7) % 5) * 0.5;
    light += leaf(x - 1, y, long, down ? 0.9 : 0.5);
    dark += leaf(x + 1, y, long * 0.86, down ? 2.3 : 2.5);
  }
  const roses = Array.from({ length: blooms }, (_, i) => ({
    x: from + (i + 0.5) * each,
    y: 5.6,
    r: i % 2 === 0 ? 5.6 : 4.7,
  }));
  const ring = (share: number, count: number, turn: number) =>
    roses.map(({ x, y, r }) => petals(x, y, r * share, count, turn)).join("");
  return [
    { d: stem, stroke: "#5d7a4e", width: 1.1 },
    { d: dark, fill: "#3f5f40" },
    { d: light, fill: "#6d8f59" },
    { d: ring(1, 5, 0.3), fill: "#8d1a30" },
    { d: ring(0.76, 5, 0.95), fill: "#b92a42" },
    { d: ring(0.48, 4, 0.2), fill: "#d84c5f" },
    { d: ring(0.24, 3, 0.6), fill: "#8d1a30" },
  ];
}

/** An egg's shell and the bands painted on it. */
const SHELLS = [
  { shell: "#fbeedb", paint: "#d9654c" },
  { shell: "#8ec3cd", paint: "#fdf3dc" },
  { shell: "#f3d585", paint: "#3f8f94" },
];

/** An egg `h` px high standing on `x y`, leaning by `lean`, with two bands and a zigzag between. */
function paintedEgg(x: number, y: number, h: number, lean: number) {
  const [cos, sin] = [Math.cos(lean), Math.sin(lean)];
  const p = (dx: number, up: number) =>
    `${n(x + (dx * cos + up * sin) * h)} ${n(y - (up * cos - dx * sin) * h)}`;
  const zigzag = [-0.35, -0.21, -0.07, 0.07, 0.21, 0.35]
    .map((dx, i) => `${i === 0 ? "M" : "L"}${p(dx, i % 2 === 0 ? 0.32 : 0.47)}`)
    .join("");
  return {
    shell: `M${p(0, 1)}C${p(0.25, 1)} ${p(0.39, 0.62)} ${p(0.39, 0.38)}C${p(0.39, 0.14)} ${p(0.21, 0)} ${p(0, 0)}C${p(-0.21, 0)} ${p(-0.39, 0.14)} ${p(-0.39, 0.38)}C${p(-0.39, 0.62)} ${p(-0.25, 1)} ${p(0, 1)}z`,
    paint: `M${p(-0.29, 0.66)}Q${p(0, 0.6)} ${p(0.29, 0.66)}${zigzag}M${p(-0.3, 0.16)}Q${p(0, 0.1)} ${p(0.3, 0.16)}`,
  };
}

/** A tuft of grass: its middle, how far it spreads to either side, and the eggs hidden in it. */
interface Nest {
  x: number;
  spread: number;
  eggs: { at: number; h: number; lean: number; look: 0 | 1 | 2 }[];
}

/** Paskalya: painted eggs in tufts of spring grass, standing on an edge. */
export function nests(tufts: Nest[]): Stroke[] {
  let [back, front] = ["", ""];
  const eggs = SHELLS.map((look) => ({ ...look, d: "", bands: "" }));
  for (const { x, spread, eggs: hidden } of tufts) {
    const blades = Math.round(spread / 1.5);
    for (let i = 0; i <= blades; i++) {
      // Highest in the middle; every blade leans outwards, a little unlike its neighbours.
      const out = (i / blades) * 2 - 1;
      const foot = x + out * spread;
      const high = (11 - Math.abs(out) * 6.5) * (0.72 + ((i * 5) % 7) * 0.05);
      const tip = `${n(foot + out * 4 + ((i % 3) - 1))} ${n(0.6 - high)}`;
      const blade = `M${n(foot - 1)} 0.6Q${n(foot - 0.6)} ${n(0.6 - high * 0.6)} ${tip}Q${n(foot + 1)} ${n(0.6 - high * 0.5)} ${n(foot + 1)} 0.6z`;
      if (i % 2 === 0) back += blade;
      else
        front += `M${n(foot - 0.9)} 0.6Q${n(foot - 0.5)} ${n(0.6 - high * 0.34)} ${n(foot + out * 2.4)} ${n(0.6 - high * 0.56)}Q${n(foot + 0.9)} ${n(0.6 - high * 0.3)} ${n(foot + 0.9)} 0.6z`;
    }
    for (const { at, h, lean, look } of hidden) {
      const { shell, paint } = paintedEgg(x + at, 0.4, h, lean);
      const one = eggs[look];
      if (!one) continue;
      one.d += shell;
      one.bands += paint;
    }
  }
  return [
    { d: back, fill: "#56783a" },
    ...eggs
      .filter((one) => one.d)
      .flatMap((one) => [
        { d: one.d, fill: one.shell },
        { d: one.bands, stroke: one.paint, width: 1.1 },
      ]),
    { d: front, fill: "#8fb04f" },
  ];
}

/** Along the command bar: three tufts at uneven places, however long it is; the last hides nothing. */
export function barNests(length: number): Stroke[] {
  return nests([
    { x: length * 0.13, spread: 15, eggs: [{ at: 1, h: 13, lean: 0.16, look: 0 }] },
    {
      x: length * 0.49,
      spread: 21,
      eggs: [
        { at: -6, h: 12, lean: -0.2, look: 2 },
        { at: 6, h: 14, lean: 0.12, look: 1 },
      ],
    },
    { x: length * 0.8, spread: 11, eggs: [] },
  ]);
}

/** A hen's footprint around its heel `x y`, `s` px long, walking towards `angle`. */
function footprint(x: number, y: number, s: number, angle: number): string {
  const toe = (turn: number, reach: number) => leaf(x, y, s * reach, angle + turn, 0.17);
  return toe(0, 1) + toe(-0.74, 0.84) + toe(0.74, 0.84) + toe(Math.PI, 0.44);
}

interface Spot {
  x: number;
  y: number;
}

/** 1 Nisan: a hen walked here, left foot, right foot, straight from one spot to another. */
export function tracks(
  from: Spot,
  to: Spot,
  {
    step,
    apart,
    size,
    fill,
    opacity,
  }: { step: number; apart: number; size: number; fill: string; opacity: number },
): Stroke[] {
  const way = Math.atan2(to.y - from.y, to.x - from.x);
  const steps = Math.floor(Math.hypot(to.x - from.x, to.y - from.y) / step);
  const d = Array.from({ length: steps + 1 }, (_, i) => {
    const side = ((i % 2 === 0 ? -1 : 1) * apart) / 2;
    const x = from.x + Math.cos(way) * i * step - Math.sin(way) * side;
    const y = from.y + Math.sin(way) * i * step + Math.cos(way) * side;
    // Hens turn their toes in a little.
    return footprint(x, y, size, way - Math.sign(side) * 0.16);
  }).join("");
  return [{ d, fill, opacity }];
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

/** What grows out of a small face's corner: a piece of those tiles, a rose, a spring daisy. */
export type CornerMotif = TileMotif | "rose" | "daisy";

/** One ring of a motif around `x y`, `r` px out; `i` counts from the outside. */
function cornerRing(motif: CornerMotif, x: number, y: number, r: number, i: number): string {
  if (motif === "star") return star(x, y, r);
  if (motif === "tulip") return ogee(x, y, r, r);
  // A rose's rings are turned against each other; a daisy has one ring of long petals and its eye.
  if (motif === "rose") return petals(x, y, r * 0.8, 8 - i, 0.35 + i * 0.5);
  if (i > 0) return i === 1 ? "" : petals(x, y, r, 12);
  let d = "";
  for (let k = 0; k < 14; k++) {
    const angle = ((k + 0.5) * 2 * Math.PI) / 14;
    d += leaf(x + Math.cos(angle) * r * 0.36, y + Math.sin(angle) * r * 0.36, r * 0.6, angle);
  }
  return d;
}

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
 * A small face's piece of the same pattern: a quarter rosette that grows out of the whole corner at
 * the top right, as the corner pieces of a tiled panel or a binding do. It ends before the label
 * does. (A lone star, whole or halved by the edge, read as a settings gear beside the last letter.)
 */
export function tilePiece(
  motif: CornerMotif,
  { width, height }: { width: number; height: number },
): TileColumn[] {
  return [0.42, 0.28, 0.14]
    .map((share, i) => ({
      d: cornerRing(motif, width, 0, height * share, i),
      opacity: 0.6 - i * 0.08,
    }))
    .filter((ring) => ring.d);
}
