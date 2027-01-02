//! The 36 crew emblems as 8x8 stamps: what a cape's ten pixels can show of them.

use crate::{Cape, Rgba, layout};

const SIZE: usize = 8;

/// Where a design leaves room for the crew's emblem on the back.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Spot {
    #[default]
    None,
    Top,
    Center,
    Low,
}

impl Spot {
    pub const ALL: [Self; 4] = [Self::None, Self::Top, Self::Center, Self::Low];

    pub fn key(self) -> &'static str {
        match self {
            Self::None => "none",
            Self::Top => "top",
            Self::Center => "center",
            Self::Low => "low",
        }
    }

    /// A key as the service sends it; one from a newer service draws no emblem.
    pub fn from_key(key: &str) -> Self {
        Self::ALL
            .into_iter()
            .find(|spot| spot.key() == key)
            .unwrap_or_default()
    }

    /// The stamp's top left pixel in the texture.
    pub(crate) fn place(self) -> Option<(usize, usize)> {
        let down = match self {
            Self::None => return None,
            Self::Top => 2,
            Self::Center => 4,
            Self::Low => 6,
        };
        Some((layout::BACK_X + 1, layout::BACK_Y + down))
    }
}

/// `#` the emblem's colour, `o` its shade, `.` the cloth. The launcher's picker order.
#[rustfmt::skip]
pub const EMBLEMS: [(&str, [&str; SIZE]); 36] = [
    ("sword", ["......##", ".....##o", "....##o.", "#..##o..", ".###o...", "..##....", ".#o.#...", "#o......"]),
    ("shield", ["########", "#oo##oo#", "#oo##oo#", "########", "#oo##oo#", ".#o##o#.", "..####..", "...##..."]),
    ("axe", ["#..oo..#", "##.oo.##", "###oo###", "###oo###", "##.oo.##", "#..oo..#", "...oo...", "...oo..."]),
    ("crown", ["........", "#..##..#", "##.##.##", "########", "########", "#o####o#", "########", "........"]),
    ("trophy", ["########", "#.####.#", "#.####.#", ".######.", "..####..", "...##...", "...oo...", "..####.."]),
    ("flag", ["o##.....", "o#####..", "o#######", "o#######", "o#####..", "o##.....", "o.......", "o......."]),
    ("target", ["..####..", ".#....#.", "#..##..#", "#.####.#", "#.####.#", "#..##..#", ".#....#.", "..####.."]),
    ("skull", [".######.", "########", "#oo##oo#", "#oo##oo#", "###oo###", ".######.", ".#o##o#.", "........"]),
    ("ghost", ["..####..", ".######.", "#oo##oo#", "#oo##oo#", "########", "########", "########", "#.####.#"]),
    ("flame", ["...#....", "...##...", "..###.#.", ".######.", ".##oo###", "###oo###", ".#oooo#.", "..####.."]),
    ("bolt", ["....###.", "...###..", "..###...", ".######.", "...###..", "..###...", "..##....", ".#......"]),
    ("sun", ["#..##..#", ".#....#.", "..####..", "#.####.#", "#.####.#", "..####..", ".#....#.", "#..##..#"]),
    ("moon", ["..###...", ".###....", "###.....", "###.....", "###....#", ".###..##", ".######.", "..####.."]),
    ("star", ["...##...", "...##...", "########", ".######.", "..####..", ".######.", ".##..##.", "##....##"]),
    ("planet", ["......oo", "..####.o", ".####oo.", ".###o##.", ".#oo###.", ".o####..", "o.####..", "oo......"]),
    ("snowflake", ["...##...", ".#.##.#.", "..####..", "########", "########", "..####..", ".#.##.#.", "...##..."]),
    ("waves", [".##..##.", "#..##..#", "........", ".##..##.", "#..##..#", "........", ".##..##.", "#..##..#"]),
    ("leaf", [".....###", "...#####", "..####o#", ".####o##", ".###o##.", ".##o###.", ".#o###..", "o......."]),
    ("tree", ["...##...", "..####..", ".######.", "..####..", ".######.", "########", "...oo...", "...oo..."]),
    ("cactus", ["...##...", "...##.#.", ".#.##.#.", ".#.####.", ".####...", "...##...", "...##...", ".oooooo."]),
    ("paw", ["..#..#..", "#.#..#.#", "#......#", "...##...", "..####..", ".######.", ".######.", ".##..##."]),
    ("cat", ["#......#", "##....##", "########", "#o####o#", "#o####o#", "###oo###", ".######.", "..####.."]),
    ("horse", ["...##...", "..#####.", ".##o####", ".#######", ".####.##", "..####..", ".######.", ".######."]),
    ("bird", [".....##.", "....#o##", "#..####.", "#######.", ".######.", "..####..", "...o.o..", "...o.o.."]),
    ("fish", ["........", "..###..#", ".#####.#", "#o######", "########", ".#####.#", "..###..#", "........"]),
    ("butterfly", ["##....##", "###..###", "#o#oo#o#", "########", ".##oo##.", "##.oo.##", "##.oo.##", "........"]),
    ("heart", [".##..##.", "########", "########", "########", ".######.", "..####..", "...##...", "........"]),
    ("diamond", [".######.", "##o##o##", "########", ".#o##o#.", ".######.", "..####..", "...##...", "........"]),
    ("cube", ["########", "#oooooo#", "#o####o#", "#o####o#", "#o####o#", "#o####o#", "#oooooo#", "########"]),
    ("rocket", ["...##...", "..####..", "..#oo#..", "..#oo#..", ".######.", "########", "#.####.#", "...oo..."]),
    ("potion", ["..####..", "...##...", "...##...", "..#..#..", ".#....#.", "#oooooo#", "#oooooo#", ".######."]),
    ("wand", [".....#..", "...#.#.#", "....###.", "...#####", "....###.", "..o#.#.#", ".o...#..", "o......."]),
    ("castle", ["#.#..#.#", "########", ".######.", ".#o##o#.", ".######.", ".##oo##.", ".##oo##.", "########"]),
    ("controller", ["........", ".######.", "##o#####", "#ooo##o#", "##o##o##", "########", "##....##", "#......#"]),
    ("alien", [".######.", "########", "########", "#oo##oo#", "##o##o##", ".######.", "..#oo#..", "...##..."]),
    ("robot", ["...##...", "...oo...", "########", "#oo##oo#", "#oo##oo#", "########", "##oooo##", ".######."]),
];

