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

pub fn tones(color: &str) -> Tones {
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

impl Tones {
    pub fn tint(&self, grey: u8) -> Rgba {
        let place = f32::from(grey) / 255.0 * 4.0;
        let step = (place as usize).min(3);
        let [r, g, b] = mix(self.steps[step], self.steps[step + 1], place - step as f32)
            .map(|part| part.round().clamp(0.0, 255.0) as u8);
        [r, g, b, 255]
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
