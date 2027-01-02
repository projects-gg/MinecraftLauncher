//! What a crew changes on a tintable design (the cape editor): its cloth's two colours, the colour of
//! its trim, a border, the cut of its hem, and an emblem of its choice. Kept as words and colours, a
//! hundred bytes or so, and drawn here each time: no picture of it is stored or sent.
//!
//! The hem is drawn, not cut out: the game draws a cape solid, so see-through pixels would be black
//! in most versions. Below the cut lies a cloth of its own colour, with the cut's shadow on it.

use serde::{Deserialize, Serialize};

use crate::layout::{BACK_H, BACK_W, BACK_X, BACK_Y};
use crate::tone::{self, Tones};
use crate::{Cape, Rgba};

/// A crew's choices over a tintable design. Everything left out follows the design or the crew. A
/// colour is a crew colour's key or six hex digits; a word a newer launcher added changes nothing.
#[derive(Debug, Clone, Default, PartialEq, Eq, Hash, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase", default)]
pub struct Custom {
    /// The cloth; none: the crew's colour.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub color: Option<String>,
    /// The design's light parts; none: the cloth's colour.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub second: Option<String>,
    /// The trim and the border; none: the design's own gold.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub trim: Option<String>,
    /// A border in the trim's colour: a word of [`BORDERS`].
    #[serde(skip_serializing_if = "Option::is_none")]
    pub border: Option<String>,
    /// The cut of the hem: a word of [`HEMS`].
    #[serde(skip_serializing_if = "Option::is_none")]
    pub hem: Option<String>,
    /// The cloth below the cut; none: a dark shade of the cape's.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub hem_color: Option<String>,
    /// An emblem of [`crate::EMBLEMS`]; none: the crew's.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub emblem: Option<String>,
    /// None: what goes with the cloth.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub emblem_color: Option<String>,
    /// Where the emblem goes (`none`: nowhere); none: the design's place.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub spot: Option<String>,
}

impl Custom {
    pub fn is_empty(&self) -> bool {
        *self == Self::default()
    }
}

/// The cuts: for each column of the back, how many rows lie below the cut.
pub const HEMS: [(&str, [usize; BACK_W]); 8] = [
    ("band", [3, 3, 3, 3, 3, 3, 3, 3, 3, 3]),
    ("tails", [1, 2, 3, 4, 5, 5, 4, 3, 2, 1]),
    ("point", [5, 4, 3, 2, 1, 1, 2, 3, 4, 5]),
    ("waves", [3, 2, 2, 3, 4, 4, 3, 2, 2, 3]),
    ("teeth", [2, 4, 2, 4, 2, 2, 4, 2, 4, 2]),
    ("battlement", [4, 4, 2, 2, 4, 4, 2, 2, 4, 4]),
    ("slant", [1, 2, 2, 3, 3, 4, 4, 5, 5, 6]),
    ("torn", [2, 4, 3, 5, 2, 3, 6, 3, 4, 2]),
];

/// The borders, in the trim's colour.
pub const BORDERS: [&str; 4] = ["line", "corners", "sides", "collar"];

/// Gold as the designs draw their trim: its shade, itself, its light.
const GOLD: [Rgba; 3] = [
    [0x8A, 0x5A, 0x14, 255],
    [0xE0, 0xA2, 0x36, 255],
    [0xF5, 0xD4, 0x8C, 255],
];

/// Greys from here on are a design's light parts.
const LIGHT_PART: u8 = 0x78;

/// The grey that shows a picked colour as it is.
const CLOTH: u8 = 0xBF;

/// Whether a design has a dark and a light part for two colours: each at least a sixth of the back.
pub(crate) fn two_tone(cape: &Cape) -> bool {
    let (mut dark, mut light) = (0, 0);
    for y in 0..BACK_H {
        for x in 0..BACK_W {
            let pixel = cape.at(BACK_X + x, BACK_Y + y);
            match tone::is_grey(pixel) {
                true if pixel[1] >= LIGHT_PART => light += 1,
                true => dark += 1,
                false => {}
            }
        }
    }
    dark.min(light) * 6 >= BACK_W * BACK_H
}

/// The grey most of the back has, among those `part` takes.
fn field(cape: &Cape, part: impl Fn(u8) -> bool) -> u8 {
    let mut greys = [(0_u32, 0_u32); 16];
    for y in 0..BACK_H {
        for x in 0..BACK_W {
            let pixel = cape.at(BACK_X + x, BACK_Y + y);
            if tone::is_grey(pixel) && part(pixel[1]) {
                let (count, sum) = &mut greys[usize::from(pixel[1] >> 4)];
                *count += 1;
                *sum += u32::from(pixel[1]);
            }
        }
    }
    let (count, sum) = greys.into_iter().max().unwrap_or_default();
    sum.checked_div(count).map_or(CLOTH, |mean| mean as u8)
}

