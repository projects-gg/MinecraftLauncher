//! Makes cape textures outside the apps (the catalogue's art).
//!
//! - `cape back <back.png> <out.png>`: a 64x32 cape from a 10x16 picture of its back;
//! - `cape again <cape.png> <out.png>`: everything but the back drawn again from it;
//! - `cape dress <cape.png> <out.png> <colour|-> <emblem> <spot>`: a crew's cape from a design;
//! - `cape custom <cape.png> <out.png> <colour> <emblem> <spot> <json>`: with the crew's own changes;
//! - `cape name <player>`: the public list's key of a player.

use std::{env, error::Error, fs};

use pl_cape::{Cape, Look, Spot, name_key};

fn main() -> Result<(), Box<dyn Error>> {
    let args: Vec<String> = env::args().skip(1).collect();
    match args.iter().map(String::as_str).collect::<Vec<_>>()[..] {
        ["back", from, to] => {
            let image = png_rgba(&fs::read(from)?)?;
            let mut back = [[[0; 4]; 10]; 16];
            for (y, row) in back.iter_mut().enumerate() {
                for (x, pixel) in row.iter_mut().enumerate() {
                    *pixel = image[y * 10 + x];
                }
            }
            fs::write(to, Cape::from_back(&back).to_png())?;
        }
        ["again", from, to] => {
            let cape = Cape::from_png(&fs::read(from)?)?;
            let back = std::array::from_fn(|y| std::array::from_fn(|x| cape.at(1 + x, 1 + y)));
            fs::write(to, Cape::from_back(&back).to_png())?;
        }
        ["dress", from, to, color, emblem, spot] => {
            let cape = Cape::from_png(&fs::read(from)?)?;
            let look = Look {
                color,
                emblem,
                tint: color != "-",
                spot: Spot::from_key(spot),
                custom: None,
            };
            fs::write(to, cape.dressed(look).to_png())?;
        }
        ["custom", from, to, color, emblem, spot, json] => {
            let cape = Cape::from_png(&fs::read(from)?)?;
            let look = Look {
                color,
                emblem,
                tint: true,
                spot: Spot::from_key(spot),
                custom: Some(&serde_json::from_str(json)?),
            };
            fs::write(to, cape.dressed(look).to_png())?;
        }
        ["name", player] => println!("{}", name_key(player)),
        _ => return Err("usage: back | again | dress | custom | name".into()),
    }
    Ok(())
}

fn png_rgba(bytes: &[u8]) -> Result<Vec<[u8; 4]>, Box<dyn Error>> {
    let mut decoder = png::Decoder::new(std::io::Cursor::new(bytes));
    decoder.set_transformations(png::Transformations::normalize_to_color8());
    let mut reader = decoder.read_info()?;
    if (reader.info().width, reader.info().height) != (10, 16) {
        return Err("a back is 10x16 pixels".into());
    }
    let mut data = vec![0; reader.output_buffer_size().ok_or("size")?];
    let info = reader.next_frame(&mut data)?;
    Ok(match info.color_type {
        png::ColorType::Rgba => data.as_chunks::<4>().0.to_vec(),
        png::ColorType::Rgb => data
            .as_chunks::<3>()
            .0
            .iter()
            .map(|&[r, g, b]| [r, g, b, 255])
            .collect(),
        _ => return Err("save the back as RGB or RGBA".into()),
    })
}
