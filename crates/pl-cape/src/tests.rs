use super::*;
use crate::layout::{BACK_H, BACK_W, BACK_X, BACK_Y};

const TRIM: Rgba = [224, 166, 58, 255];

/// A grey back with a gold top row.
fn plain() -> Cape {
    let mut back = [[[128, 128, 128, 255]; BACK_W]; BACK_H];
    back[0] = [TRIM; BACK_W];
    Cape::from_back(&back)
}

fn look(color: &str, tint: bool, spot: Spot) -> Look<'_> {
    Look {
        color,
        emblem: "star",
        tint,
        spot,
    }
}

#[test]
fn a_cape_survives_its_own_png() {
    let cape = plain();
    let png = cape.to_png();
    assert!(png.len() < MAX_PNG_BYTES, "{} bytes", png.len());
    assert_eq!(Cape::from_png(&png), Ok(cape));
}

#[test]
fn other_files_are_refused() {
    assert_eq!(Cape::from_png(b"GIF89a"), Err(CapeError::NotPng));
    assert_eq!(
        Cape::from_png(&vec![0; MAX_FILE_BYTES + 1]),
        Err(CapeError::TooLarge)
    );
    let mut skin = Vec::new();
    let mut encoder = png::Encoder::new(&mut skin, 64, 64);
    encoder.set_color(png::ColorType::Rgba);
    encoder
        .write_header()
        .unwrap()
        .write_image_data(&[255; 64 * 64 * 4])
        .unwrap();
    assert_eq!(Cape::from_png(&skin), Err(CapeError::Size));
}

fn png_of(width: usize, height: usize, pixel: impl Fn(usize, usize) -> Rgba) -> Vec<u8> {
    let mut out = Vec::new();
    let mut encoder = png::Encoder::new(&mut out, width as u32, height as u32);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    let data: Vec<u8> = (0..width * height)
        .flat_map(|i| pixel(i % width, i / width))
        .collect();
    encoder
        .write_header()
        .unwrap()
        .write_image_data(&data)
        .unwrap();
    out
}

#[test]
fn a_drawn_back_becomes_a_cape_at_any_size() {
    let cape = plain();
    let back = |x: usize, y: usize| cape.at(BACK_X + x, BACK_Y + y);
    for scale in [1, 2, 20] {
        let picture = png_of(BACK_W * scale, BACK_H * scale, |x, y| {
            back(x / scale, y / scale)
        });
        assert_eq!(Cape::from_picture(&picture).as_ref(), Ok(&cape), "{scale}");
    }
    // The whole texture, and the same at twice the resolution.
    assert_eq!(Cape::from_picture(&cape.to_png()).as_ref(), Ok(&cape));
    let double = png_of(WIDTH * 2, HEIGHT * 2, |x, y| cape.at(x / 2, y / 2));
    assert_eq!(Cape::from_picture(&double).as_ref(), Ok(&cape));
    // A pixel off the ratio is a cape still; a square, a skin and a hole are not.
    let near = png_of(313, 500, |_, _| TRIM);
    assert!(Cape::from_picture(&near).is_ok());
    for (w, h) in [(64, 64), (16, 10), (5, 8), (4_096, 2_048)] {
        let other = png_of(w, h, |_, _| TRIM);
        assert_eq!(Cape::from_picture(&other), Err(CapeError::Size), "{w}x{h}");
    }
    let hole = png_of(100, 160, |x, _| if x < 20 { [0; 4] } else { TRIM });
    assert_eq!(Cape::from_picture(&hole), Err(CapeError::SeeThrough));
}

#[test]
fn a_hole_in_the_back_is_refused_and_empty_edges_are_drawn() {
    let mut cape = plain();
    cape.set(BACK_X + 3, BACK_Y + 3, [0; 4]);
    assert_eq!(Cape::from_png(&cape.to_png()), Err(CapeError::SeeThrough));

    let mut cape = plain();
    for y in 0..17 {
        for x in (0..WIDTH).filter(|&x| !layout::in_back(x, y)) {
            cape.set(x, y, [0; 4]);
        }
    }
    let read = Cape::from_png(&cape.to_png()).unwrap();
    for y in 0..HEIGHT {
        for x in (0..WIDTH).filter(|&x| layout::in_cape(x, y)) {
            assert_eq!(read.at(x, y)[3], 255, "{x},{y}");
        }
    }
}