/// The fields of both parts in a colour.
pub(crate) fn cloths(cape: &Cape, color: &str) -> [Rgba; 2] {
    let tones = tone::tones(color);
    let two = two_tone(cape);
    [
        tones.tint(field(cape, |grey| !two || grey < LIGHT_PART)),
        tones.tint(field(cape, |grey| !two || grey >= LIGHT_PART)),
    ]
}

/// `grey` of a part whose field is `field`, with that field at [`CLOTH`]: a picked colour is then
/// what most of the part shows, however dark the design was drawn. Its lights stay that colour's.
fn lifted(grey: u8, field: u8) -> u8 {
    let level = u32::from(grey) * u32::from(CLOTH) / u32::from(field.max(1));
    level.min(0xD8) as u8
}

/// The cloth of a design: its greys in the cape's colours, its trim in the trim's. Without a picked
/// colour the crew's own falls on the greys as the design has them.
pub(crate) fn dye(cape: &mut Cape, cloth: &Tones, custom: &Custom) {
    let two = two_tone(cape);
    let second = custom.second.as_deref().filter(|_| two);
    let second = second.map(tone::tones);
    let picked = custom.color.is_some();
    let dark = field(cape, |grey| !two || grey < LIGHT_PART);
    let light = field(cape, |grey| grey >= LIGHT_PART);
    let trim = custom.trim.as_deref().map(tone::tones);
    for pixel in &mut cape.px {
        if pixel[3] == 0 {
            continue;
        }
        if tone::is_grey(*pixel) {
            let grey = pixel[1];
            *pixel = match &second {
                Some(second) if grey >= LIGHT_PART => second.tint(lifted(grey, light)),
                // Still the lighter of the two parts.
                None if picked && two && grey >= LIGHT_PART => {
                    let level = 0xE8 + i32::from(grey) / 2 - i32::from(light) / 2;
                    cloth.tint(level.clamp(0, 255) as u8)
                }
                _ if picked => cloth.tint(lifted(grey, dark)),
                _ => cloth.tint(grey),
            };
        } else if let Some(trim) = &trim {
            *pixel = trim.tint(tone::brightness(*pixel));
        }
    }
}

/// The hem and the border, on the back alone; whether anything was drawn.
pub(crate) fn sew(cape: &mut Cape, cloth: &Tones, custom: &Custom) -> bool {
    let cut = custom
        .hem
        .as_deref()
        .and_then(|key| HEMS.iter().find(|(name, _)| *name == key));
    if let Some((_, rows)) = cut {
        let below = custom.hem_color.as_deref().map(tone::tones);
        for (x, &rows) in rows.iter().enumerate() {
            for depth in 0..rows {
                // The cut's shadow lies on the first row below it.
                let first = depth + 1 == rows;
                let pixel = match &below {
                    Some(tones) => tones.tint(if first { 0x4C } else { fold(x) }),
                    None => cloth.tint(if first { 0 } else { 0x16 + fold(x) / 8 }),
                };
                cape.set(BACK_X + x, BACK_Y + BACK_H - 1 - depth, pixel);
            }
        }
    }
    let border = custom.border.as_deref().filter(|key| BORDERS.contains(key));
    if let Some(border) = border {
        // A border follows the cut; a band is only a stripe, so it stays inside.
        let rows = cut.filter(|(name, _)| *name != "band");
        let floors = rows.map_or([BACK_H; BACK_W], |(_, rows)| rows.map(|rows| BACK_H - rows));
        let trim = custom.trim.as_deref().map(tone::tones);
        for y in 0..BACK_H {
            for x in 0..BACK_W {
                if on_border(border, &floors, x, y) {
                    // Lit from the top left, as the designs' own trim is.
                    let step = match (x + y) % 5 {
                        0 => 2,
                        _ if y + 1 >= floors[x] || x + 1 == BACK_W => 0,
                        _ => 1,
                    };
                    let pixel = trim
                        .as_ref()
                        .map_or(GOLD[step], |trim| trim.tint(tone::brightness(GOLD[step])));
                    cape.set(BACK_X + x, BACK_Y + y, pixel);
                }
            }
        }
    }
    cut.is_some() || border.is_some()
}

/// The soft folds of a cloth, as a grey.
const fn fold(x: usize) -> u8 {
    match x % 4 {
        0 => 0xA0,
        2 => 0xBC,
        _ => 0xAE,
    }
}

/// `floors`: for each column, the first row below the cloth.
fn on_border(border: &str, floors: &[usize; BACK_W], x: usize, y: usize) -> bool {
    let floor = floors[x];
    if y >= floor {
        return false;
    }
    let side = x == 0 || x == BACK_W - 1;
    // A step of the cut is an edge to its side too.
    let end = y == 0 || y + 1 == floor || (!side && y >= floors[x - 1].min(floors[x + 1]));
    let (from_side, from_end) = (x.min(BACK_W - 1 - x), y.min(floor - 1 - y));
    match border {
        "line" => side || end,
        "corners" => (side || end) && from_side + from_end <= 2,
        "sides" => side,
        // A collar over the shoulders and its clasp.
        _ => y < 2 || (y == 2 && (4..6).contains(&x)),
    }
}
