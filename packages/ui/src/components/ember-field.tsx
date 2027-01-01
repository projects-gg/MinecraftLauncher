import { useEffect, useRef, useState } from "react";
import { cn } from "../lib/cn";
import { useAmbientMotion, useResting } from "../perf";
import { useReduceMotion } from "../reduced-motion";

interface Ember {
  x: number;
  y: number;
  vx: number;
  vy: number;
  size: number;
  life: number;
  maxLife: number;
  hue: number;
  phase: number;
  /** A flake's nearness, 0 (far, small, slow) to 1; 0 for everything else. */
  near: number;
}

/**
 * `lights` (SEASON-AUTO, a feast): a calm few soft lights that rise slowly and twinkle, larger and
 * paler than embers, so they read apart from the fire of the brand's art. `petals` (SEASON-2224):
 * a few petals that come down on the wind, swaying and turning over.
 */
export type ParticleKind = "embers" | "sparks" | "snow" | "lights" | "petals" | "none";

/**
 * The colours of embers and sparks (snow is white): the brand's fire, a season's own (SEASON-AUTO:
 * Halloween's pumpkin orange with witch violet, a feast's gold, an event's bright gold glints, drawn
 * with the lights' pale core so they show on the fiery art). Petals are a `rose`'s or spring
 * `blossom`.
 */
export type EmberPalette = "ember" | "halloween" | "gold" | "spark" | "rose" | "blossom";

/** Hue bands of a palette: each ember draws its hue from one band, chosen by weight. */
const PALETTES: Record<EmberPalette, Array<{ min: number; span: number; weight: number }>> = {
  ember: [{ min: 28, span: 18, weight: 1 }],
  halloween: [
    { min: 18, span: 16, weight: 0.62 },
    { min: 268, span: 22, weight: 0.38 },
  ],
  gold: [{ min: 40, span: 12, weight: 1 }],
  spark: [{ min: 44, span: 10, weight: 1 }],
  rose: [{ min: 348, span: 10, weight: 1 }],
  blossom: [{ min: 340, span: 20, weight: 1 }],
};

/** A petal's two sides, each from its foot to its rim. */
const PETALS: Partial<Record<EmberPalette, [foot: string, rim: string][]>> = {
  rose: [
    ["#7c1429", "#d4485d"],
    ["#a93349", "#f0a3a8"],
  ],
  blossom: [
    ["#f2c9cf", "#fffaf4"],
    ["#e3e0b4", "#fdfbe9"],
  ],
};

/** A hue from `palette` for the random numbers `pick` and `spread` (both 0 to 1). */
export function emberHue(palette: EmberPalette, pick: number, spread: number): number {
  const bands = PALETTES[palette];
  let left = pick;
  for (const band of bands) {
    if (left < band.weight) return band.min + spread * band.span;
    left -= band.weight;
  }
  const last = bands[bands.length - 1] ?? { min: 28, span: 18 };
  return last.min + spread * last.span;
}

/** Glow sprites are cut every 2° of hue. */
const HUE_STEP = 2;
const SPRITE_PX = 64;
const sprites = new Map<number, HTMLCanvasElement>();
const lightSprites = new Map<number, HTMLCanvasElement>();
const petalSprites = new Map<string, HTMLCanvasElement>();
let flakeSprite: HTMLCanvasElement | null = null;

/**
 * Snow falls in depth (SEASON-2220): most flakes are far, small, slow and faint, a few are near,
 * large, soft and quick. One even size read as white dots over the picture.
 */
const SNOW_SHARE = 1.35;
/** From this nearness a flake is drawn soft (out of focus) instead of as a dot. */
const SNOW_SOFT = 0.34;

/** Lights are a calm few: this share of the embers' count. */
const LIGHTS_SHARE = 0.6;
/** Petals are fewer still: a shower of them is a wedding. */
const PETALS_SHARE = 0.3;
/**
 * Snow comes in under the title bar (`--spacing-titlebar`, 0 where there is none): no flake above
 * it, full strength this far below it.
 */
const SNOW_FADE_PX = 56;

/**
 * The embers draw at most 60 times a second: on a 120/144 Hz display every frame would double
 * the canvas work and its compositor commits for motion nobody can tell apart (slow drift,
 * moved by elapsed time, so the speed stays the same). A frame up to 2 ms early still counts, so
 * a 60 Hz display never drops to 30.
 */
