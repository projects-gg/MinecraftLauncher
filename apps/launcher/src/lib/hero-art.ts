import hero1672 from "@/assets/art/hero-dragon-1.webp";
import hero2560 from "@/assets/art/hero-dragon-2560.webp";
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
 * their windows lit (`D:/ProLauncher-build/art/season-2220/`, a 1344x756 master encoded as above).
 * Only the picture in use is ever loaded.
 */
interface Painting {
  url: string;
  srcSet: string;
  /** Shade over it on Home, under the headline. */
  grade: GradeLayer[];
  /**
   * The season's colour over its blurred copy behind the other pages: blurred, a painting is one
   * grey wash with a brown smear where its windows are.
   */
  pageGrade: GradeLayer[];
}

const PAINTED: Partial<Record<NonNullable<SeasonLook["skin"]>, Painting>> = {
  winter: {
    url: winter1672,
    srcSet: `${winter1672} 1672w, ${winter2560} 2560w`,
    // Its frozen falls are white where the original's glow was orange, right under Home's headline:
    // night over that corner keeps the words above 3:1 at every window size.
    grade: [
      {
        blend: "multiply",
        background:
          "radial-gradient(95% 80% at 6% 100%, rgb(74 86 110) 0%, rgb(104 116 140) 50%, white 80%)",
      },
    ],
    pageGrade: [{ blend: "color", background: "rgb(88 103 125)", opacity: 0.94 }],
  },
};

export interface SeasonPicture {
  url: string;
  srcSet: string | undefined;
  /** The season's grade over it, and over its blurred copy; a painting has its own. */
  grade: SeasonLook["grade"];
  pageGrade: SeasonLook["pageGrade"];
}

/** Home's picture in a season: painted for it when it is the bundled one, else graded. */
export function seasonPicture(url: string, look: SeasonLook): SeasonPicture {
  const painted = url === hero1672 && look.skin ? PAINTED[look.skin] : undefined;
  if (painted) return painted;
  return { url, srcSet: heroArtSrcSet(url), grade: look.grade, pageGrade: look.pageGrade };
}