#[test]
fn a_cape_without_an_elytra_gets_one_and_a_drawn_one_stays() {
    let mut cape = plain();
    for y in 0..HEIGHT {
        for x in 22..WIDTH {
            cape.set(x, y, [0; 4]);
        }
    }
    let read = Cape::from_png(&cape.to_png()).unwrap();
    assert_eq!(read.at(40, 10)[3], 255);
    // Outside the wing's outline it stays open.
    assert_eq!(read.at(36, 2)[3], 0);
    // So do the box's sides, its top and its bottom beside an open part: outer edge, spine, top.
    for (x, y, shown) in [
        (34, 2, 0),
        (34, 12, 255),
        (22, 21, 0),
        (22, 12, 255),
        (33, 0, 0),
        (24, 0, 255),
        (43, 1, 0),
    ] {
        assert_eq!(read.at(x, y)[3], shown, "{x},{y}");
    }

    cape.set(40, 10, [1, 2, 3, 255]);
    let read = Cape::from_png(&cape.to_png()).unwrap();
    assert_eq!(read.at(40, 10), [1, 2, 3, 255]);
    assert_eq!(read.at(41, 10)[3], 0);
}

#[test]
fn tint_colours_the_cloth_and_keeps_the_trim() {
    let crimson = plain().dressed(look("crimson", true, Spot::None));
    assert_eq!(crimson.at(BACK_X, BACK_Y), TRIM);
    let [r, g, b, _] = crimson.at(BACK_X + 4, BACK_Y + 8);
    assert!(r > g + 40 && r > b + 40, "{r} {g} {b}");
    assert_eq!(plain().dressed(look("crimson", false, Spot::None)), plain());
    // An unknown colour is gold, as in the launcher.
    assert_eq!(
        plain().dressed(look("plaid", true, Spot::None)),
        plain().dressed(look("gold", true, Spot::None))
    );
}

#[test]
fn lighter_greys_stay_lighter_in_every_colour() {
    for (color, _) in COLORS {
        let tones = tone::tones(color);
        let light = |grey: u8| {
            tones.tint(grey)[..3]
                .iter()
                .map(|&part| u32::from(part))
                .sum::<u32>()
        };
        let steps: Vec<u32> = (0..=8).map(|step| light((step * 31) as u8)).collect();
        assert!(steps.is_sorted_by(|a, b| a < b), "{color}: {steps:?}");
    }
}

#[test]
fn every_emblem_fits_and_shows_on_every_spot() {
    for (key, rows) in EMBLEMS {
        assert!(rows.iter().all(|row| row.len() == 8), "{key}");
        for spot in [Spot::Top, Spot::Center, Spot::Low] {
            let plain = plain();
            let drawn = plain.dressed(Look {
                color: "navy",
                emblem: key,
                tint: false,
                spot,
            });
            let changed = (0..HEIGHT)
                .flat_map(|y| (0..WIDTH).map(move |x| (x, y)))
                .filter(|&(x, y)| plain.at(x, y) != drawn.at(x, y));
            let (mut count, mut inside) = (0, true);
            for (x, y) in changed {
                count += 1;
                inside &= layout::in_back(x, y);
            }
            assert!(count >= 20 && inside, "{key} {spot:?}: {count}");
        }
    }
}

#[test]
fn a_name_is_digested_as_the_service_digests_it() {
    // services/social/test/capes.test.ts has the same pair.
    assert_eq!(name_key("Tilki_42"), "3872de917eac8ca4");
    assert_eq!(name_key("TILKI_42"), name_key("tilki_42"));
}

#[test]
fn spots_and_names_have_stable_keys() {
    for spot in Spot::ALL {
        assert_eq!(Spot::from_key(spot.key()), spot);
    }
    assert_eq!(Spot::from_key("sleeve"), Spot::None);
    // The service makes the same key (services/social/src/capes.ts, its test has this pair).
    assert_eq!(name_key("Tilki_42"), name_key("tilki_42"));
    assert_eq!(name_key("Tilki_42").len(), 16);
}