const FRAME_MS = 1000 / 60;
const FRAME_SLACK_MS = 2;

/**
 * The glow of one ember (or light), drawn once per hue step at full strength. Each frame then only
 * scales and fades a copy (`drawImage` + `globalAlpha`), the same picture as a radial gradient
 * built per ember per frame, at a fraction of the main-thread time (the home page draws up to 110
 * embers up to 60 times a second).
 */
function emberSprite(hue: number, light = false): HTMLCanvasElement | null {
  const cache = light ? lightSprites : sprites;
  const step = Math.floor(hue / HUE_STEP);
  const cached = cache.get(step);
  if (cached) return cached;
  const sprite = document.createElement("canvas");
  sprite.width = SPRITE_PX;
  sprite.height = SPRITE_PX;
  const ctx = sprite.getContext("2d");
  if (!ctx) return null;
  const h = (step + 0.5) * HUE_STEP;
  const c = SPRITE_PX / 2;
  const g = ctx.createRadialGradient(c, c, 0, c, c, c);
  if (light) {
    // A pale, bright core in a soft halo: a lantern's light rather than a coal.
    g.addColorStop(0, `hsla(${h + 8}, 100%, 92%, 1)`);
    g.addColorStop(0.2, `hsla(${h + 4}, 100%, 76%, 0.8)`);
    g.addColorStop(0.5, `hsla(${h}, 95%, 58%, 0.22)`);
    g.addColorStop(1, `hsla(${h - 6}, 90%, 45%, 0)`);
  } else {
    g.addColorStop(0, `hsla(${h + 12}, 100%, 78%, 1)`);
    g.addColorStop(0.35, `hsla(${h}, 95%, 56%, 0.55)`);
    g.addColorStop(1, `hsla(${h - 10}, 90%, 40%, 0)`);
  }
  ctx.fillStyle = g;
  ctx.fillRect(0, 0, SPRITE_PX, SPRITE_PX);
  cache.set(step, sprite);
  return sprite;
}

/** A near flake: a soft white disc, drawn once. */
function softFlake(): HTMLCanvasElement | null {
  if (flakeSprite) return flakeSprite;
  const sprite = document.createElement("canvas");
  sprite.width = SPRITE_PX;
  sprite.height = SPRITE_PX;
  const ctx = sprite.getContext("2d");
  if (!ctx) return null;
  const c = SPRITE_PX / 2;
  const g = ctx.createRadialGradient(c, c, 0, c, c, c);
  g.addColorStop(0, "rgba(255, 255, 255, 1)");
  g.addColorStop(0.42, "rgba(240, 247, 255, 0.86)");
  g.addColorStop(0.72, "rgba(222, 236, 252, 0.3)");
  g.addColorStop(1, "rgba(210, 228, 250, 0)");
  ctx.fillStyle = g;
  ctx.fillRect(0, 0, SPRITE_PX, SPRITE_PX);
  flakeSprite = sprite;
  return sprite;
}

/** A petal, round at its rim with a small notch and narrow at its foot, drawn once for each side. */
function petalSprite(palette: EmberPalette, side: number): HTMLCanvasElement | null {
  const tones = PETALS[palette]?.[side];
  if (!tones) return null;
  const key = `${palette} ${side}`;
  const cached = petalSprites.get(key);
  if (cached) return cached;
  const sprite = document.createElement("canvas");
  sprite.width = SPRITE_PX;
  sprite.height = SPRITE_PX;
  const ctx = sprite.getContext("2d");
  if (!ctx) return null;
  const g = ctx.createLinearGradient(0, 60, 0, 6);
  g.addColorStop(0, tones[0]);
  g.addColorStop(0.75, tones[1]);
  ctx.fillStyle = g;
  ctx.beginPath();
  ctx.moveTo(32, 60);
  ctx.bezierCurveTo(14, 50, 6, 24, 18, 10);
  ctx.quadraticCurveTo(26, 2, 32, 12);
  ctx.quadraticCurveTo(38, 2, 46, 10);
  ctx.bezierCurveTo(58, 24, 50, 50, 32, 60);
  ctx.fill();
  petalSprites.set(key, sprite);
  return sprite;
}

/**
 * How strong a particle is at `t` of its life (0 to 1): embers flare up fast and die out slowly;
 * lights, snow and petals hold their strength through most of their way (a flake that faded early read as
 * a sparse, peach-tinted snowfall over the fire); an event's glints flash up and fade over their
 * second half.
 */
