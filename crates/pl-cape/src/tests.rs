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
fn spots_and_names_have_stable_keys() {
    for spot in Spot::ALL {
        assert_eq!(Spot::from_key(spot.key()), spot);
    }
    assert_eq!(Spot::from_key("sleeve"), Spot::None);
    // The service makes the same key (services/social/src/capes.ts, its test has this pair).
    assert_eq!(name_key("Tilki_42"), name_key("tilki_42"));
    assert_eq!(name_key("Tilki_42").len(), 16);
}
