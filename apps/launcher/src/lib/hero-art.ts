import april1672 from "@/assets/art/hero-april-fools-1672.webp";
import april2560 from "@/assets/art/hero-april-fools-2560.webp";
import hero1672 from "@/assets/art/hero-dragon-1.webp";
import hero2560 from "@/assets/art/hero-dragon-2560.webp";
import easter1672 from "@/assets/art/hero-easter-1672.webp";
import easter2560 from "@/assets/art/hero-easter-2560.webp";
import event1672 from "@/assets/art/hero-event-1672.webp";
import event2560 from "@/assets/art/hero-event-2560.webp";
import feast1672 from "@/assets/art/hero-feast-1672.webp";
import feast2560 from "@/assets/art/hero-feast-2560.webp";
import halloween1672 from "@/assets/art/hero-halloween-1672.webp";
import halloween2560 from "@/assets/art/hero-halloween-2560.webp";
import ramadan1672 from "@/assets/art/hero-ramadan-1672.webp";
import ramadan2560 from "@/assets/art/hero-ramadan-2560.webp";
import month1672 from "@/assets/art/hero-ramadan-month-1672.webp";
import month2560 from "@/assets/art/hero-ramadan-month-2560.webp";
import sacrifice1672 from "@/assets/art/hero-sacrifice-1672.webp";
import sacrifice2560 from "@/assets/art/hero-sacrifice-2560.webp";
import valentine1672 from "@/assets/art/hero-valentine-1672.webp";
import valentine2560 from "@/assets/art/hero-valentine-2560.webp";
import winter1672 from "@/assets/art/hero-winter-1672.webp";
import winter2560 from "@/assets/art/hero-winter-2560.webp";
import type { GradeLayer, SeasonLook } from "@/lib/season";

/**
 * The bundled key art and its larger copy (HERO-SHARP). The master is only 1672x941
 * (`D:/ProLauncher-build/art/hero-dragon-1.png`; lossless copy in LandingPage
 * `assets/art/hero-dragon-master.webp`), and Home draws it over the window plus 48 px, zoomed up to
 * 1.13 by the drift: a maximised 1920x1080 window stretched it ~1.3x, 2560x1440 or Windows scaling
 * of 125-150 % up to ~1.9x, and it looked soft. Both are WebP (every webview decodes it; AVIF is
 * not certain on WebKitGTK or older macOS) from the lossless master with sharp_yuv, method 6: 1672
 * at q80; 2560 a Lanczos upscale with a light sharpen (sigma 0.6) at q70, since it carries no
 * detail beyond the master (q70 to q88 measured the same sharpness on screen). Resampling, not
 * new detail, but sharper than the webview's own scaling. Real 4K needs a larger master.
 */
export const heroArt = hero1672;

const HERO_SRCSET = `${hero1672} 1672w, ${hero2560} 2560w`;

/** The larger copy, only for the bundled art (art from Studio is a single file). */
export function heroArtSrcSet(url: string): string | undefined {
  return url === hero1672 ? HERO_SRCSET : undefined;
}

/**
 * The bundled art painted anew for a season (SEASON-2220): the same dragon and castle under snow,
 * in glazed turquoise under a new moon and lanterns, in cobalt and porcelain over terraces of
 * tulips, in bone above pumpkins, in rose under bunting
 * (`D:/ProLauncher-build/art/season-2220/`, 1344x756 masters encoded as above); since SEASON-2224 in
 * pearl among climbing roses, in the quiet blue of Ramazan's nights, in moss with painted eggs
 * hidden in the castle, and on 1 April as a hen of the same size (`season-2224/`, 1376x768). Only
 * the picture in use is ever loaded.
 */
interface Painting {
  url: string;
  srcSet: string;
  /** Shade over it on Home, under the headline. */
  grade: GradeLayer[];
}

/** Night over the corner Home's headline stands in, where a painting is lighter than the original. */
const shade = (near: string, far: string): GradeLayer[] => [
  {
    blend: "multiply",
    background: `radial-gradient(95% 80% at 6% 100%, rgb(${near}) 0%, rgb(${far}) 50%, white 80%)`,
  },
];

const PAINTED: Partial<Record<NonNullable<SeasonLook["skin"]>, Painting>> = {
  winter: {
    url: winter1672,
    srcSet: `${winter1672} 1672w, ${winter2560} 2560w`,
    // Its frozen falls are white where the original's glow was orange, right under the headline.
    grade: shade("74 86 110", "104 116 140"),
  },
  ramadan: {
    url: ramadan1672,
    srcSet: `${ramadan1672} 1672w, ${ramadan2560} 2560w`,
    grade: shade("80 100 108", "120 140 148"),
  },
  "ramadan-month": {
    url: month1672,
    srcSet: `${month1672} 1672w, ${month2560} 2560w`,
    grade: shade("112 124 134", "150 162 172"),
  },
  valentine: {
    url: valentine1672,
    srcSet: `${valentine1672} 1672w, ${valentine2560} 2560w`,
    grade: shade("104 80 88", "140 116 124"),
  },
  easter: {
    url: easter1672,
    srcSet: `${easter1672} 1672w, ${easter2560} 2560w`,
    // A bright morning again: white clouds under the headline.
    grade: shade("70 92 78", "104 126 110"),
  },
  "april-fools": {
    url: april1672,
    srcSet: `${april1672} 1672w, ${april2560} 2560w`,
    grade: shade("92 74 74", "132 112 112"),
  },
  sacrifice: {
    url: sacrifice1672,
    srcSet: `${sacrifice1672} 1672w, ${sacrifice2560} 2560w`,
    // A bright morning: its clouds are white beside the headline.
    grade: shade("66 78 108", "98 112 144"),
  },
  // A feast of its own date: lamps on strings alone, no moon and no tulips to say which one it is.
  holiday: {
    url: feast1672,
    srcSet: `${feast1672} 1672w, ${feast2560} 2560w`,
    grade: shade("80 100 108", "120 140 148"),
  },
  halloween: {
    url: halloween1672,
    srcSet: `${halloween1672} 1672w, ${halloween2560} 2560w`,
    grade: shade("92 80 108", "130 118 146"),
  },
  event: {
    url: event1672,
    srcSet: `${event1672} 1672w, ${event2560} 2560w`,
    grade: shade("96 72 96", "134 108 134"),
  },
};

export interface SeasonPicture {
  url: string;
  srcSet: string | undefined;
  /** The season's grade over it; only shade over one painted for it. */
  grade: SeasonLook["grade"];
  /**
   * The season's colour over its blurred copy behind the other pages. A painting needs it too:
   * blurred, winter's was one grey wash with a brown smear where its windows are.
   */
  pageGrade: SeasonLook["pageGrade"];
}

/** Home's picture in a season: painted for it when it is the bundled one, else graded. */
export function seasonPicture(url: string, look: SeasonLook): SeasonPicture {
  const painted = url === hero1672 && look.skin ? PAINTED[look.skin] : undefined;
  const { grade, pageGrade } = look;
  if (painted) return { ...painted, pageGrade };
  return { url, srcSet: heroArtSrcSet(url), grade, pageGrade };
}