export function particleFade(kind: ParticleKind, t: number, palette?: EmberPalette): number {
  if (kind === "lights") return Math.min(1, t / 0.15) * Math.min(1, (1 - t) / 0.3);
  if (kind === "snow" || kind === "petals") {
    return Math.min(1, t / 0.1) * Math.min(1, (1 - t) / 0.25);
  }
  if (palette === "spark") return Math.min(1, t / 0.08) * Math.min(1, (1 - t) / 0.5);
  return Math.min(1, t * 6) * (1 - t) ** 1.4;
}

/** How much of a flake at `y` shows under a title bar `clearTop` px tall (full strength below it). */
export function snowTopFade(y: number, clearTop: number): number {
  if (clearTop <= 0) return 1;
  return Math.min(1, Math.max(0, (y - clearTop) / SNOW_FADE_PX));
}

/**
 * When the embers start they fade in. When they pause (a game starts, Performance mode) they
 * keep drifting while they fade out: a scene that went still in one frame read as a glitch, most
 * of all right after OYNA. When the player rests (no input for a while, another window in front)
 * no new ember rises and the field fades slowly, a fire dying down; the next input brings it back
 * from wherever the fade got to, with the embers still in the air.
 */
export const EMBER_FADE_IN_MS = 900;
export const EMBER_FADE_OUT_MS = 600;
export const EMBER_REST_FADE_MS = 2400;

/**
 * How strong the field is `dtMs` after it was `strength` (0 to 1): rising towards 1 while it may
 * draw (`on`), else sinking towards 0, slowly while the player rests.
 */
export function emberStrength(strength: number, dtMs: number, on: boolean, resting: boolean) {
  if (on) return Math.min(1, strength + dtMs / EMBER_FADE_IN_MS);
  return Math.max(0, strength - dtMs / (resting ? EMBER_REST_FADE_MS : EMBER_FADE_OUT_MS));
}

/** A box with words in it, in the field's pixels. */
export interface CalmBox {
  left: number;
  top: number;
  right: number;
  bottom: number;
}

/** How much of a flake or a light shows among words, and how far outside their box it is whole. */
const CALM_ALPHA = 0.2;
const CALM_EDGE = 36;

/** A particle's strength at a place: faint inside a calm box, whole `CALM_EDGE` px outside it. */
export function calmFade(x: number, y: number, boxes: CalmBox[]): number {
  let fade = 1;
  for (const box of boxes) {
    const away = Math.max(box.left - x, x - box.right, box.top - y, y - box.bottom);
    if (away >= CALM_EDGE) continue;
    fade = Math.min(fade, CALM_ALPHA + (1 - CALM_ALPHA) * (Math.max(0, away) / CALM_EDGE));
  }
  return fade;
}

/**
 * Rising ember particles on a single canvas. Runs outside React state; draws only while ambient
 * motion may run (not under reduced motion, in Performance mode, with the window hidden, while
 * the game runs or while the player rests). Between those times nothing runs at all: no frame is
 * requested and the canvas is hidden.
 */
