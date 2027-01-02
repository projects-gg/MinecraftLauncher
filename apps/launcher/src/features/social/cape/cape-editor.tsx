// The cape editor (CREW-CAPE): a tintable design in the crew's own colours, with a border, the cut of
// its hem and an emblem. Each tile shows the cape as it would be with that choice, drawn by the app as
// the game draws it. Nothing here is a picture of the crew's making, so nothing waits for the staff.
import { Eyedropper } from "@phosphor-icons/react";
import { cn, MORE_BELOW_MASK, Segmented, Tooltip, useMoreBelow } from "@pl/ui";
import { keepPreviousData, useQuery } from "@tanstack/react-query";
import { type ReactElement, useEffect, useId, useMemo, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import { capeFront } from "@/features/skins/skin-art";
import { type CapeCustom, type CapeDesign, type CapeLook, capesApi } from "@/lib/api/capes-api";
import { ChosenRing, EmblemPicker, Label, tileClass, useRadioKeys } from "../crew-editor";
import { CREW_COLORS, crewColor, EMBLEMS, isEmblem } from "../crew-look";
import {
  BORDERS,
  type ColorField,
  changed,
  colorFields,
  cssColor,
  DYE_NAMES,
  DYES,
  HEMS,
  SPOTS,
  type Spot,
  spotOf,
} from "./model";

/** A colour dragged in the system's picker changes many times a second; the app draws the last one. */
const SETTLE_MS = 70;

function useSettled<T>(value: T): T {
  const [settled, setSettled] = useState(value);
  useEffect(() => {
    const timer = setTimeout(() => setSettled(value), SETTLE_MS);
    return () => clearTimeout(timer);
  }, [value]);
  return settled;
}

export interface Drawn {
  cape: string | null;
  borders: Array<string | null>;
  hems: Array<string | null>;
}

/** Each of these designs without an emblem, in the crew's colours: the editor's row of patterns. */
function usePatterns(designs: CapeDesign[], look: CapeLook): Record<string, string | null> {
  const { data } = useQuery({
    queryKey: ["crew-cape-patterns", look, designs.map((design) => design.id)],
    queryFn: async () =>
      Object.fromEntries(
        await Promise.all(
          designs.map(async (design) => {
            const [art] = await capesApi.draw(design.id, look, [{ spot: "none" }]);
            return [String(design.id), art ?? null] as const;
          }),
        ),
      ),
    staleTime: Number.POSITIVE_INFINITY,
    placeholderData: keepPreviousData,
  });
  return data ?? {};
}

const BORDER_TILES = ["none", ...BORDERS] as const;
const HEM_TILES = ["none", ...HEMS] as const;

/** The cape with the crew's changes, and with each border and cut in their place. */
export function useDrawn(
  design: CapeDesign | undefined,
  look: CapeLook,
  custom: CapeCustom,
): Drawn | undefined {
  const settled = useSettled(custom);
  const { data } = useQuery({
    queryKey: ["crew-cape-drawn", design?.id, look, settled],
    queryFn: async (): Promise<Drawn> => {
      const word = (key: string) => (key === "none" ? null : key);
      // The tiles leave the emblem out: it would cover most of what they differ in.
      const bare = changed(settled, "spot", "none");
      const all = await capesApi.draw(design?.id ?? 0, look, [
        settled,
        ...BORDER_TILES.map((key) => changed(bare, "border", word(key))),
        ...HEM_TILES.map((key) => changed(bare, "hem", word(key))),
      ]);
      const hems = 1 + BORDER_TILES.length;
      return { cape: all[0] ?? null, borders: all.slice(1, hems), hems: all.slice(hems) };
    },
    enabled: design !== undefined,
    staleTime: Number.POSITIVE_INFINITY,
    gcTime: 30_000,
    placeholderData: keepPreviousData,
  });
  return data;
}

export function CapeEditor({
  designs,
  design,
  onDesign,
  custom,
  onCustom,
  look,
  drawn,
}: {
  /** The designs that can be changed. */
  designs: CapeDesign[];
  design: CapeDesign;
  onDesign: (id: number) => void;
  custom: CapeCustom;
  onCustom: (custom: CapeCustom) => void;
  look: CapeLook;
  drawn: Drawn | undefined;
}) {
  const { t } = useTranslation();
  const set = (field: keyof CapeCustom, value: string | null) =>
    onCustom(changed(custom, field, value));
  const spot = spotOf(custom, design);
  const patterns = usePatterns(designs, look);
  const [moreBelow, list] = useMoreBelow();
  return (
    <div
      ref={list}
      className={cn(
        "-my-1 -mr-2 -ml-1.5 max-h-(--list) space-y-4 overflow-y-auto py-1.5 pr-3 pl-1.5",
        moreBelow && MORE_BELOW_MASK,
      )}
    >
      <div>
        <Label>{t("crewCape.editor.design")}</Label>
        <ArtTiles
          label={t("crewCape.editor.design")}
          items={designs.map((one) => String(one.id))}
          value={String(design.id)}
          onChange={(id) => onDesign(Number(id))}
          name={(id) => designs.find((one) => String(one.id) === id)?.name ?? ""}
          picture={(id) => patterns[id]}
        />
      </div>
      <Colors design={design} custom={custom} look={look} onColor={set} />
      <div>
        <Label>{t("crewCape.editor.hem")}</Label>
        <ArtTiles
          label={t("crewCape.editor.hem")}
          items={HEM_TILES}
          value={HEM_TILES.find((key) => key === custom.hem) ?? "none"}
          onChange={(key) => set("hem", key === "none" ? null : key)}
          name={(key) => t(`crewCape.editor.hems.${key}`)}
          picture={(_, index) => drawn?.hems[index]}
        />
      </div>
      <div>
        <div className="mb-2 flex items-center justify-between gap-3">
          <span className="text-[12.5px] text-ash-400">{t("crewCape.editor.emblem")}</span>
          <Segmented<Spot>
            value={spot}
            onValueChange={(value) => set("spot", value)}
            label={t("crewCape.editor.spot")}
            options={SPOTS.map((value) => ({
              value,
              label: t(`crewCape.editor.spots.${value}`),
            }))}
          />
        </div>
        {spot === "none" ? null : (
          <EmblemPicker
            value={emblemOf(custom.emblem ?? look.emblem)}
            emblems={EMBLEMS}
            columns={12}
            onChange={(emblem) => set("emblem", emblem)}
          />
        )}
      </div>
      <div>
        <Label>{t("crewCape.editor.border")}</Label>
        <ArtTiles
          label={t("crewCape.editor.border")}
          items={BORDER_TILES}
          value={BORDER_TILES.find((key) => key === custom.border) ?? "none"}
          onChange={(key) => set("border", key === "none" ? null : key)}
          name={(key) => t(`crewCape.editor.borders.${key}`)}
          picture={(_, index) => drawn?.borders[index]}
        />
      </div>
    </div>
  );
}

const emblemOf = (emblem: string) => (isEmblem(emblem) ? emblem : "shield");

/** Capes to choose from, each with its name below. */
function ArtTiles<T extends string>({
  label,
  items,
  value,
  onChange,
  name,
  picture,
}: {
  label: string;
  items: readonly T[];
  value: T;
  onChange: (value: T) => void;
  name: (item: T) => string;
  picture: (item: T, index: number) => string | null | undefined;
}) {
  const group = useRef<HTMLDivElement>(null);
  const onKey = useRadioKeys(items, 1, onChange, group);
  return (
    <div
      ref={group}
      role="radiogroup"
      aria-label={label}
      className="flex flex-wrap gap-x-1 gap-y-2"
    >
      {items.map((item, index) => {
        const chosen = item === value;
        const art = picture(item, index);
        return (
          // biome-ignore lint/a11y/useSemanticElements: a picture tile; the group handles arrows (APG radio group).
          <button
            key={item}
            type="button"
            role="radio"
            aria-checked={chosen}
            data-value={item}
            tabIndex={chosen ? 0 : -1}
            onClick={() => onChange(item)}
            onKeyDown={(event) => onKey(event, index)}
            className={cn(tileClass, "w-[54px] flex-col justify-start gap-1.5 rounded-md py-1")}
          >
            <span
              aria-hidden
              className="relative h-[56px] w-[35px] rounded-[3px] bg-obsidian-950/70"
              style={art ? capeFront(art) : undefined}
            >
              <ChosenRing on={chosen} className="rounded-[6px]" />
            </span>
            <span
              className={cn(
                "w-full text-center text-[12px] leading-[15px] break-words transition-colors duration-150",
                chosen ? "text-bone-50" : "text-ash-300",
              )}
            >
              {name(item)}
            </span>
          </button>
        );
      })}
    </div>
  );
}

/** The parts of the cape as wells; the dyes below go into the chosen one. */
function Colors({
  design,
  custom,
  look,
  onColor,
}: {
  design: CapeDesign;
  custom: CapeCustom;
  look: CapeLook;
  onColor: (field: ColorField, color: string | null) => void;
}) {
  const { t } = useTranslation();
  const [wanted, setWanted] = useState<ColorField>("color");
  const parts = useMemo(() => colorFields(custom, design), [custom, design]);
  const part = parts.includes(wanted) ? wanted : "color";
  const wells = useRef<HTMLDivElement>(null);
  const onWellKey = useRadioKeys(parts, 1, setWanted, wells);

  // What a part has while nothing is chosen for it.
  const crew = CREW_COLORS[crewColor(look.color)];
  const cloth = custom.color ? cssColor(custom.color) : null;
  const own: Record<ColorField, string> = {
    color: design.cloth,
    second: cloth ?? design.light,
    trim: "#e0a236",
    hemColor: `color-mix(in srgb, ${cloth ?? design.cloth} 22%, #0b0716)`,
    emblemColor: custom.color ? "#f6e3b8" : crew.glyph,
  };
  return (
    <div>
      <Label>{t("crewCape.editor.colors")}</Label>
      <div
        ref={wells}
        role="radiogroup"
        aria-label={t("crewCape.editor.colors")}
        className="mb-2.5 flex flex-wrap gap-1.5"
      >
        {parts.map((field, index) => {
          const chosen = field === part;
          const color = custom[field];
          return (
            // biome-ignore lint/a11y/useSemanticElements: a colour well; the group handles arrows (APG radio group).
            <button
              key={field}
              type="button"
              role="radio"
              aria-checked={chosen}
              data-value={field}
              tabIndex={chosen ? 0 : -1}
              onClick={() => setWanted(field)}
              onKeyDown={(event) => onWellKey(event, index)}
              className={cn(
                tileClass,
                "gap-2 rounded-md py-1.5 pr-3 pl-1.5 text-[12.5px]",
                chosen
                  ? "bg-white/[0.1] text-bone-50 ring-1 ring-white/25"
                  : "bg-white/[0.03] text-ash-300 hover:bg-white/[0.06]",
              )}
            >
              <Swatch color={color ? cssColor(color) : own[field]} className="size-[18px]" />
              {t(`crewCape.editor.parts.${field}`)}
            </button>
          );
        })}
      </div>
      <Dyes
        label={t(`crewCape.editor.parts.${part}`)}
        value={custom[part] ?? null}
        own={own[part]}
        ownLabel={t(`crewCape.editor.own.${part}`)}
        onChange={(color) => onColor(part, color)}
      />
    </div>
  );
}

function Swatch({ color, className }: { color: string; className?: string }) {
  return (
    <span
      aria-hidden
      className={cn("block rounded-[4px] ring-1 ring-white/20 ring-inset", className)}
      style={{ background: color }}
    />
  );
}

const OWN = "own";
const DYE_TILES = [OWN, ...DYE_NAMES] as const;

function Dyes({
  label,
  value,
  own,
  ownLabel,
  onChange,
}: {
  label: string;
  value: string | null;
  own: string;
  ownLabel: string;
  onChange: (color: string | null) => void;
}) {
  const { t } = useTranslation();
  const group = useRef<HTMLDivElement>(null);
  const picker = useId();
  const dye = DYE_NAMES.find((name) => DYES[name] === value);
  const chosen = value === null ? OWN : dye;
  const choose = (tile: (typeof DYE_TILES)[number]) => onChange(tile === OWN ? null : DYES[tile]);
  const onKey = useRadioKeys(DYE_TILES, 9, choose, group);
  const free = value !== null && !dye ? cssColor(value) : null;
  return (
    <div className="flex flex-wrap items-center gap-[7px]">
      <div
        ref={group}
        role="radiogroup"
        aria-label={label}
        className="flex flex-wrap items-center gap-[7px]"
      >
        {DYE_TILES.map((tile, index) => {
          const name = tile === OWN ? ownLabel : t(`crewCape.editor.dyes.${tile}`);
          const on = tile === chosen;
          return (
            <Tip key={tile} content={name}>
              {/* biome-ignore lint/a11y/useSemanticElements: a colour tile; the group handles arrows (APG radio group). */}
              <button
                type="button"
                role="radio"
                aria-checked={on}
                aria-label={name}
                data-value={tile}
                tabIndex={on || (chosen === undefined && index === 0) ? 0 : -1}
                onClick={() => choose(tile)}
                onKeyDown={(event) => onKey(event, index)}
                className={cn(
                  tileClass,
                  "size-[22px] rounded-[6px] ring-1 ring-white/15 ring-inset",
                )}
                style={{ background: tile === OWN ? own : `#${DYES[tile]}` }}
              >
                <ChosenRing on={on} className="rounded-[8px]" />
              </button>
            </Tip>
          );
        })}
      </div>
      <Tip content={t("crewCape.editor.free")}>
        <label
          htmlFor={picker}
          className={cn(
            tileClass,
            "size-[22px] rounded-[6px] bg-white/[0.06] ring-1 ring-white/15 ring-inset hover:bg-white/10",
            "has-[:focus-visible]:ring-2 has-[:focus-visible]:ring-gold-300",
          )}
          style={free ? { background: free } : undefined}
        >
          {free ? null : <Eyedropper aria-hidden size={14} className="text-bone-100" />}
          <input
            id={picker}
            type="color"
            aria-label={t("crewCape.editor.free")}
            className="absolute inset-0 size-full cursor-pointer opacity-0"
            value={free?.startsWith("#") ? free.toLowerCase() : "#808080"}
            onChange={(event) => onChange(event.target.value.slice(1).toLowerCase())}
          />
          <ChosenRing on={free !== null} className="rounded-[8px]" />
        </label>
      </Tip>
    </div>
  );
}

function Tip({ content, children }: { content: string; children: ReactElement }) {
  return <Tooltip content={content}>{children}</Tooltip>;
}
