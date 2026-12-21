// Title glyphs from an item art document (docs/content-format.md "Item art" → Glyphs): the lookup
// InventoryView lays a window title out with. IA-ART's Projects document names glyphs by code point
// only (the last one of a code point wins); a document whose glyphs name a font, or a server's pack
// art (PACK-ART, `source: "pack"`), by (font, code point), a glyph without `font` and a title run
// without one both being `minecraft:default`.
import { DEFAULT_FONT, fontName } from "../components/inventory/text";
import type { TitleGlyph, TitleGlyphLookup } from "../components/inventory/types";
import type { ItemArtDoc } from "./types";

/** Whether the document's glyphs are read by (font, code point). */
export function glyphsByFont(doc: ItemArtDoc): boolean {
  return (
    doc.source === "pack" || (doc.glyphs ?? []).some((glyph) => typeof glyph.font === "string")
  );
}

function fontKey(font: string | undefined, codePoint: number): string {
  return `${font ? fontName(font) : DEFAULT_FONT}\n${codePoint}`;
}

/**
 * The document's title glyphs as a lookup, with pictures at `fileUrl(path)` (a picture whose URL is
 * empty only moves the pen); undefined when the document has none. The caller decides whether the
 * document applies (its `hosts`, or pack art attached to the account).
 */
export function titleGlyphLookup(
  doc: ItemArtDoc,
  fileUrl: (path: string) => string,
): TitleGlyphLookup | undefined {
  const glyphs = doc.glyphs;
  if (!Array.isArray(glyphs) || glyphs.length === 0) return undefined;
  const byFont = glyphsByFont(doc);
  const byKey = new Map<string, TitleGlyph>();
  const byCodePoint = new Map<number, TitleGlyph>();
  for (const glyph of glyphs) {
    const codePoint = typeof glyph.char === "string" ? glyph.char.codePointAt(0) : undefined;
    if (codePoint === undefined || typeof glyph.advance !== "number") continue;
    const image = glyph.image;
    const src = image?.file?.path ? fileUrl(image.file.path) : "";
    const value: TitleGlyph = {
      advance: glyph.advance,
      ...(image && src
        ? { image: { src, width: image.width, height: image.height, ascent: image.ascent } }
        : {}),
    };
    if (byFont) byKey.set(fontKey(glyph.font, codePoint), value);
    else byCodePoint.set(codePoint, value);
  }
  return byFont
    ? (codePoint, font) => byKey.get(fontKey(font, codePoint))
    : (codePoint) => byCodePoint.get(codePoint);
}
