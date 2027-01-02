// The browser preview's `capesApi` (CREW-CAPE): plain patterns drawn here, no art of the service's list.
// - `&capes=1` on a crew scenario of mock-social.ts turns the feature on (`teamFeatures`);
// - `&cape=none|design|own|asleep|nolink|sent|refused` the crew's cape (a design without it);
// - `&club=off|member|nodiscord` Premium Club: not on sale, in it, no Discord account; `&cape=locked`
//   is the crew without the right.
// A screenshot run may bring real textures: `window.__capes = [{ name, picture, editable?, … }]`, and
// the app's own drawing of the editor's capes: `window.__capeDraw(name, customs)`.
import type { CapeCustom, CapeDesign, CapesApi, CrewCape, PremiumClub } from "./capes-types";
import { pick } from "./mock-lang";

function param(key: string): string | null {
  if (typeof window === "undefined") return null;
  const fromSearch = new URLSearchParams(window.location.search).get(key);
  const fromHash = new URLSearchParams(window.location.hash.split("?")[1] ?? "").get(key);
  return fromSearch ?? fromHash;
}

const wait = (ms: number) => new Promise((resolve) => setTimeout(resolve, ms));

/** Paints a 64x32 texture: `at` gives the colour of a pixel of the cape's back (10x16). */
function texture(at: (x: number, y: number) => string): string {
  const canvas = document.createElement("canvas");
  canvas.width = 64;
  canvas.height = 32;
  const ctx = canvas.getContext("2d");
  if (!ctx) return "";
  const paint = (x: number, y: number, color: string) => {
    ctx.fillStyle = color;
    ctx.fillRect(x, y, 1, 1);
  };
  for (let y = 0; y < 16; y++) {
    for (let x = 0; x < 10; x++) paint(1 + x, 1 + y, at(x, y));
    paint(0, 1 + y, at(0, y));
    paint(11, 1 + y, at(9, y));
    for (let x = 0; x < 10; x++) paint(12 + x, 1 + y, at(9 - x, y));
  }
  for (let x = 0; x < 10; x++) {
    paint(1 + x, 0, at(x, 0));
    paint(11 + x, 0, at(x, 15));
  }
  return canvas.toDataURL("image/png");
}

const PATTERNS: Array<[string, string, string, string, (x: number, y: number) => boolean]> = [
  ["Şerit", "Stripe", "#8a2b2b", "#d9b25f", (x) => x === 4 || x === 5],
  ["Kuşak", "Sash", "#29466b", "#c9d3df", (x, y) => Math.abs(x + 3 - y) < 2],
  ["Dörtlü", "Quartered", "#3c6b43", "#dfe6d2", (x, y) => x < 5 === y < 8],
  ["Geçişli", "Fade", "#4d3566", "#b98ad0", (x, y) => (x + y) % 4 === 0],
  ["Pul", "Scales", "#2f6f72", "#9ad6cf", (x, y) => (x + (y % 2) * 2) % 4 === 0],
  ["Şövalye", "Knight", "#4a4f57", "#e6e1d6", (x, y) => x === 4 || x === 5 || y === 5 || y === 6],
];

type Brought = Pick<CapeDesign, "name" | "picture"> & Partial<CapeDesign>;
type Draw = (name: string, customs: CapeCustom[]) => Promise<string[]>;

let drawn: CapeDesign[] | null = null;

function designs(): CapeDesign[] {
  const brought = (window as { __capes?: Brought[] }).__capes;
  drawn ??= brought
    ? brought.map((design, at) => ({
        id: at + 1,
        editable: false,
        twoTone: false,
        trimmed: true,
        cloth: "#46bdb4",
        light: "#46bdb4",
        spot: "none",
        ...design,
      }))
    : PATTERNS.map(([tr, en, ground, mark, marked], at) => ({
        id: at + 1,
        name: pick(tr, en),
        picture: texture((x, y) => (marked(x, y) ? mark : ground)),
        editable: true,
        twoTone: true,
        trimmed: false,
        cloth: ground,
        light: mark,
        spot: "none",
      }));
  return drawn;
}

