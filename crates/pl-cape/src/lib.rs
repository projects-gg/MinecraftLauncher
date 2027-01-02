//! Crew capes (CREW-CAPE). A cape is the game's own 64x32 texture: 10x16 pixels on the player's back,
//! the elytra beside it. Studio's catalogue and a crew's own design are such textures; what a crew
//! wears is made from one here and nowhere else, so the launcher's picker, Studio's preview and the
//! game show the same pixels:
//!
//! - a design marked `tint` keeps its coloured pixels (trim, gems) and turns its grey ones into the
//!   crew's colour: dark greys into the colour's shade, light ones into its light;
//! - a design with an emblem spot gets the crew's emblem as an 8x8 stamp with a one pixel shadow;
//! - a texture without an elytra gets one cut from its back, so gliding shows the crew too.
//!
//! Pure: no files, no network. The service stores what [`Cape::to_png`] encodes (RGBA, no other
//! chunk).

mod emblem;
mod layout;
mod tone;

use std::io::Cursor;

use sha2::{Digest, Sha256};

pub use emblem::{EMBLEMS, Spot};
pub use tone::COLORS;

/// The texture's size in pixels.
pub const WIDTH: usize = 64;
pub const HEIGHT: usize = 32;
/// The largest file taken from a player or from Studio (an encoded cape is 0.5 to 3 KB).
pub const MAX_FILE_BYTES: usize = 64 * 1024;
/// The largest encoded cape the service takes.
pub const MAX_PNG_BYTES: usize = 8 * 1024;

pub type Rgba = [u8; 4];

#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum CapeError {
    #[error("not a readable PNG")]
    NotPng,
    #[error("the file is too large")]
    TooLarge,
    #[error("a cape is 64x32 pixels")]
    Size,
    #[error("the back of the cape has see-through pixels")]
    SeeThrough,
}

/// A cape's texture.
#[derive(Clone, PartialEq, Eq)]
pub struct Cape {
    px: Vec<Rgba>,
}

impl std::fmt::Debug for Cape {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Cape({})", self.id())
    }
}

/// What makes a catalogue design a crew's own.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Look<'a> {
    /// The crew's colour key (`gold`, `crimson`…); unknown ones are gold, as everywhere else.
    pub color: &'a str,
    /// The crew's emblem key; unknown ones are the shield.
    pub emblem: &'a str,
    pub tint: bool,
    pub spot: Spot,
}

impl Cape {
    /// Reads a cape: a 64x32 PNG whose back has no see-through pixel (the game draws it solid, so a
    /// hole would show as black). Pixels no face of the cape or the elytra uses are dropped.
    pub fn from_png(bytes: &[u8]) -> Result<Self, CapeError> {
        if bytes.len() > MAX_FILE_BYTES {
            return Err(CapeError::TooLarge);
        }
        let mut decoder = png::Decoder::new(Cursor::new(bytes));
        decoder.set_transformations(png::Transformations::normalize_to_color8());
        let mut reader = decoder.read_info().map_err(|_| CapeError::NotPng)?;
        if (reader.info().width as usize, reader.info().height as usize) != (WIDTH, HEIGHT) {
            return Err(CapeError::Size);
        }
        let mut data = vec![0; reader.output_buffer_size().ok_or(CapeError::NotPng)?];
        let info = reader
            .next_frame(&mut data)
            .map_err(|_| CapeError::NotPng)?;
        let data = &data[..info.buffer_size()];
        let px: Vec<Rgba> = match info.color_type {
            png::ColorType::Rgba => data.as_chunks::<4>().0.to_vec(),
            png::ColorType::Rgb => data
                .as_chunks::<3>()
                .0
                .iter()
                .map(|&[r, g, b]| [r, g, b, 255])
                .collect(),
            png::ColorType::GrayscaleAlpha => data
                .as_chunks::<2>()
                .0
                .iter()
                .map(|&[g, a]| [g, g, g, a])
                .collect(),
            png::ColorType::Grayscale => data.iter().map(|&g| [g, g, g, 255]).collect(),
            png::ColorType::Indexed => return Err(CapeError::NotPng),
        };
        if px.len() != WIDTH * HEIGHT {
            return Err(CapeError::NotPng);
        }
        let mut cape = Self { px };
        cape.clean()?;
        Ok(cape)
    }