fn mix(a: Rgba, b: Rgba, percent: u32) -> Rgba {
    let part =
        |i: usize| ((u32::from(a[i]) * (100 - percent) + u32::from(b[i]) * percent) / 100) as u8;
    [part(0), part(1), part(2), 255]
}

/// Presses the emblem on the back with its top left pixel at `left`, `top`. The elytra stays as it
/// is: it shows the cloth, not half an emblem on each wing.
pub(crate) fn stamp(
    cape: &mut Cape,
    key: &str,
    light: Rgba,
    shadow: Rgba,
    (left, top): (usize, usize),
    trim: impl Fn(usize, usize) -> bool,
) {
    let (_, rows) = EMBLEMS
        .iter()
        .find(|(name, _)| *name == key)
        .unwrap_or(&EMBLEMS[1]);
    for (y, row) in rows.iter().enumerate() {
        for (x, mark) in row.bytes().enumerate().filter(|&(_, mark)| mark != b'.') {
            let (px, py) = (left + x, top + y);
            let pixel = if mark == b'#' {
                light
            } else {
                mix(light, shadow, 48)
            };
            cape.set(px, py, pixel);
            // Its shadow falls on the cloth right below, not on a trim, which it would turn to mud.
            let open = rows
                .get(y + 1)
                .is_none_or(|below| below.as_bytes()[x] == b'.');
            if open && layout::in_back(px, py + 1) && !trim(px, py + 1) {
                cape.set(px, py + 1, mix(cape.at(px, py + 1), shadow, 45));
            }
        }
    }
}