/** The crew's changes, roughly: the colours, a border and a straight hem. */
function roughly(design: number, custom: CapeCustom): string {
  const pattern = PATTERNS[(design - 1) % PATTERNS.length];
  if (!pattern) return "";
  const [, , ground, mark, marked] = pattern;
  const css = (color: string | undefined, other: string) =>
    color && /^[0-9a-f]{6}$/.test(color) ? `#${color}` : other;
  return texture((x, y) => {
    if (custom.border && (x === 0 || x === 9 || y === 0)) return css(custom.trim, "#e0a236");
    if (custom.hem && y > 12) return css(custom.hemColor, "#1c1626");
    return marked(x, y) ? css(custom.second, mark) : css(custom.color, ground);
  });
}

const ownPicture = () =>
  texture((x, y) =>
    Math.hypot(x - 4.5, y - 7) < 3.4 ? "#f0c453" : y > 11 ? "#1d2a44" : "#33507e",
  );

let current: CrewCape | null = null;
let club: PremiumClub | null = null;

function start(): CrewCape {
  const state = param("cape") ?? "design";
  const first = designs()[0];
  const bare: CrewCape = {
    cape: null,
    picture: null,
    name: null,
    may: param("capeMay") !== "0",
    entitled: state !== "locked" && state !== "asleep",
    worn: false,
    gameName: state === "nolink" ? null : "Tilki_42",
    custom: param("capeCustom") !== "0",
    own: null,
    sent: null,
  };
  const wearing: CrewCape = {
    ...bare,
    cape: { kind: "design", id: first?.id ?? 1 },
    picture: first?.picture ?? null,
    name: first?.name ?? null,
    worn: state !== "nolink",
  };
  switch (state) {
    case "none":
    case "locked":
      return bare;
    case "own":
      return {
        ...bare,
        cape: { kind: "own" },
        picture: ownPicture(),
        own: ownPicture(),
        worn: true,
      };
    case "sent":
      return { ...wearing, sent: { state: "waiting", picture: ownPicture(), reason: null } };
    case "refused":
      return {
        ...wearing,
        sent: {
          state: "refused",
          picture: ownPicture(),
          reason: pick("Başka bir oyunun logosu var.", "It has another game's logo."),
        },
      };
    default:
      return wearing;
  }
}

const crewCape = () => {
  current ??= start();
  return current;
};

const premium = () => {
  const state = param("club");
  club ??= {
    member: state === "member",
    priceKurus: state === "off" ? null : 200_000,
    discord: state !== "nodiscord",
    paying: false,
  };
  return club;
};

export const mockCapes: CapesApi = {
  async crew() {
    await wait(220);
    return crewCape();
  },
  async designs() {
    await wait(260);
    return designs();
  },
  async draw(id, _look, customs) {
    const design = designs().find((one) => one.id === id);
    const draw = (window as { __capeDraw?: Draw }).__capeDraw;
    return draw && design ? draw(design.name, customs) : customs.map((one) => roughly(id, one));
  },
  async choose(_teamId, look, cape) {
    await wait(360);
    const design = cape?.kind === "design" ? designs().find((one) => one.id === cape.id) : null;
    const custom = cape?.kind === "design" ? cape.custom : undefined;
    const made = design && custom ? await mockCapes.draw(design.id, look, [custom]) : [];
    current = {
      ...crewCape(),
      cape,
      picture: cape?.kind === "own" ? crewCape().own : (made[0] ?? design?.picture ?? null),
      name: design?.name ?? null,
      worn: cape !== null && crewCape().worn,
    };
    return current;
  },
  async wear(_teamId, _look, on) {
    await wait(240);
    current = { ...crewCape(), worn: on };
    return current;
  },
  async read() {
    await wait(200);
    return ownPicture();
  },
  async send(_teamId, _look, picture) {
    await wait(420);
    current = { ...crewCape(), sent: { state: "waiting", picture, reason: null } };
    return current;
  },
  async drop() {
    await wait(260);
    const now = crewCape();
    current = now.sent ? { ...now, sent: null } : { ...now, own: null };
    return current;
  },
  async club() {
    await wait(200);
    return premium();
  },
  async buyClub() {
    await wait(320);
    club = { ...premium(), paying: true };
  },
};