    /// A cape from its back alone: 10x16 opaque pixels, row by row. The edges, the lining and the
    /// elytra follow from it.
    pub fn from_back(back: &[[Rgba; layout::BACK_W]; layout::BACK_H]) -> Self {
        let mut cape = Self {
            px: vec![[0; 4]; WIDTH * HEIGHT],
        };
        for (y, row) in back.iter().enumerate() {
            for (x, &pixel) in row.iter().enumerate() {
                cape.set(layout::BACK_X + x, layout::BACK_Y + y, solid(pixel));
            }
        }
        layout::edges(&mut cape);
        layout::elytra(&mut cape);
        cape
    }

    fn clean(&mut self) -> Result<(), CapeError> {
        let mut wings = false;
        for y in 0..HEIGHT {
            for x in 0..WIDTH {
                let pixel = self.at(x, y);
                let kept = if layout::in_cape(x, y) {
                    if pixel[3] < 128 {
                        if layout::in_back(x, y) {
                            return Err(CapeError::SeeThrough);
                        }
                        [0; 4]
                    } else {
                        solid(pixel)
                    }
                } else if layout::in_elytra(x, y) && pixel[3] >= 128 {
                    wings = true;
                    solid(pixel)
                } else {
                    [0; 4]
                };
                self.set(x, y, kept);
            }
        }
        layout::fill_edges(self);
        if !wings {
            layout::elytra(self);
        }
        Ok(())
    }

    /// The crew's cape from this design.
    pub fn dressed(&self, look: Look<'_>) -> Self {
        let mut cape = self.clone();
        if look.tint {
            let tones = tone::tones(look.color);
            for pixel in &mut cape.px {
                if pixel[3] != 0 && tone::is_grey(*pixel) {
                    *pixel = tones.tint(pixel[1]);
                }
            }
        }
        if let Some((x, y)) = look.spot.place() {
            emblem::stamp(&mut cape, look.emblem, look.color, x, y);
        }
        cape
    }

    pub fn to_png(&self) -> Vec<u8> {
        let mut out = Vec::new();
        let mut encoder = png::Encoder::new(&mut out, WIDTH as u32, HEIGHT as u32);
        encoder.set_color(png::ColorType::Rgba);
        encoder.set_depth(png::BitDepth::Eight);
        encoder.set_compression(png::Compression::High);
        // Writing to memory cannot fail, and the size matches the header.
        if let Ok(mut writer) = encoder.write_header() {
            let _ = writer.write_image_data(self.px.as_flattened());
        }
        out
    }

    /// What names this picture everywhere: the first 8 bytes of its pixels' SHA-256, in hex.
    pub fn id(&self) -> String {
        hex8(&Sha256::digest(self.px.as_flattened()))
    }

    pub fn at(&self, x: usize, y: usize) -> Rgba {
        self.px[y * WIDTH + x]
    }

    pub(crate) fn set(&mut self, x: usize, y: usize, pixel: Rgba) {
        self.px[y * WIDTH + x] = pixel;
    }
}

const fn solid(pixel: Rgba) -> Rgba {
    [pixel[0], pixel[1], pixel[2], 255]
}

fn hex8(digest: &[u8]) -> String {
    digest
        .iter()
        .take(8)
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

/// How the service's public list names a player: no name in it can be read back, only looked up.
pub fn name_key(name: &str) -> String {
    let mut hash = Sha256::new();
    hash.update(b"projects-cape:");
    hash.update(name.to_ascii_lowercase().as_bytes());
    hex8(&hash.finalize())
}

#[cfg(test)]
mod tests;