export function EmberField({
  kind = "embers",
  palette = "ember",
  density = 1,
  calm,
  className,
}: {
  kind?: ParticleKind;
  palette?: EmberPalette;
  density?: number;
  /**
   * Boxes with words in them: what is pale is faint there (a flake beside a word reads as a full
   * stop, a light on one washes it out). Embers are not: they spend their short life down there.
   */
  calm?: (width: number, height: number) => CalmBox[];
  className?: string;
}) {
  const canvasRef = useRef<HTMLCanvasElement>(null);
  const on = useAmbientMotion() && kind !== "none";
  const resting = useResting();
  const reduce = useReduceMotion();
  // What the drawing loop heads for, read on every frame.
  const wish = useRef({ on, resting, reduce });
  // Starts the drawing loop unless it runs (a loop still fading out turns around instead).
  const wake = useRef<(() => void) | null>(null);
  // Drawing or fading out: the canvas stays shown until the fade ended.
  const [live, setLive] = useState(false);

  useEffect(() => {
    const canvas = canvasRef.current;
    if (!canvas || kind === "none") return;
    const ctx = canvas.getContext("2d");
    if (!ctx) return;

    let running = false;
    let frame = 0;
    let width = 0;
    let height = 0;
    let dpr = 1;
    let last = 0;
    // When the next frame may draw (see FRAME_MS).
    let next = 0;
    let strength = 0;
    // The first top-up of a new loop spreads embers over the scene; later ones rise from below.
    let seeded = false;
    const particles: Ember[] = [];
    const snow = kind === "snow";
    const petals = kind === "petals";
    // What comes down from the sky instead of rising from the fire.
    const falls = snow || petals;
    const lights = kind === "lights";
    // Lights and an event's glints draw with the pale, bright core.
    const pale = lights || palette === "spark";
    // The title bar's height: what falls comes in under it.
    let clearTop = 0;
    let boxes: CalmBox[] = [];

    const resize = () => {
      dpr = Math.min(window.devicePixelRatio || 1, 2);
      width = canvas.clientWidth;
      height = canvas.clientHeight;
      canvas.width = Math.max(1, Math.floor(width * dpr));
      canvas.height = Math.max(1, Math.floor(height * dpr));
      ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
      clearTop =
        Number.parseFloat(getComputedStyle(canvas).getPropertyValue("--spacing-titlebar")) || 0;
      boxes = calm?.(width, height) ?? [];
    };

    const target = () =>
      Math.min(
        110,
        Math.round(
          ((width * height) / 14000) *
            density *
            (lights ? LIGHTS_SHARE : snow ? SNOW_SHARE : petals ? PETALS_SHARE : 1),
        ),
      );

    const spawn = (initial: boolean): Ember => {
      const near = falls ? Math.random() ** (snow ? 2.6 : 1.8) : 0;
      const maxLife = falls
        ? // Long enough to reach the ground from the top at its own speed.
          14 + Math.random() * 14
        : lights
          ? 7 + Math.random() * 5
          : 3.5 + Math.random() * 4.5;
      return {
        x: Math.random() * width,
        // Snow and petals fall in from the top and embers rise from below; a light is lit where it floats
        // (it fades in over the lower two thirds), so the few of them fill the scene.
        y: falls
          ? initial
            ? Math.random() * height
            : -10
          : initial
            ? height * (0.35 + Math.random() * 0.65)
            : lights
              ? height * (0.3 + Math.random() * 0.7)
              : height + 10,
        // The wind takes petals to the right, the way the dragon looks.
        vx: petals
          ? 8 + near * 14 + Math.random() * 8
          : (Math.random() - 0.5) * (snow ? 8 + near * 16 : lights ? 6 : 10),
        vy: falls
          ? 15 + near * (snow ? 44 : 22) + Math.random() * 8
          : lights
            ? -(8 + Math.random() * 14)
            : -(18 + Math.random() * 46),
        size: falls
          ? (snow ? 0.7 : 3.6) + near * (snow ? 3 : 4.6) + Math.random() * 0.4
          : kind === "sparks"
            ? 0.6 + Math.random() * 1.2
            : lights
              ? 1.8 + Math.random() * 1.6
              : 0.8 + Math.random() * 1.9,
        life: initial ? Math.random() * maxLife : 0,
        maxLife,
        hue: emberHue(palette, Math.random(), Math.random()),
        phase: Math.random() * Math.PI * 2,
        near,
      };
    };

    const stop = () => {
      running = false;
      cancelAnimationFrame(frame);
      ctx.clearRect(0, 0, width, height);
      particles.length = 0;
      setLive(false);
    };

    const tick = (now: number) => {
      if (!canvas.isConnected) {
        stop();
        return;
      }
      frame = requestAnimationFrame(tick);
      if (now < next - FRAME_SLACK_MS) return;
      // Keep the 60 Hz rhythm (a 144 Hz display draws every 2nd or 3rd frame); after a stall
      // start over instead of drawing several frames back to back.
      next = now - next > FRAME_MS ? now + FRAME_MS : next + FRAME_MS;
      const dtMs = Math.min(50, now - last);
      last = now;
      const want = wish.current;
      // Reduced motion came on: nothing drifts out, the embers go at once.
      if (!want.on && want.reduce) {
        stop();
        return;
      }
      strength = emberStrength(strength, dtMs, want.on, want.resting);
      if (!want.on && strength <= 0) {
        stop();
        return;
      }
      const dt = dtMs / 1000;
      ctx.clearRect(0, 0, width, height);
      ctx.globalCompositeOperation = falls ? "source-over" : "lighter";

      // Winding down, nothing new rises.
      if (want.on) {
        const count = target();
        while (particles.length < count) {
          // What falls starts over the whole scene (a band of new flakes along the top read as a
          // glitch); half the embers or lights start in the air, the rest rise from below.
          particles.push(spawn(!seeded && (falls || particles.length < count / 2)));
        }
        if (count > 0) seeded = true;
      }

      for (let i = particles.length - 1; i >= 0; i--) {
        const p = particles[i];
        if (!p) continue;
        p.life += dt;
        p.phase += dt * 2.2;
        // A petal sways wider and slower than a flake.
        const sway = petals
          ? Math.sin(p.phase * 0.5) * 20
          : Math.sin(p.phase) * (snow ? 10 : lights ? 5 : 8);
        p.x += (p.vx + sway) * dt;
        p.y += p.vy * dt;
        const t = p.life / p.maxLife;
        if (t >= 1 || p.y < -20 || p.y > height + 20 || (petals && p.x > width + 20)) {
          // A spent ember is replaced while the field is on; winding down, it is simply gone.
          if (want.on) particles[i] = spawn(false);
          else particles.splice(i, 1);
          continue;
        }
        // Embers flicker and lights twinkle slowly; what falls comes in under the title bar.
        const flicker = falls
          ? 1
          : lights
            ? 0.7 + Math.sin(p.phase * 1.4) * 0.3
            : 0.75 + Math.sin(p.phase * 3.1) * 0.25;
        const top =
          (falls ? snowTopFade(p.y, clearTop) : 1) *
          (falls || pale ? calmFade(p.x, p.y, boxes) : 1);
        const alpha = particleFade(kind, t, palette) * flicker * top * strength;
        if (petals) {
          // It turns as it sways, and over and over about its own length: the far side shows then.
          // Never quite edge-on: a sliver that small reads as a scratch.
          const over = Math.cos(p.phase * 0.7 + p.hue);
          const sprite = petalSprite(palette, over < 0 ? 1 : 0);
          if (!sprite) continue;
          ctx.save();
          ctx.translate(p.x, p.y);
          ctx.rotate(p.hue + Math.sin(p.phase * 0.5) * 0.9 + p.life * 0.25);
          ctx.scale(Math.max(0.4, Math.abs(over)), 1);
          ctx.globalAlpha = alpha * (0.62 + p.near * 0.34);
          ctx.drawImage(sprite, -p.size, -p.size, p.size * 2, p.size * 2);
          ctx.restore();
        } else if (snow) {
          const shine = alpha * (0.5 + p.near * 0.42);
          const soft = p.near > SNOW_SOFT ? softFlake() : null;
          if (soft) {
            const r = p.size * 1.7;
            ctx.globalAlpha = shine;
            ctx.drawImage(soft, p.x - r, p.y - r, r * 2, r * 2);
            ctx.globalAlpha = 1;
          } else {
            ctx.fillStyle = `rgba(232, 242, 253, ${shine})`;
            ctx.beginPath();
            ctx.arc(p.x, p.y, p.size, 0, Math.PI * 2);
            ctx.fill();
          }
        } else {
          const r = p.size * (lights ? 4 : 3.2);
          const sprite = emberSprite(p.hue, pale);
          if (!sprite) continue;
          ctx.globalAlpha = alpha;
          ctx.drawImage(sprite, p.x - r, p.y - r, r * 2, r * 2);
        }
      }
      ctx.globalAlpha = 1;
    };

    const start = () => {
      if (running) return;
      running = true;
      strength = 0;
      seeded = false;
      last = performance.now();
      next = 0;
      setLive(true);
      frame = requestAnimationFrame(tick);
    };

    resize();
    // Also sizes the canvas when it shows (it is hidden while nothing draws).
    const observer = new ResizeObserver(resize);
    observer.observe(canvas);
    wake.current = start;
    if (wish.current.on) start();

    return () => {
      wake.current = null;
      observer.disconnect();
      // Gone with its page, or a new kind of particles or palette (a season began): at once.
      if (running) stop();
    };
  }, [kind, density, palette, calm]);

  useEffect(() => {
    wish.current = { on, resting, reduce };
    if (on) wake.current?.();
  }, [on, resting, reduce]);

  return (
    <canvas
      ref={canvasRef}
      aria-hidden
      className={cn(
        "pointer-events-none absolute inset-0 size-full",
        !on && !live && "hidden",
        className,
      )}
    />
  );
}
