//! Where the faces of a cape and an elytra lie in the 64x32 texture, and how the ones a design does
//! not draw follow from its back.

use crate::{Cape, Rgba};

/// The cape's box is 10x16x1 with its texture at 0,0: the outside (the player's back) at 1,1.
pub const BACK_X: usize = 1;
pub const BACK_Y: usize = 1;
pub const BACK_W: usize = 10;
pub const BACK_H: usize = 16;
/// The lining, against the player.
const LINING_X: usize = 12;

/// A wing is a 10x20x2 box with its texture at 22,0; both wings share it, mirrored.
const WING_X: usize = 22;
const WING_TOP_X: usize = WING_X + 2;
const WING_Y: usize = 2;
const WING_W: usize = 10;
const WING_H: usize = 20;
/// The wing's outside (seen from behind) and its inside.
const WING_OUT_X: usize = 36;
const WING_IN_X: usize = 24;
/// The two 2 px sides.
const WING_SIDE_A: usize = 22;
const WING_SIDE_B: usize = 34;

pub fn in_back(x: usize, y: usize) -> bool {
    (BACK_X..BACK_X + BACK_W).contains(&x) && (BACK_Y..BACK_Y + BACK_H).contains(&y)
}

pub fn in_cape(x: usize, y: usize) -> bool {
    // Top and bottom edges over the sides, the back and the lining.
    ((1..21).contains(&x) && y == 0) || (x < 22 && (1..17).contains(&y))
}

pub fn in_elytra(x: usize, y: usize) -> bool {
    ((WING_TOP_X..WING_TOP_X + 2 * WING_W).contains(&x) && y < WING_Y)
        || ((WING_X..46).contains(&x) && (WING_Y..WING_Y + WING_H).contains(&y))
}

fn shade(pixel: Rgba, percent: u32) -> Rgba {
    let part = |value: u8| (u32::from(value) * percent / 100).min(255) as u8;
    [part(pixel[0]), part(pixel[1]), part(pixel[2]), pixel[3]]
}

fn back(cape: &Cape, x: usize, y: usize) -> Rgba {
    cape.at(BACK_X + x.min(BACK_W - 1), BACK_Y + y.min(BACK_H - 1))
}

/// Draws the cape's edges and lining from its back.
pub fn edges(cape: &mut Cape) {
    for y in 0..HEIGHT_RANGE {
        let (left, right) = (back(cape, 0, y), back(cape, BACK_W - 1, y));
        cape.set(0, BACK_Y + y, shade(left, 82));
        cape.set(11, BACK_Y + y, shade(right, 82));
    }
    for x in 0..BACK_W {
        let (top, bottom) = (back(cape, x, 0), back(cape, x, BACK_H - 1));
        cape.set(1 + x, 0, shade(top, 90));
        cape.set(11 + x, 0, shade(bottom, 70));
    }
    for y in 0..HEIGHT_RANGE {
        for x in 0..BACK_W {
            // Plain cloth inside: the back's own border colour, darker.
            let tone = back(cape, 0, y);
            cape.set(LINING_X + x, BACK_Y + y, shade(tone, 62));
        }
    }
}

const HEIGHT_RANGE: usize = BACK_H;

/// Fills the edge and lining pixels a file left empty, so nothing of the cape shows black.
pub fn fill_edges(cape: &mut Cape) {
    let mut drawn = cape.clone();
    edges(&mut drawn);
    for y in 0..BACK_Y + BACK_H {
        for x in 0..22 {
            if in_cape(x, y) && cape.at(x, y)[3] == 0 {
                cape.set(x, y, drawn.at(x, y));
            }
        }
    }
}

/// The first and last pixel of each row of a wing's outside, 20 rows: a shoulder, a long outer edge
/// and a tip that runs out towards the spine. Ours, not the game's file.
const WING_ROWS: [(usize, usize); WING_H] = [
    (4, 9),
    (3, 9),
    (2, 9),
    (1, 9),
    (1, 9),
    (0, 9),
    (0, 9),
    (0, 9),
    (0, 9),
    (0, 9),
    (0, 9),
    (0, 9),
    (0, 9),
    (0, 9),
    (1, 9),
    (1, 9),
    (2, 9),
    (3, 9),
    (4, 8),
    (6, 7),
];

/// Cuts an elytra from the cape's back: one half of the back's picture on each wing, a light outer
/// edge and darker feather lines.
pub fn elytra(cape: &mut Cape) {
    for (y, &(from, to)) in WING_ROWS.iter().enumerate() {
        let source_y = y * (BACK_H - 1) / (WING_H - 1);
        for x in 0..WING_W {
            let pixel = if (from..=to).contains(&x) {
                // The wing's inner edge (x 9) is the spine, the middle of the back.
                let tone = back(cape, x * 5 / WING_W, source_y);
                let light = if x == from || x == to {
                    76
                } else if (x + y / 3) % 3 == 0 {
                    88
                } else {
                    100
                };
                shade(tone, light)
            } else {
                [0; 4]
            };
            cape.set(WING_OUT_X + x, WING_Y + y, pixel);
            // The inside is the same outline mirrored, in shade.
            cape.set(WING_IN_X + (WING_W - 1 - x), WING_Y + y, shade(pixel, 66));
        }
        // The box's sides, only where the wing reaches them: elsewhere they would hang in the air.
        let reaches = |x: usize, tone: Rgba| {
            if (from..=to).contains(&x) {
                tone
            } else {
                [0; 4]
            }
        };
        let edge = reaches(0, shade(back(cape, 0, source_y), 70));
        let spine = reaches(WING_W - 1, shade(back(cape, BACK_W / 2, source_y), 60));
        for side in 0..2 {
            cape.set(WING_SIDE_A + side, WING_Y + y, spine);
            cape.set(WING_SIDE_B + side, WING_Y + y, edge);
        }
    }
    // The top and the bottom run along the inside's first and last row.
    for x in 0..WING_W {
        let top = shade(cape.at(WING_IN_X + x, WING_Y), 120);
        let bottom = cape.at(WING_IN_X + x, WING_Y + WING_H - 1);
        for y in 0..WING_Y {
            cape.set(WING_TOP_X + x, y, top);
            cape.set(WING_TOP_X + WING_W + x, y, bottom);
        }
    }
}
