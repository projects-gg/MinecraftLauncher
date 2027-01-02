//! A crew's colour on a grey design.

use crate::Rgba;

/// The crew colours (the launcher's `crew-look.ts`): the frame's fill, its edge, the emblem.
pub const COLORS: [(&str, [u32; 3]); 12] = [
    ("gold", [0x6E4A12, 0xE89A2C, 0xF6D58E]),
    ("copper", [0x74361A, 0xD9824E, 0xF6D58E]),
    ("crimson", [0x6E1C22, 0xD9574D, 0xF6D58E]),
    ("rose", [0x6C2141, 0xDB6E99, 0xF6D58E]),
    ("purple", [0x452868, 0xA57BE0, 0xF6D58E]),
    ("navy", [0x1C2B57, 0x6F8EE0, 0xF6D58E]),
    ("blue", [0x17466E, 0x5AA6E0, 0xF3EBDD]),
    ("teal", [0x12514F, 0x46BDB4, 0xF3EBDD]),
    ("green", [0x1C4F31, 0x5DB47E, 0xF6D58E]),
    ("silver", [0x3A3D48, 0xB3B9C8, 0xF3EBDD]),
    ("ivory", [0xD6CAB4, 0xF3EBDD, 0x2A1D10]),
    ("obsidian", [0x141118, 0x6B6172, 0xF6D58E]),
];

type Rgb = [f32; 3];

/// Five steps from the colour's shadow to its light; greys fall between them.
pub struct Tones {
    steps: [Rgb; 5],
    /// The emblem's colour on this crew colour.
    pub glyph: Rgba,
}

fn rgb(hex: u32) -> Rgb {
    [(hex >> 16) & 255, (hex >> 8) & 255, hex & 255].map(|part| part as f32)
}

fn mix(a: Rgb, b: Rgb, t: f32) -> Rgb {
    std::array::from_fn(|i| a[i] + (b[i] - a[i]) * t)
}

/// The tones of a crew colour's key, or of any colour as six hex digits; gold for anything else.
pub fn tones(color: &str) -> Tones {
    if let Some(any) = hex(color) {
        return of_any(any);
    }
    let (key, [fill, edge, glyph]) = COLORS
        .iter()
        .find(|(key, _)| *key == color)
        .unwrap_or(&COLORS[0]);
    let (fill, edge) = (rgb(*fill), rgb(*edge));
    let steps = match *key {
        // The two that are not a shade and a light of one hue: ivory's cloth is light, obsidian's dark.
        "ivory" => [rgb(0x7A6B55), rgb(0xA8987C), fill, edge, rgb(0xFFFAF0)],
        "obsidian" => [rgb(0x0A080D), fill, rgb(0x2A2431), rgb(0x473F50), edge],
        _ => [
            // Shadows lean to a cold dark, lights to a warm white: the game's own shading.
            mix(fill, rgb(0x0B0716), 0.5),
            fill,
            mix(fill, edge, 0.5),
            edge,
            mix(edge, rgb(0xFFF1D6), 0.45),
        ],
    };
    let [r, g, b] = rgb(*glyph).map(|part| part as u8);
    Tones {
        steps,
        glyph: [r, g, b, 255],
    }
}

/// `rrggbb`; no crew colour's key has six hex digits.
fn hex(color: &str) -> Option<u32> {
    let digits = color.len() == 6 && color.bytes().all(|byte| byte.is_ascii_hexdigit());
    digits
        .then(|| u32::from_str_radix(color, 16).ok())
        .flatten()
}

/// The picked colour is the cloth where the light falls; the same shading as the crew colours',
/// less of it on a very light colour, which would turn to mud.
fn of_any(color: u32) -> Tones {
    let base = rgb(color);
    let light = luminance(base);
    let (cold, warm) = (rgb(0x0B0716), rgb(0xFFF1D6));
    let depth = if light > 0.7 { 0.62 } else { 1.0 };
    let glyph = if light > 0.55 { 0x2A1D10 } else { 0xF6E3B8 };
    let [r, g, b] = rgb(glyph).map(|part| part as u8);
    Tones {
        steps: [
            mix(base, cold, 0.82 * depth),
            mix(base, cold, 0.6 * depth),
            mix(base, cold, 0.3 * depth),
            base,
            mix(base, warm, 0.45),
        ],
        glyph: [r, g, b, 255],
    }
}

fn luminance([r, g, b]: Rgb) -> f32 {
    (0.299 * r + 0.587 * g + 0.114 * b) / 255.0
}

/// How bright a pixel is, as the grey it would be.
pub fn brightness([r, g, b, _]: Rgba) -> u8 {
    (luminance([r, g, b].map(f32::from)) * 255.0).round() as u8
}

impl Tones {
    pub fn tint(&self, grey: u8) -> Rgba {
        let place = f32::from(grey) / 255.0 * 4.0;
        let step = (place as usize).min(3);
        let [r, g, b] = mix(self.steps[step], self.steps[step + 1], place - step as f32)
            .map(|part| part.round().clamp(0.0, 255.0) as u8);
        [r, g, b, 255]
    }

    /// The colour itself, as an emblem is drawn in it.
    pub fn cloth(&self) -> Rgba {
        self.tint(0xBF)
    }

    /// The darkest step, for an emblem's shadow.
    pub fn shadow(&self) -> Rgba {
        let [r, g, b] = self.steps[0].map(|part| part as u8);
        [r, g, b, 255]
    }
}

/// Grey pixels of a `tint` design take the crew's colour; trim in any real colour stays. A few
/// levels apart still count: editors round.
pub fn is_grey(pixel: Rgba) -> bool {
    let [r, g, b, _] = pixel;
    r.max(g).max(b) - r.min(g).min(b) <= 6
}
