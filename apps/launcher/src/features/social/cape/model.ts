// "Ekip Pelerini" (CREW-CAPE) without React: the picker's choices as radio values and back, and what the
// cape editor changes on a design.
import type { CapeChoice, CapeCustom, CapeDesign } from "@/lib/api/capes-types";
import { CREW_COLORS, EMBLEMS } from "../crew-look";

/** Radio value of "no cape". */
export const NO_CAPE = "none";
/** Radio value of the crew's own design. */
export const OWN_CAPE = "own";

export function choiceValue(cape: CapeChoice | null): string {
  if (cape === null) return NO_CAPE;
  return cape.kind === "own" ? OWN_CAPE : `design-${cape.id}`;
}

export function choiceOf(value: string): CapeChoice | null {
  if (value === OWN_CAPE) return { kind: "own" };
  const id = Number(value.replace("design-", ""));
  return value.startsWith("design-") && Number.isInteger(id) ? { kind: "design", id } : null;
}

/** The largest file that is read (the app refuses more, commands/capes.rs). */
export const MAX_FILE_BYTES = 2 * 1024 * 1024;

/** The words of `pl_cape::Custom`, in the editor's order; `none` is the editor's own. */
export const BORDERS = ["line", "corners", "sides", "collar"] as const;
export const HEMS = [
  "band",
  "tails",
  "point",
  "waves",
  "teeth",
  "battlement",
  "slant",
  "torn",
] as const;
export const SPOTS = ["none", "top", "center", "low"] as const;
export type Spot = (typeof SPOTS)[number];

/** The parts of a cape with a colour of their own. */
export const COLOR_FIELDS = ["color", "second", "trim", "hemColor", "emblemColor"] as const;
export type ColorField = (typeof COLOR_FIELDS)[number];

/** The game's sixteen dyes, a colour every player knows by name. */
export const DYES = {
  white: "f9fffe",
  lightGray: "9d9d97",
  gray: "474f52",
  black: "1d1d21",
  brown: "835432",
  red: "b02e26",
  orange: "f9801d",
  yellow: "fed83d",
  lime: "80c71f",
  green: "5e7c16",
  cyan: "169c9c",
  lightBlue: "3ab3da",
  blue: "3c44aa",
  purple: "8932b8",
  magenta: "c74ebd",
  pink: "f38baa",
} as const;
export type Dye = keyof typeof DYES;
export const DYE_NAMES = Object.keys(DYES) as Dye[];

/** `custom` with one thing changed; null leaves it to the design or the crew. */
export function changed(
  custom: CapeCustom,
  field: keyof CapeCustom,
  value: string | null,
): CapeCustom {
  const { [field]: _, ...rest } = custom;
  return value === null ? rest : { ...rest, [field]: value };
}

const FIELDS = [
  "color",
  "second",
  "trim",
  "border",
  "hem",
  "hemColor",
  "emblem",
  "emblemColor",
  "spot",
] as const satisfies ReadonlyArray<keyof CapeCustom>;

/** One text for the same changes, whatever their order. */
const textOf = (custom: CapeCustom | undefined) =>
  FIELDS.map((field) => custom?.[field] ?? "").join("|");

export function sameChoice(a: CapeChoice | null, b: CapeChoice | null): boolean {
  if (choiceValue(a) !== choiceValue(b)) return false;
  return a?.kind !== "design" || b?.kind !== "design" || textOf(a.custom) === textOf(b.custom);
}

/** Where the emblem is: the crew's choice, else the design's place. */
export function spotOf(custom: CapeCustom, design: CapeDesign): Spot {
  const spot = custom.spot ?? design.spot;
  return SPOTS.find((known) => known === spot) ?? "none";
}

/** The parts this cape has a colour for. */
export function colorFields(custom: CapeCustom, design: CapeDesign): ColorField[] {
  return COLOR_FIELDS.filter((field) => {
    if (field === "second") return design.twoTone;
    if (field === "trim") return design.trimmed || custom.border !== undefined;
    if (field === "hemColor") return custom.hem !== undefined;
    if (field === "emblemColor") return spotOf(custom, design) !== "none";
    return true;
  });
}

/** A stored colour as CSS. */
export function cssColor(color: string): string {
  const crew = (CREW_COLORS as Record<string, { edge: string }>)[color];
  return crew ? crew.edge : `#${color}`;
}

/** Another look on the same design: two colours that stand apart, a cut, an emblem now and then. */
export function shuffled(design: CapeDesign, random: () => number = Math.random): CapeCustom {
  const pick = <T>(list: readonly T[]): T => list[Math.floor(random() * list.length)] as T;
  const maybe = <T>(chance: number, list: readonly T[]) =>
    random() < chance ? pick(list) : undefined;
  const cloth = pick(DYE_NAMES);
  const other = pick(DYE_NAMES.filter((dye) => dye !== cloth));
  const hem = maybe(0.7, HEMS);
  const look: CapeCustom = {
    color: DYES[cloth],
    second: design.twoTone ? DYES[other] : undefined,
    border: maybe(0.4, BORDERS),
    hem,
    hemColor: hem ? DYES[other] : undefined,
    emblem: pick(EMBLEMS),
    spot: pick(["none", "top", "center"] as const),
  };
  return Object.fromEntries(Object.entries(look).filter(([, value]) => value !== undefined));
}
